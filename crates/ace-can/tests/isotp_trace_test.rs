//! ISO-TP trace tests: a `Reassembler` (receiver) and a `Segmenter` (sender) are driven step by
//! step and every call is logged as one line, `<time ms> <action> <bytes> -> <result>`. The
//! expected trace is an inline `insta` snapshot: review it, then accept with `just bless`.
//!
//! Frames are raw PCI bytes: the addressing byte of extended or mixed addressing is not part of
//! them (`ace-can` leaves it to the caller). All data is synthetic.
//!
//! The cases of the `can-iso-tp` sections are ported from can-iso-tp 0.3.0
//! (<https://github.com/conroy-cheers/can-iso-tp>, `tests/{demux_uds,edge_cases,integration,
//! rx_machine}.rs`), MIT OR Apache-2.0, copyright the can-iso-tp authors. They are re-expressed
//! against ace-can's sans-IO API (PCI bytes only, no CAN IDs). Where ace-can behaves differently
//! from can-iso-tp, the step is marked `differs from can-iso-tp`.

use std::fmt::{self, Display, Write as _};

use ace_can::IsoTpError;
use ace_can::isotp::address::IsoTpAddressingMode;
use ace_can::isotp::reassembler::{ReassembleResult, Reassembler, ReassemblerConfig};
use ace_can::isotp::segmenter::{SegmentResult, Segmenter, SegmenterConfig};
use ace_core::clock::{Duration, Instant};

// region: Harness

/// Receiver and sender settings that vary between cases.
struct Config {
    /// Block size the receiver advertises.
    block_size: u8,
    /// STmin the receiver advertises.
    st_min: u8,
    n_as: Duration,
    n_bs: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            block_size: 0,
            st_min: 0,
            n_as: Duration::from_millis(1_000),
            n_bs: Duration::from_millis(1_000),
        }
    }
}

/// A receiver and a sender (classic CAN, normal addressing) with a receive buffer of `RX` bytes and a 4095-byte send buffer,
/// and the log of everything done to them.
struct Trace<const RX: usize> {
    rx: Reassembler<RX>,
    tx: Segmenter<4095>,
    log: String,
}

fn ms(n: u64) -> Instant {
    Instant::from_micros(n * 1_000)
}

/// `0, 1, 2, ...` wrapping at 256.
fn seq(n: usize) -> Vec<u8> {
    (0..n).map(|i| u8::try_from(i % 256).unwrap_or(0)).collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn unhex(text: &str) -> Vec<u8> {
    text.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).expect("hex byte"))
        .collect()
}

/// A short byte string in full, a long one by its length.
fn show(bytes: &[u8]) -> String {
    if bytes.len() <= 32 {
        hex(bytes)
    } else {
        format!("{} bytes", bytes.len())
    }
}

/// Milliseconds with up to three decimals.
fn show_time(t: Instant) -> String {
    let micros = t.as_micros();
    let text = format!("{}.{:03}", micros / 1_000, micros % 1_000);
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn show_unit(result: Result<(), IsoTpError>) -> String {
    match result {
        Ok(()) => "ok".into(),
        Err(e) => format!("err {e:?}"),
    }
}

impl<const RX: usize> Default for Trace<RX> {
    fn default() -> Self {
        Self::new(Config::default())
    }
}

impl<const RX: usize> Trace<RX> {
    fn new(config: Config) -> Self {
        let rx = ReassemblerConfig {
            block_size: config.block_size,
            st_min: config.st_min,
            ..ReassemblerConfig::new(IsoTpAddressingMode::Normal)
        };
        let tx = SegmenterConfig {
            n_as: config.n_as,
            n_bs: config.n_bs,
            ..SegmenterConfig::classic(IsoTpAddressingMode::Normal)
        };
        Self {
            rx: Reassembler::new(rx),
            tx: Segmenter::new(tx),
            log: String::new(),
        }
    }

    /// Appends `<time> <action> <args> -> <result>`.
    fn log(&mut self, t: Instant, action: &str, args: &str, result: &str) {
        let args = if args.is_empty() {
            String::new()
        } else {
            format!("{args} ")
        };
        let _ = writeln!(self.log, "{} {action} {args}-> {result}", show_time(t));
    }

    fn show_rx(&self, result: Result<ReassembleResult, IsoTpError>) -> String {
        match result {
            Ok(ReassembleResult::InProgress) => "progress".into(),
            Ok(ReassembleResult::Complete { len }) => {
                let message = self.rx.message(len).expect("message is available");
                format!("complete {}", show(message))
            }
            Ok(ReassembleResult::FlowControl { frame, .. }) => format!("fc {}", hex(&frame)),
            Ok(ReassembleResult::SessionAborted { flow_control, .. }) => {
                format!("aborted {}", hex(&flow_control))
            }
            Err(e) => format!("err {e:?}"),
        }
    }

    /// Feeds a frame (hex text) to the receiver.
    fn rx(&mut self, t: Instant, frame: &str) {
        let result = self.rx.feed_at(&unhex(frame), t);
        let result = self.show_rx(result);
        self.log(t, "rx", frame, &result);
    }

    fn reset_rx(&mut self, t: Instant) {
        self.rx.reset();
        self.log(t, "reset_rx", "", "ok");
    }

    /// Starts the sender on `payload`.
    fn send(&mut self, t: Instant, payload: &[u8]) {
        let result = show_unit(self.tx.start(payload));
        self.log(t, "send", &show(payload), &result);
    }

    /// Asks the sender for its next frame.
    fn tx(&mut self, t: Instant) {
        let mut buf = [0u8; 64];
        let result = match self.tx.next_frame_at(&mut buf, t) {
            Ok(SegmentResult::Frame { len }) => format!("frame {}", hex(&buf[..len])),
            Ok(SegmentResult::WaitForFlowControl) => "wait_fc".into(),
            Ok(SegmentResult::Complete) => "done".into(),
            Ok(SegmentResult::WaitForSeparation { ready_at }) => {
                format!("sep {}", show_time(ready_at))
            }
            Err(e) => format!("err {e:?}"),
        };
        self.log(t, "tx", "", &result);
    }

    /// Hands a flow control frame (hex text) to the sender.
    fn fc(&mut self, t: Instant, frame: &str) {
        let result = show_unit(self.tx.handle_flow_control_at(&unhex(frame), t));
        self.log(t, "fc", frame, &result);
    }

    /// Tells the sender that the bus confirmed its last frame.
    fn confirm(&mut self, t: Instant) {
        self.tx.frame_confirmed(t);
        self.log(t, "confirm", "", "ok");
    }

    fn poll_tx(&mut self, t: Instant) {
        let result = show_unit(self.tx.poll_timeout(t));
        self.log(t, "poll_tx", "", &result);
    }

    /// Sends `payload` through the receiver, relaying its flow control to the sender, until the
    /// sender is done. A run of frames is logged as one line each for `tx` and `rx`, so the
    /// flow control points stay visible. Panics if the receiver's message differs from `payload`.
    fn pump(&mut self, t: Instant, payload: &[u8]) {
        self.send(t, payload);
        loop {
            let mut frames = 0;
            let mut last = Ok(ReassembleResult::InProgress);
            let sender = loop {
                let mut buf = [0u8; 64];
                match self.tx.next_frame_at(&mut buf, t) {
                    Ok(SegmentResult::Frame { len }) => {
                        assert!(matches!(last, Ok(ReassembleResult::InProgress)), "{last:?}");
                        frames += 1;
                        last = self.rx.feed_at(&buf[..len], t);
                    }
                    Ok(SegmentResult::WaitForFlowControl) => break "wait_fc",
                    Ok(SegmentResult::Complete) => break "done",
                    other => panic!("unexpected sender result {other:?}"),
                }
            };
            let run = format!("{frames} frame{}", if frames == 1 { "" } else { "s" });
            self.log(t, "tx", &run, sender);
            let flow_control = match last {
                Ok(ReassembleResult::FlowControl { frame, .. }) => Some(frame),
                Ok(ReassembleResult::Complete { len }) => {
                    assert_eq!(self.rx.message(len), Some(payload), "message differs");
                    None
                }
                _ => None,
            };
            let result = self.show_rx(last);
            self.log(t, "rx", &run, &result);
            match flow_control {
                Some(frame) => self.fc(t, &hex(&frame)),
                None => break,
            }
        }
    }
}

impl<const RX: usize> Display for Trace<RX> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.log.trim_end())
    }
}

// endregion: Harness

// region: Basic receive and send paths

#[test]
fn single_frame() {
    let mut t = Trace::<4095>::default();
    t.rx(ms(0), "02 3E 00");
    insta::assert_snapshot!(t, @"0 rx 02 3E 00 -> complete 3E 00");
}

#[test]
fn two_frame_receive() {
    let mut t = Trace::<4095>::default();
    t.rx(ms(0), "10 0A 00 01 02 03 04 05");
    t.rx(ms(1), "21 06 07 08 09");
    insta::assert_snapshot!(t, @"
    0 rx 10 0A 00 01 02 03 04 05 -> fc 30 00 00
    1 rx 21 06 07 08 09 -> complete 00 01 02 03 04 05 06 07 08 09
    ");
}

#[test]
fn two_frame_send_with_st_min() {
    let mut t = Trace::<4095>::default();
    t.send(ms(0), &seq(10));
    t.tx(ms(0));
    t.fc(ms(1), "30 00 05");
    t.tx(ms(1));
    insta::assert_snapshot!(t, @"
    0 send 00 01 02 03 04 05 06 07 08 09 -> ok
    0 tx -> frame 10 0A 00 01 02 03 04 05
    1 fc 30 00 05 -> ok
    1 tx -> frame 21 06 07 08 09
    ");
}

// endregion: Basic receive and send paths

// region: can-iso-tp: tests/demux_uds.rs

#[test]
fn demux_receives_functional_single_frame() {
    let mut t = Trace::<64>::default();
    t.rx(ms(0), "04 70 69 6E 67");
    insta::assert_snapshot!(t, @"0 rx 04 70 69 6E 67 -> complete 70 69 6E 67");
}

#[test]
fn demux_ignores_functional_multi_frame() {
    let mut t = Trace::<64>::default();
    // differs from can-iso-tp: its demux drops a first frame that arrives on the functional CAN ID
    // (functional addressing allows single frames only). ace-can's Reassembler sees PCI bytes without
    // any CAN ID, so it accepts the FF and answers with a flow control. The caller has to filter.
    t.rx(ms(0), "10 14 00 00 00 00 00 00");
    insta::assert_snapshot!(t, @"0 rx 10 14 00 00 00 00 00 00 -> fc 30 00 00");
}

#[test]
fn demux_can_send_functional_single_frame() {
    let mut t = Trace::<64>::default();
    t.send(ms(0), &[0x68, 0x65, 0x6C, 0x6C, 0x6F]);
    t.tx(ms(0));
    insta::assert_snapshot!(t, @"
    0 send 68 65 6C 6C 6F -> ok
    0 tx -> frame 05 68 65 6C 6C 6F
    ");
}

// endregion: can-iso-tp: tests/demux_uds.rs

// region: can-iso-tp: tests/edge_cases.rs

#[test]
fn zero_length_payload_sender_refuses_empty() {
    let mut t = Trace::<4095>::default();
    // differs from can-iso-tp: it sends an empty payload as an SF with length 0 and the receiver
    // delivers an empty message. ace-can's Segmenter::start refuses an empty payload.
    t.send(ms(0), &[]);
    insta::assert_snapshot!(t, @"0 send -> err InvalidLength");
}

#[test]
fn zero_length_payload_receiver_refuses_sf_dl_0() {
    let mut t = Trace::<4095>::default();
    // differs from can-iso-tp: it delivers an empty message. ace-can refuses an SF with length 0
    // (a lone 00 PCI byte is the CAN FD escape without its length byte).
    t.rx(ms(0), "00 00");
    t.rx(ms(0), "00");
    insta::assert_snapshot!(t, @"
    0 rx 00 00 -> err EmptySingleFrame
    0 rx 00 -> err FrameTooShort { actual: 1 }
    ");
}

#[test]
fn oversized_payload_triggers_overflow_on_both_sides() {
    let mut t = Trace::<16>::default();
    t.send(ms(0), &seq(20));
    t.tx(ms(0));
    // differs from can-iso-tp: its receiver returns RxOverflow to the caller after sending the
    // overflow flow control. ace-can's Reassembler returns the overflow flow control as a normal
    // result and no error.
    t.rx(ms(0), "10 14 00 01 02 03 04 05");
    // Sender side: ace-can reports overflow as PayloadTooLarge (can-iso-tp: Overflow).
    t.fc(ms(0), "32 00 00");
    insta::assert_snapshot!(t, @"
    0 send 00 01 02 03 04 05 06 07 08 09 0A 0B 0C 0D 0E 0F 10 11 12 13 -> ok
    0 tx -> frame 10 14 00 01 02 03 04 05
    0 rx 10 14 00 01 02 03 04 05 -> fc 32 00 00
    0 fc 32 00 00 -> err PayloadTooLarge
    ");
}

#[test]
fn st_min_pacing_blocks_until_deadline() {
    let mut t = Trace::<16>::default();
    t.send(ms(0), &seq(16));
    t.tx(ms(0));
    t.fc(ms(0), "30 00 7F");
    t.tx(ms(0));
    // Still before the STmin deadline: the sender must wait.
    t.tx(ms(0));
    t.tx(ms(100));
    t.tx(Instant::from_micros(126_999));
    t.tx(ms(200));
    t.tx(ms(200));
    insta::assert_snapshot!(t, @"
    0 send 00 01 02 03 04 05 06 07 08 09 0A 0B 0C 0D 0E 0F -> ok
    0 tx -> frame 10 10 00 01 02 03 04 05
    0 fc 30 00 7F -> ok
    0 tx -> frame 21 06 07 08 09 0A 0B 0C
    0 tx -> sep 127
    100 tx -> sep 127
    126.999 tx -> sep 127
    200 tx -> frame 22 0D 0E 0F
    200 tx -> done
    ");
}

#[test]
fn bad_sequence_number_is_rejected() {
    let mut t = Trace::<16>::default();
    t.rx(ms(0), "10 0A 01 02 03 04 05 06");
    t.rx(ms(0), "23 07 08 09 0A");
    // The session is over: a correct frame is now unexpected.
    t.rx(ms(0), "21 07 08 09 0A");
    insta::assert_snapshot!(t, @"
    0 rx 10 0A 01 02 03 04 05 06 -> fc 30 00 00
    0 rx 23 07 08 09 0A -> err SequenceError { expected: 1, actual: 3 }
    0 rx 21 07 08 09 0A -> err UnexpectedConsecutiveFrame
    ");
}

// endregion: can-iso-tp: tests/edge_cases.rs

// region: can-iso-tp: tests/rx_machine.rs

#[test]
fn rx_machine_happy_path_and_reset() {
    let mut t = Trace::<4095>::default();
    t.rx(ms(0), "02 AA BB");
    // After completion the reassembler is idle again: a consecutive frame is unexpected.
    t.rx(ms(0), "21 00");
    t.reset_rx(ms(0));
    t.rx(ms(0), "02 AA BB");
    insta::assert_snapshot!(t, @"
    0 rx 02 AA BB -> complete AA BB
    0 rx 21 00 -> err UnexpectedConsecutiveFrame
    0 reset_rx -> ok
    0 rx 02 AA BB -> complete AA BB
    ");
}

#[test]
fn rx_machine_sf_while_receiving() {
    let mut t = Trace::<16>::default();
    t.rx(ms(0), "10 0A 01 02 03 04 05 06");
    // differs from can-iso-tp: it reports UnexpectedPdu for an SF while a reception is running and
    // keeps the reception. ace-can delivers the SF and drops the reception, as ISO 15765-2 does
    // (an SF interrupts a running reception and is processed as a new message).
    t.rx(ms(0), "01 00");
    t.rx(ms(0), "21 07 08 09 0A");
    insta::assert_snapshot!(t, @"
    0 rx 10 0A 01 02 03 04 05 06 -> fc 30 00 00
    0 rx 01 00 -> complete 00
    0 rx 21 07 08 09 0A -> err UnexpectedConsecutiveFrame
    ");
}

#[test]
fn rx_machine_sf_longer_than_buffer() {
    let mut t = Trace::<16>::default();
    // The buffer is 16 bytes. A classic SF cannot exceed it, so the CAN FD escape form (SF_DL 17) is used.
    t.rx(
        ms(0),
        "00 11 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00",
    );
    insta::assert_snapshot!(t, @"0 rx 00 11 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 -> err PayloadTooLarge");
}

#[test]
fn rx_machine_ff_restarts_reception() {
    let mut t = Trace::<16>::default();
    t.rx(ms(0), "10 0C 11 11 11 11 11 11");
    t.rx(ms(0), "10 0A 22 22 22 22 22 22");
    t.rx(ms(0), "21 33 33 33 33");
    insta::assert_snapshot!(t, @"
    0 rx 10 0C 11 11 11 11 11 11 -> fc 30 00 00
    0 rx 10 0A 22 22 22 22 22 22 -> aborted 30 00 00
    0 rx 21 33 33 33 33 -> complete 22 22 22 22 22 22 33 33 33 33
    ");
}

#[test]
fn rx_machine_cf_while_idle() {
    let mut t = Trace::<16>::default();
    t.rx(ms(0), "21 00");
    insta::assert_snapshot!(t, @"0 rx 21 00 -> err UnexpectedConsecutiveFrame");
}

#[test]
fn rx_machine_ff_shorter_than_single_frame() {
    let mut t = Trace::<16>::default();
    // differs from can-iso-tp: it accepts an FF with FF_DL 2 (and sends a flow control), then rejects
    // the CF with a bad sequence number. ace-can refuses the FF itself: a message that fits in a
    // single frame must not use a first frame (ISO 15765-2).
    t.rx(ms(0), "10 02 AA AA AA AA AA AA");
    t.rx(ms(0), "22 00");
    insta::assert_snapshot!(t, @"
    0 rx 10 02 AA AA AA AA AA AA -> err InvalidLength
    0 rx 22 00 -> err UnexpectedConsecutiveFrame
    ");
}

#[test]
fn rx_machine_bad_sequence_number() {
    let mut t = Trace::<16>::default();
    t.rx(ms(0), "10 0A AA AA AA AA AA AA");
    t.rx(ms(0), "22 00 00 00 00");
    insta::assert_snapshot!(t, @"
    0 rx 10 0A AA AA AA AA AA AA -> fc 30 00 00
    0 rx 22 00 00 00 00 -> err SequenceError { expected: 1, actual: 2 }
    ");
}

#[test]
fn rx_buffer_owned_path() {
    let mut t = Trace::<4095>::default();
    t.rx(ms(0), "02 AA BB");
    insta::assert_snapshot!(t, @"0 rx 02 AA BB -> complete AA BB");
}

#[test]
fn rx_machine_flow_control_uses_runtime_values() {
    let mut t = Trace::<4095>::new(Config {
        block_size: 34,
        st_min: 50,
        ..Config::default()
    });
    t.rx(ms(0), "10 14 11 11 11 11 11 11");
    insta::assert_snapshot!(t, @"0 rx 10 14 11 11 11 11 11 11 -> fc 30 22 32");
}

#[test]
fn rx_machine_flow_control_at_block_boundaries() {
    let mut t = Trace::<4095>::new(Config {
        block_size: 2,
        ..Config::default()
    });
    // can-iso-tp changes the advertised BS and STmin between two frames. The runner cannot change
    // the configuration within a case, so only the fixed-parameter block boundary is ported.
    t.rx(ms(0), "10 1E AA AA AA AA AA AA");
    t.rx(ms(0), "21 BB BB BB BB BB BB BB");
    t.rx(ms(0), "22 CC CC CC CC CC CC CC");
    t.rx(ms(0), "23 DD DD DD DD DD DD DD");
    // Completion wins over the block boundary: no flow control after the last frame.
    t.rx(ms(0), "24 EE EE EE");
    insta::assert_snapshot!(t, @"
    0 rx 10 1E AA AA AA AA AA AA -> fc 30 02 00
    0 rx 21 BB BB BB BB BB BB BB -> progress
    0 rx 22 CC CC CC CC CC CC CC -> fc 30 02 00
    0 rx 23 DD DD DD DD DD DD DD -> progress
    0 rx 24 EE EE EE -> complete AA AA AA AA AA AA BB BB BB BB BB BB BB CC CC CC CC CC CC CC DD DD DD DD DD DD DD EE EE EE
    ");
}

// endregion: can-iso-tp: tests/rx_machine.rs

// region: can-iso-tp: tests/integration.rs

#[test]
fn single_frame_roundtrip() {
    let mut t = Trace::<4095>::default();
    t.send(ms(0), &[0x01, 0x02, 0x03, 0x04]);
    t.tx(ms(0));
    t.rx(ms(0), "04 01 02 03 04");
    insta::assert_snapshot!(t, @"
    0 send 01 02 03 04 -> ok
    0 tx -> frame 04 01 02 03 04
    0 rx 04 01 02 03 04 -> complete 01 02 03 04
    ");
}

#[test]
fn multi_frame_flow_control_path() {
    let mut t = Trace::<4095>::new(Config {
        block_size: 4,
        ..Config::default()
    });
    t.send(ms(0), &seq(20));
    t.tx(ms(0));
    t.rx(ms(0), "10 14 00 01 02 03 04 05");
    t.fc(ms(0), "30 04 00");
    t.tx(ms(0));
    t.rx(ms(0), "21 06 07 08 09 0A 0B 0C");
    t.tx(ms(0));
    t.rx(ms(0), "22 0D 0E 0F 10 11 12 13");
    t.tx(ms(0));
    insta::assert_snapshot!(t, @"
    0 send 00 01 02 03 04 05 06 07 08 09 0A 0B 0C 0D 0E 0F 10 11 12 13 -> ok
    0 tx -> frame 10 14 00 01 02 03 04 05
    0 rx 10 14 00 01 02 03 04 05 -> fc 30 04 00
    0 fc 30 04 00 -> ok
    0 tx -> frame 21 06 07 08 09 0A 0B 0C
    0 rx 21 06 07 08 09 0A 0B 0C -> progress
    0 tx -> frame 22 0D 0E 0F 10 11 12 13
    0 rx 22 0D 0E 0F 10 11 12 13 -> complete 00 01 02 03 04 05 06 07 08 09 0A 0B 0C 0D 0E 0F 10 11 12 13
    0 tx -> done
    ");
}

#[test]
fn long_payload_over_multiple_nodes() {
    let mut t = Trace::<4095>::new(Config {
        block_size: 8,
        ..Config::default()
    });
    t.pump(ms(0), &seq(200));
    insta::assert_snapshot!(t, @"
    0 send 200 bytes -> ok
    0 tx 1 frame -> wait_fc
    0 rx 1 frame -> fc 30 08 00
    0 fc 30 08 00 -> ok
    0 tx 8 frames -> wait_fc
    0 rx 8 frames -> fc 30 08 00
    0 fc 30 08 00 -> ok
    0 tx 8 frames -> wait_fc
    0 rx 8 frames -> fc 30 08 00
    0 fc 30 08 00 -> ok
    0 tx 8 frames -> wait_fc
    0 rx 8 frames -> fc 30 08 00
    0 fc 30 08 00 -> ok
    0 tx 4 frames -> done
    0 rx 4 frames -> complete 200 bytes
    ");
}

#[test]
fn back_to_back_long_messages() {
    let mut t = Trace::<4095>::new(Config {
        block_size: 4,
        ..Config::default()
    });
    t.pump(ms(0), &seq(120));
    t.pump(ms(0), &seq(260)[120..]);
    insta::assert_snapshot!(t, @"
    0 send 120 bytes -> ok
    0 tx 1 frame -> wait_fc
    0 rx 1 frame -> fc 30 04 00
    0 fc 30 04 00 -> ok
    0 tx 4 frames -> wait_fc
    0 rx 4 frames -> fc 30 04 00
    0 fc 30 04 00 -> ok
    0 tx 4 frames -> wait_fc
    0 rx 4 frames -> fc 30 04 00
    0 fc 30 04 00 -> ok
    0 tx 4 frames -> wait_fc
    0 rx 4 frames -> fc 30 04 00
    0 fc 30 04 00 -> ok
    0 tx 4 frames -> wait_fc
    0 rx 4 frames -> fc 30 04 00
    0 fc 30 04 00 -> ok
    0 tx 1 frame -> done
    0 rx 1 frame -> complete 120 bytes
    0 send 140 bytes -> ok
    0 tx 1 frame -> wait_fc
    0 rx 1 frame -> fc 30 04 00
    0 fc 30 04 00 -> ok
    0 tx 4 frames -> wait_fc
    0 rx 4 frames -> fc 30 04 00
    0 fc 30 04 00 -> ok
    0 tx 4 frames -> wait_fc
    0 rx 4 frames -> fc 30 04 00
    0 fc 30 04 00 -> ok
    0 tx 4 frames -> wait_fc
    0 rx 4 frames -> fc 30 04 00
    0 fc 30 04 00 -> ok
    0 tx 4 frames -> wait_fc
    0 rx 4 frames -> fc 30 04 00
    0 fc 30 04 00 -> ok
    0 tx 4 frames -> done
    0 rx 4 frames -> complete 140 bytes
    ");
}

#[test]
fn blocking_multi_frame_roundtrip() {
    let mut t = Trace::<4095>::new(Config {
        block_size: 4,
        ..Config::default()
    });
    t.pump(ms(0), &seq(96));
    insta::assert_snapshot!(t, @"
    0 send 96 bytes -> ok
    0 tx 1 frame -> wait_fc
    0 rx 1 frame -> fc 30 04 00
    0 fc 30 04 00 -> ok
    0 tx 4 frames -> wait_fc
    0 rx 4 frames -> fc 30 04 00
    0 fc 30 04 00 -> ok
    0 tx 4 frames -> wait_fc
    0 rx 4 frames -> fc 30 04 00
    0 fc 30 04 00 -> ok
    0 tx 4 frames -> wait_fc
    0 rx 4 frames -> fc 30 04 00
    0 fc 30 04 00 -> ok
    0 tx 1 frame -> done
    0 rx 1 frame -> complete 96 bytes
    ");
}

#[test]
fn blocking_send_and_recv_report_overflow() {
    let mut t = Trace::<16>::new(Config {
        block_size: 4,
        ..Config::default()
    });
    t.send(ms(0), &seq(32));
    t.tx(ms(0));
    // differs from can-iso-tp: its receiver also fails with RxOverflow. ace-can returns the overflow
    // flow control (BS and STmin 0 even though the receiver is configured with BS 4) and no error.
    t.rx(ms(0), "10 20 00 01 02 03 04 05");
    // differs from can-iso-tp: Overflow on the sender side. ace-can reports PayloadTooLarge.
    t.fc(ms(0), "32 00 00");
    // The receiver dropped the message: the consecutive frames that follow are unexpected.
    t.rx(ms(0), "21 06 07 08 09 0A 0B 0C");
    insta::assert_snapshot!(t, @"
    0 send 00 01 02 03 04 05 06 07 08 09 0A 0B 0C 0D 0E 0F 10 11 12 13 14 15 16 17 18 19 1A 1B 1C 1D 1E 1F -> ok
    0 tx -> frame 10 20 00 01 02 03 04 05
    0 rx 10 20 00 01 02 03 04 05 -> fc 32 00 00
    0 fc 32 00 00 -> err PayloadTooLarge
    0 rx 21 06 07 08 09 0A 0B 0C -> err UnexpectedConsecutiveFrame
    ");
}

#[test]
fn blocking_send_times_out_unconfirmed() {
    let mut t = Trace::<4095>::new(Config {
        block_size: 4,
        n_as: Duration::from_millis(50),
        n_bs: Duration::from_millis(50),
        ..Config::default()
    });
    t.send(ms(0), &seq(64));
    t.tx(ms(0));
    t.poll_tx(ms(0));
    t.poll_tx(ms(49));
    // differs from can-iso-tp: it reports N_As here only because the mock bus never confirms the
    // frame. ace-can runs N_As and N_Bs separately: N_As until frame_confirmed, then N_Bs.
    t.poll_tx(ms(50));
    insta::assert_snapshot!(t, @"
    0 send 64 bytes -> ok
    0 tx -> frame 10 40 00 01 02 03 04 05
    0 poll_tx -> ok
    49 poll_tx -> ok
    50 poll_tx -> err TimeoutNAs
    ");
}

#[test]
fn blocking_send_times_out_without_flow_control() {
    let mut t = Trace::<4095>::new(Config {
        block_size: 4,
        n_as: Duration::from_millis(50),
        n_bs: Duration::from_millis(50),
        ..Config::default()
    });
    t.send(ms(0), &seq(64));
    t.tx(ms(0));
    t.confirm(ms(1));
    t.poll_tx(ms(50));
    t.poll_tx(ms(51));
    insta::assert_snapshot!(t, @"
    0 send 64 bytes -> ok
    0 tx -> frame 10 40 00 01 02 03 04 05
    1 confirm -> ok
    50 poll_tx -> ok
    51 poll_tx -> err TimeoutNBs
    ");
}

// endregion: can-iso-tp: tests/integration.rs
