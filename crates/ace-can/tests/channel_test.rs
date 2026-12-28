//! [`IsoTpChannel`] against another one on a simulated bus, against the independent `can-iso-tp`
//! crate, and against broken input.

use ace_can::{
    IsoTpChannel, IsoTpChannelConfig, IsoTpChannelError as Error, IsoTpError, IsoTpFrameFormat,
    dlc_to_len, len_to_dlc,
};
use ace_core::clock::{Duration, Instant};
use proptest::prelude::*;

type Channel = IsoTpChannel<5000, 5000>;

const CLASSIC: IsoTpChannelConfig = IsoTpChannelConfig::new(IsoTpFrameFormat::Classic);
const FD: IsoTpChannelConfig = IsoTpChannelConfig::new(IsoTpFrameFormat::Fd);

fn ms(n: u64) -> Instant {
    Instant::from_micros(n * 1_000)
}

fn message(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i * 7 + i / 256) as u8).collect()
}

/// The frames `channel` wants to send at `now`.
fn frames(channel: &mut Channel, now: Instant) -> Vec<Vec<u8>> {
    let mut buf = [0xEE; 64];
    let mut out = Vec::new();
    while let Some(frame) = channel.poll(&mut buf, now).expect("no timeout") {
        out.push(frame.to_vec());
    }
    out
}

/// A channel that has sent the first frame of a 20-byte message at time 0.
fn sending(config: IsoTpChannelConfig) -> Channel {
    let mut channel = Channel::new(config);
    channel.send(&message(20)).unwrap();
    assert_eq!(frames(&mut channel, ms(0)).len(), 1);
    channel
}

/// A channel that has received the first frame of a 20-byte message at time 0, and answered it.
fn receiving(config: IsoTpChannelConfig) -> Channel {
    let mut channel = Channel::new(config);
    assert_eq!(
        channel.handle(&[0x10, 20, 0, 1, 2, 3, 4, 5], ms(0)),
        Ok(None)
    );
    assert_eq!(frames(&mut channel, ms(0)).len(), 1);
    channel
}

// region: Two channels

fn any_config() -> impl Strategy<Value = (IsoTpChannelConfig, IsoTpChannelConfig)> {
    let side = || {
        (
            proptest::option::of(any::<u8>()),
            prop_oneof![Just(0u8), 1..=20u8],
            prop_oneof![Just(0u8), 1..=5u8, 0xF1..=0xF9u8],
        )
    };
    let addresses = proptest::option::of(any::<(u8, u8)>());
    (any::<bool>(), addresses, side(), side()).prop_map(|(fd, addresses, a, b)| {
        let config = |(padding, block_size, st_min), tx_address, rx_address| IsoTpChannelConfig {
            tx_address,
            rx_address,
            padding,
            block_size,
            st_min,
            ..if fd { FD } else { CLASSIC }
        };
        let (x, y) = addresses.unzip();
        (config(a, x, y), config(b, y, x))
    })
}

/// Separation time a raw STmin byte asks for, in microseconds.
fn st_min_us(raw: u8) -> u64 {
    match raw {
        0xF1..=0xF9 => u64::from(raw - 0xF0) * 100,
        _ => u64::from(raw) * 1_000,
    }
}

/// What `receiver` allows its peer to send, checked frame by frame.
struct WireRules {
    receiver: IsoTpChannelConfig,
    last_cf: Option<Instant>,
    /// Consecutive frames until the next flow control.
    allowed: usize,
}

impl WireRules {
    fn flow_control_sent(&mut self) {
        self.last_cf = None;
        self.allowed = match self.receiver.block_size {
            0 => usize::MAX,
            n => n.into(),
        };
    }

    fn check(&mut self, frame: &[u8], now: Instant) {
        let dlc = len_to_dlc(frame.len()).expect("at most 64 bytes");
        assert_eq!(dlc_to_len(dlc), frame.len(), "valid CAN length");
        if pci_type(frame, &self.receiver) != 2 {
            return;
        }
        self.allowed = self.allowed.checked_sub(1).expect("within the block");
        if let Some(last) = self.last_cf.replace(now) {
            let gap = now.as_micros() - last.as_micros();
            assert!(gap >= st_min_us(self.receiver.st_min), "STmin: {gap} us");
        }
    }
}

fn pci_type(frame: &[u8], receiver: &IsoTpChannelConfig) -> u8 {
    frame[usize::from(receiver.rx_address.is_some())] >> 4
}

proptest! {
    /// Messages of any length cross in both directions at once, with every option, and the sender
    /// keeps to what the receiver asked for.
    #[test]
    fn both_directions_at_once(
        (config_a, config_b) in any_config(),
        len_a in 1..=4500usize,
        len_b in prop_oneof![1..=70usize, 1..=4500usize],
    ) {
        let max = if config_a.format == IsoTpFrameFormat::Fd { 4500 } else { 4095 };
        let (len_a, len_b) = (len_a.min(max), len_b.min(max));
        let mut ends = [Channel::new(config_a.clone()), Channel::new(config_b.clone())];
        let sent = [message(len_a), message(len_b)];
        let mut got = [None, None];
        let mut rules = [config_b, config_a].map(|receiver| WireRules {
            receiver, last_cf: None, allowed: 0,
        });
        ends[0].send(&sent[0]).unwrap();
        ends[1].send(&sent[1]).unwrap();

        let mut now = Instant::ZERO;
        while let Some(at) = ends.iter().filter_map(Channel::next_poll_at).min() {
            now = now.max(at);
            for from in [0, 1] {
                let to = 1 - from;
                let mut buf = [0; 64];
                if let Some(frame) = ends[from].poll(&mut buf, now).expect("no timeout") {
                    rules[from].check(frame, now);
                    if pci_type(frame, &rules[from].receiver) == 3 {
                        rules[to].flow_control_sent();
                    }
                    if let Some(message) = ends[to].handle(frame, now).expect("no error") {
                        prop_assert!(got[from].replace(message.to_vec()).is_none());
                    }
                }
            }
        }
        let [a, b] = sent;
        prop_assert_eq!(got, [Some(a), Some(b)]);
        prop_assert!(!ends.iter().any(|c| c.is_sending() || c.is_receiving()));
    }

    /// Any input is survived, and does not stop a later message once timeouts have run out.
    #[test]
    fn recovers_from_any_input(
        fd in any::<bool>(),
        junk in proptest::collection::vec(
            (0u8..=5, proptest::collection::vec(any::<u8>(), 0..70), 0..700u64), 0..40),
    ) {
        let config = if fd { FD } else { CLASSIC };
        let mut channel = Channel::new(config.clone());
        channel.send(&message(300)).unwrap();
        let mut now = 0;
        let mut buf = [0; 64];
        for (kind, mut frame, wait) in junk {
            if let Some(first) = frame.first_mut() {
                *first = (kind << 4) | (*first & 0x0F); // mostly real frame types
            }
            now += wait;
            let _ = channel.handle(&frame, ms(now));
            let _ = channel.poll(&mut buf, ms(now));
        }
        // Without a flow control, both directions time out.
        now += 1_000;
        while channel.next_poll_at().is_some() {
            let _ = channel.poll(&mut buf, ms(now));
            now += 200;
        }

        let mut peer = Channel::new(config);
        peer.send(&message(100)).unwrap();
        let mut got = None;
        while got.is_none() {
            for frame in frames(&mut peer, ms(now)) {
                got = channel.handle(&frame, ms(now)).unwrap().map(<[u8]>::to_vec);
            }
            for frame in frames(&mut channel, ms(now)) {
                peer.handle(&frame, ms(now)).unwrap();
            }
        }
        prop_assert_eq!(got, Some(message(100)));
    }
}

// endregion: Two channels

// region: can-iso-tp

mod reference {
    //! `can-iso-tp` shares no code with this crate, so a misreading of ISO 15765-2 here does not
    //! cancel out.

    use can_iso_tp::pdu::{FlowStatus, Pdu, decode_with_offset, encode_with_prefix_sized};
    use can_iso_tp::rx::{RxMachine, RxOutcome};
    use can_iso_tp::{IsoTpConfig, RxFlowControl, RxStorage};
    use embedded_can::{Frame, Id, StandardId};

    use super::*;

    struct Data(Vec<u8>);

    impl Frame for Data {
        fn new(_: impl Into<Id>, data: &[u8]) -> Option<Self> {
            Some(Self(data.to_vec()))
        }
        fn new_remote(_: impl Into<Id>, _: usize) -> Option<Self> {
            None
        }
        fn is_extended(&self) -> bool {
            false
        }
        fn is_remote_frame(&self) -> bool {
            false
        }
        fn id(&self) -> Id {
            Id::Standard(StandardId::ZERO)
        }
        fn dlc(&self) -> usize {
            self.0.len()
        }
        fn data(&self) -> &[u8] {
            &self.0
        }
    }

    fn encode(pdu: &Pdu<'_>, address: Option<u8>, frame_len: usize) -> Vec<u8> {
        let id = embedded_can_interface::Id::Standard(StandardId::ZERO);
        encode_with_prefix_sized::<Data>(id, pdu, None, address, frame_len)
            .expect("encodes")
            .0
    }

    fn any_case() -> impl Strategy<Value = (bool, Option<u8>, usize)> {
        let len = prop_oneof![1..=70usize, 1..=4095usize];
        (any::<bool>(), proptest::option::of(any::<u8>()), len)
    }

    fn config(fd: bool, address: Option<u8>) -> IsoTpChannelConfig {
        IsoTpChannelConfig {
            tx_address: address,
            rx_address: address,
            ..if fd { FD } else { CLASSIC }
        }
    }

    proptest! {
        #[test]
        fn receives_what_we_send((fd, address, len) in any_case(), block_size in 0..=20u8) {
            let sent = message(len);
            let mut ours = Channel::new(config(fd, address));
            ours.send(&sent).unwrap();

            let rx_config = IsoTpConfig { block_size, ..IsoTpConfig::default() };
            let flow_control = RxFlowControl { block_size, ..RxFlowControl::from_config(&rx_config) };
            let mut theirs = RxMachine::new(RxStorage::Owned(vec![0; 4095]));
            let mut buf = [0; 64];
            let mut done = None;
            while let Some(frame) = ours.poll(&mut buf, ms(0)).unwrap() {
                prop_assert!(done.is_none());
                let offset = usize::from(address.is_some());
                prop_assert_eq!(address, address.map(|_| frame[0]));
                let pdu = decode_with_offset(frame, offset).expect("valid frame");
                match theirs.on_pdu(&rx_config, &flow_control, pdu).expect("accepted") {
                    RxOutcome::Completed(len) => done = Some(len),
                    RxOutcome::SendFlowControl { status, block_size, st_min } => {
                        let pdu = Pdu::FlowControl { status, block_size, st_min };
                        ours.handle(&encode(&pdu, address, 8), ms(0)).unwrap();
                    }
                    RxOutcome::None => {}
                }
            }
            prop_assert_eq!(done, Some(len));
            prop_assert_eq!(&theirs.buffer()[..len], &sent[..]);
        }

        #[test]
        fn sends_what_we_receive((fd, address, len) in any_case()) {
            let sent = message(len);
            let mut ours = Channel::new(config(fd, address));
            let frame_len = if fd { 64 } else { 8 };
            let room = frame_len - usize::from(address.is_some());
            let receive = |ours: &mut Channel, pdu: &Pdu<'_>| {
                let frame = encode(pdu, address, frame_len);
                ours.handle(&frame, ms(0)).unwrap().map(<[u8]>::to_vec)
            };

            let single = if fd { room - 2 } else { room - 1 };
            let got = if len <= single {
                receive(&mut ours, &Pdu::SingleFrame { len: len as u8, data: &sent })
            } else {
                let (first, rest) = sent.split_at(room - 2);
                let mut got = receive(&mut ours, &Pdu::FirstFrame { len: len as u16, data: first });

                let replies = frames(&mut ours, ms(0));
                prop_assert_eq!(replies.len(), 1);
                let expected = Pdu::FlowControl {
                    status: FlowStatus::ClearToSend, block_size: 0, st_min: 0,
                };
                let offset = usize::from(address.is_some());
                prop_assert_eq!(decode_with_offset(&replies[0], offset).ok(), Some(expected));

                for (i, data) in rest.chunks(room - 1).enumerate() {
                    prop_assert_eq!(got, None);
                    let sn = ((i + 1) % 16) as u8;
                    got = receive(&mut ours, &Pdu::ConsecutiveFrame { sn, data });
                }
                got
            };
            prop_assert_eq!(got, Some(sent));
        }
    }
}

// endregion: can-iso-tp

// region: Frames on the wire

#[test]
fn frame_lengths_and_padding() {
    let padded = |config| IsoTpChannelConfig {
        padding: Some(0x55),
        ..config
    };
    let one = |config, len| {
        let mut channel = Channel::new(config);
        channel.send(&message(len)).unwrap();
        frames(&mut channel, ms(0)).remove(0)
    };
    assert_eq!(one(CLASSIC, 2), [2, 0, 7]);
    assert_eq!(
        one(padded(CLASSIC), 2),
        [2, 0, 7, 0x55, 0x55, 0x55, 0x55, 0x55]
    );
    assert_eq!(one(FD, 2), [2, 0, 7]);
    // Above 8 bytes a CAN FD frame has to be filled up to a valid length.
    assert_eq!(one(FD, 8)[10..], [0xCC; 2]);
    assert_eq!(one(padded(FD), 8)[10..], [0x55; 2]);
    assert_eq!(one(FD, 47)[49..], [0xCC; 15]);
}

#[test]
fn address_bytes_are_added_and_checked() {
    let mut channel = Channel::new(IsoTpChannelConfig {
        tx_address: Some(0xF1),
        rx_address: Some(0x10),
        ..CLASSIC
    });
    channel.send(&[0x3E, 0x00]).unwrap();
    assert_eq!(frames(&mut channel, ms(0)), [[0xF1, 2, 0x3E, 0]]);

    assert_eq!(channel.handle(&[0x11, 2, 0x7E, 0], ms(0)), Ok(None));
    assert_eq!(channel.handle(&[], ms(0)), Ok(None));
    assert_eq!(
        channel.handle(&[0x10, 2, 0x7E, 0], ms(0)),
        Ok(Some(&[0x7E, 0][..]))
    );
}

// endregion: Frames on the wire

// region: Timers and errors

#[test]
fn a_missing_flow_control_ends_the_transmission_once() {
    let mut channel = sending(IsoTpChannelConfig {
        n_bs: Duration::from_millis(300),
        ..CLASSIC
    });
    let mut buf = [0; 64];
    assert_eq!(channel.next_poll_at(), Some(ms(300)));
    assert_eq!(channel.poll(&mut buf, ms(299)), Ok(None));
    assert_eq!(
        channel.poll(&mut buf, ms(300)),
        Err(Error::Tx(IsoTpError::TimeoutNBs))
    );
    assert!(!channel.is_sending());
    assert_eq!(channel.poll(&mut buf, ms(300)), Ok(None));
    assert_eq!(channel.next_poll_at(), None);
}

#[test]
fn a_missing_consecutive_frame_ends_the_reception_once() {
    let mut channel = receiving(IsoTpChannelConfig {
        n_cr: Duration::from_millis(300),
        ..CLASSIC
    });
    let mut buf = [0; 64];
    assert!(channel.is_receiving());
    assert_eq!(channel.next_poll_at(), Some(ms(300)));
    assert_eq!(
        channel.poll(&mut buf, ms(300)),
        Err(Error::Rx(IsoTpError::TimeoutNCr))
    );
    assert!(!channel.is_receiving());
    assert_eq!(channel.poll(&mut buf, ms(300)), Ok(None));
}

#[test]
fn a_late_consecutive_frame_is_an_error_but_a_late_new_message_is_received() {
    let late = ms(1_000);
    assert_eq!(
        receiving(CLASSIC).handle(&[0x21, 6, 7, 8, 9, 10, 11, 12], late),
        Err(Error::Rx(IsoTpError::TimeoutNCr))
    );
    assert_eq!(
        receiving(CLASSIC).handle(&[2, 0x3E, 0], late),
        Ok(Some(&[0x3E, 0][..]))
    );
}

/// Every replaced message is reported, whatever replaces it, and its flow control is not sent.
#[test]
fn a_replaced_reception_is_reported_once() {
    let first = [0x10, 20, 0, 1, 2, 3, 4, 5];
    let cases: [(&[u8], u64, _, usize); 4] = [
        (&[2, 0x3E, 0], 1, IsoTpError::SessionAborted, 0),
        (&first, 1, IsoTpError::SessionAborted, 1),
        (&first, 1_000, IsoTpError::TimeoutNCr, 1),
        (&[0, 1], 1_000, IsoTpError::TimeoutNCr, 0), // malformed
    ];
    for (frame, at, error, flow_controls) in cases {
        let mut channel = Channel::new(CLASSIC);
        channel.handle(&first, ms(0)).unwrap();
        channel.handle(frame, ms(at)).unwrap();
        assert_eq!(channel.next_poll_at(), Some(Instant::ZERO));
        assert_eq!(channel.poll(&mut [0; 64], ms(at)), Err(Error::Rx(error)));
        assert_eq!(
            frames(&mut channel, ms(at)).len(),
            flow_controls,
            "{frame:x?}"
        );
    }
    // Due at once even when no frame is waiting
    let mut channel = receiving(CLASSIC);
    channel.handle(&[2, 0x3E, 0], ms(1)).unwrap();
    assert_eq!(channel.next_poll_at(), Some(Instant::ZERO));
}

#[test]
fn n_cr_runs_from_our_flow_control() {
    let mut channel = Channel::new(CLASSIC);
    channel
        .handle(&[0x10, 20, 0, 1, 2, 3, 4, 5], ms(0))
        .unwrap();
    assert_eq!(frames(&mut channel, ms(900)).len(), 1);
    assert_eq!(channel.next_poll_at(), Some(ms(1_900)));
}

#[test]
fn a_lost_frame_ends_the_reception() {
    assert_eq!(
        receiving(CLASSIC).handle(&[0x22, 6, 7, 8, 9, 10, 11, 12], ms(1)),
        Err(Error::Rx(IsoTpError::SequenceError {
            expected: 1,
            actual: 2
        }))
    );
}

#[test]
fn a_message_longer_than_the_buffer_is_refused_on_the_wire() {
    let mut channel: IsoTpChannel<16, 16> = IsoTpChannel::new(CLASSIC);
    let too_large = IsoTpError::PayloadTooLarge;
    assert_eq!(
        channel.handle(&[0x10, 17, 0, 1, 2, 3, 4, 5], ms(0)),
        Err(Error::Rx(too_large.clone()))
    );
    let mut buf = [0; 64];
    assert_eq!(channel.next_poll_at(), Some(Instant::ZERO));
    assert_eq!(channel.poll(&mut buf, ms(0)), Ok(Some(&[0x32, 0, 0][..])));
    // ... and by the peer
    channel.send(&message(16)).unwrap();
    channel.poll(&mut buf, ms(0)).unwrap();
    assert_eq!(
        channel.handle(&[0x32, 0, 0], ms(0)),
        Err(Error::Tx(too_large.clone()))
    );
    assert!(!channel.is_sending());
    assert_eq!(
        channel.send(&message(17)),
        Err(Error::Tx(too_large.clone()))
    );
    assert_eq!(
        Channel::new(CLASSIC).send(&message(4096)),
        Err(Error::Tx(too_large))
    );
    assert_eq!(Channel::new(FD).send(&message(4096)), Ok(()));
}

#[test]
fn messages_in_a_row_may_fill_the_buffers() {
    let mut channel: IsoTpChannel<7, 7> = IsoTpChannel::new(CLASSIC);
    let mut buf = [0; 64];
    for frame in [&[7, 1, 2, 3, 4, 5, 6, 7][..], &[2, 8, 9]] {
        assert_eq!(channel.handle(frame, ms(0)), Ok(Some(&frame[1..])));
        channel.send(&frame[1..]).unwrap();
        assert_eq!(channel.poll(&mut buf, ms(0)), Ok(Some(frame)));
    }
}

#[test]
fn unexpected_and_malformed_frames_are_ignored() {
    let ignored: [&[u8]; 7] = [
        &[],
        &[0x00, 1],                   // empty single frame
        &[0x05, 1],                   // shorter than it says
        &[0x10, 5, 1, 2, 3, 4, 5, 6], // first frame of a message that fits a single frame
        &[0x00, 2, 1, 2],             // CAN FD form of a single frame
        &[0x40, 1, 2],                // reserved type
        &[0x30, 0, 0],                // flow control nobody asked for
    ];
    let mut idle = Channel::new(CLASSIC);
    assert_eq!(idle.handle(&[0x21, 1, 2], ms(0)), Ok(None));
    let mut busy = receiving(CLASSIC);
    for frame in ignored {
        assert_eq!(idle.handle(frame, ms(1)), Ok(None), "{frame:x?}");
        assert_eq!(busy.handle(frame, ms(1)), Ok(None), "{frame:x?}");
        assert!(busy.is_receiving(), "{frame:x?}");
    }
    assert_eq!(idle.next_poll_at(), None);
    let mut busy = receiving(FD);
    assert_eq!(busy.handle(&[0x10, 5, 1, 2, 3, 4, 5, 6], ms(1)), Ok(None));
    assert!(busy.is_receiving());
    assert_eq!(busy.handle(&[0x00, 2, 1, 2], ms(1)), Ok(Some(&[1, 2][..])));

    // A flow control cut short leaves the sender waiting, an unknown status ends the transfer.
    let mut sender = sending(CLASSIC);
    assert_eq!(sender.handle(&[0x30, 0], ms(1)), Ok(None));
    assert!(sender.is_sending());
    assert_eq!(
        sender.handle(&[0x33, 0, 0], ms(1)),
        Err(Error::Tx(IsoTpError::UnknownFlowStatus(3)))
    );
    assert!(!sender.is_sending());
}

#[test]
fn waits_are_limited() {
    let mut channel = sending(IsoTpChannelConfig {
        max_wait_frames: Some(1),
        ..CLASSIC
    });
    let wait = [0x31, 0, 0];
    assert_eq!(channel.handle(&wait, ms(900)), Ok(None));
    assert_eq!(channel.next_poll_at(), Some(ms(1_900)));
    assert_eq!(
        channel.handle(&wait, ms(1_000)),
        Err(Error::Tx(IsoTpError::WaitLimit))
    );
}

#[test]
fn st_min_follows_the_peer_unless_overridden() {
    for (st_min, gap) in [(None, 20), (Some(5), 5)] {
        let mut channel = sending(CLASSIC);
        channel.set_st_min_override(st_min);
        channel.handle(&[0x30, 0, 20], ms(1)).unwrap();
        assert_eq!(frames(&mut channel, ms(1)).len(), 1);
        assert_eq!(channel.next_poll_at(), Some(ms(1 + gap)));
        assert_eq!(frames(&mut channel, ms(gap)).len(), 0);
        assert_eq!(frames(&mut channel, ms(1 + gap)).len(), 1);
        assert!(!channel.is_sending());
    }
}

#[test]
fn next_frame_at_leaves_timeouts_out() {
    let mut channel = sending(CLASSIC);
    assert_eq!(channel.next_frame_at(), None);
    assert_eq!(channel.next_poll_at(), Some(ms(1_000)));

    channel.handle(&[0x30, 0, 20], ms(1)).unwrap();
    assert_eq!(channel.next_frame_at(), Some(Instant::ZERO));
    assert_eq!(frames(&mut channel, ms(1)).len(), 1);
    assert_eq!(channel.next_frame_at(), Some(ms(21)));

    // A reception schedules its flow control, not its timeout.
    let mut channel = Channel::new(CLASSIC);
    channel
        .handle(&[0x10, 20, 0, 1, 2, 3, 4, 5], ms(0))
        .unwrap();
    assert_eq!(channel.next_frame_at(), Some(Instant::ZERO));
    assert_eq!(frames(&mut channel, ms(0)).len(), 1);
    assert_eq!(channel.next_frame_at(), None);
}

#[test]
fn aborting_a_send_leaves_the_reception_alone() {
    let mut channel = receiving(CLASSIC);
    channel.send(&message(20)).unwrap();
    assert_eq!(frames(&mut channel, ms(0)).len(), 1);
    channel.abort_send();
    assert!(!channel.is_sending());
    assert!(channel.is_receiving());
    assert_eq!(channel.next_frame_at(), None);
    // The flow control for the abandoned message comes too late.
    assert_eq!(channel.handle(&[0x30, 0, 0], ms(1)), Ok(None));
    assert_eq!(frames(&mut channel, ms(1)).len(), 0);
}

/// The N_Bs deadline of the first message used to end the second one.
#[test]
fn a_new_message_replaces_the_old_one_and_its_deadline() {
    let mut channel = sending(CLASSIC);
    channel.send(&message(20)).unwrap();
    assert_eq!(frames(&mut channel, ms(5_000)).len(), 1);
    assert_eq!(channel.next_poll_at(), Some(ms(6_000)));
}

// endregion: Timers and errors
