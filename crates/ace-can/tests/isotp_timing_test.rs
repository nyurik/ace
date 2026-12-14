//! ISO-TP padding, STmin enforcement and the N_As, N_Bs and N_Cr timers.
//!
//! All times come from the `Instant` the test passes in. Expiry is `now >= deadline`.

use ace_can::IsoTpError;
use ace_can::isotp::address::IsoTpAddressingMode;
use ace_can::isotp::reassembler::{ReassembleResult, Reassembler, ReassemblerConfig};
use ace_can::isotp::segmenter::{SegmentResult, Segmenter, SegmenterConfig};
use ace_core::clock::{Duration, Instant};

const NORMAL: IsoTpAddressingMode = IsoTpAddressingMode::Normal;

fn ms(n: u64) -> Instant {
    Instant::from_micros(n * 1_000)
}

fn segmenter(config: SegmenterConfig) -> Segmenter<64> {
    Segmenter::new(config)
}

fn frame_len(result: Result<SegmentResult, IsoTpError>) -> usize {
    match result.expect("no error") {
        SegmentResult::Frame { len } => len,
        other => panic!("expected a frame, got {other:?}"),
    }
}

// region: Padding

#[test]
fn frames_are_not_padded_by_default() {
    let mut s = segmenter(SegmenterConfig::classic(NORMAL));
    s.start(&[1, 2, 3]).unwrap();
    let mut out = [0u8; 8];
    assert_eq!(frame_len(s.next_frame(&mut out)), 4);
}

#[test]
fn a_single_frame_and_the_last_consecutive_frame_are_padded() {
    let config = SegmenterConfig {
        padding: Some(0xCC),
        ..SegmenterConfig::classic(NORMAL)
    };

    let mut s = segmenter(config.clone());
    s.start(&[1, 2, 3]).unwrap();
    let mut out = [0u8; 8];
    assert_eq!(frame_len(s.next_frame(&mut out)), 8);
    assert_eq!(out, [0x03, 1, 2, 3, 0xCC, 0xCC, 0xCC, 0xCC]);

    // 10 bytes: the first frame carries 6, so the consecutive frame carries 4 and is padded.
    let mut s = segmenter(config);
    s.start(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]).unwrap();
    assert_eq!(frame_len(s.next_frame(&mut out)), 8);
    s.handle_flow_control(&[0x30, 0, 0]).unwrap();
    assert_eq!(frame_len(s.next_frame(&mut out)), 8);
    assert_eq!(out, [0x21, 7, 8, 9, 10, 0xCC, 0xCC, 0xCC]);
}

#[test]
fn a_flow_control_frame_is_padded_on_request() {
    let config = ReassemblerConfig {
        padding: Some(0x55),
        ..ReassemblerConfig::new(NORMAL)
    };
    let r: Reassembler<32> = Reassembler::new(config);

    let mut frame = [0x30, 0x00, 0x00, 0, 0, 0, 0, 0];
    assert_eq!(r.pad(&mut frame, 3), Ok(8));
    assert_eq!(frame, [0x30, 0, 0, 0x55, 0x55, 0x55, 0x55, 0x55]);

    let plain: Reassembler<32> = Reassembler::new(ReassemblerConfig::new(NORMAL));
    let mut frame = [0x30, 0x00, 0x00, 0, 0, 0, 0, 0];
    assert_eq!(plain.pad(&mut frame, 3), Ok(3));
}

// endregion: Padding

// region: STmin

/// 20 bytes: a first frame with 6, then consecutive frames of 7 and 7.
fn started_after_first_frame(st_min: u8) -> Segmenter<64> {
    let mut s = segmenter(SegmenterConfig::classic(NORMAL));
    s.start(&[0xAA; 20]).unwrap();
    let mut out = [0u8; 8];
    assert_eq!(frame_len(s.next_frame_at(&mut out, ms(0))), 8);
    s.frame_confirmed(ms(0));
    s.handle_flow_control_at(&[0x30, 0, st_min], ms(1)).unwrap();
    s
}

#[test]
fn st_min_holds_back_the_next_consecutive_frame() {
    let mut s = started_after_first_frame(10);
    let mut out = [0u8; 8];

    // The first consecutive frame goes at once.
    assert_eq!(frame_len(s.next_frame_at(&mut out, ms(1))), 8);
    s.frame_confirmed(ms(1));

    // The next one waits 10 ms from the last.
    assert_eq!(
        s.next_frame_at(&mut out, ms(10)),
        Ok(SegmentResult::WaitForSeparation { ready_at: ms(11) })
    );
    assert_eq!(frame_len(s.next_frame_at(&mut out, ms(11))), 8);
}

#[test]
fn st_min_in_microseconds_and_reserved_values() {
    let mut out = [0u8; 8];

    // 0xF3 is 300 microseconds.
    let mut s = started_after_first_frame(0xF3);
    frame_len(s.next_frame_at(&mut out, ms(1)));
    s.frame_confirmed(ms(1));
    assert_eq!(
        s.next_frame_at(&mut out, Instant::from_micros(1_299)),
        Ok(SegmentResult::WaitForSeparation {
            ready_at: Instant::from_micros(1_300)
        })
    );
    assert_eq!(
        frame_len(s.next_frame_at(&mut out, Instant::from_micros(1_300))),
        8
    );

    // 0x80 is reserved and counts as 127 ms.
    let mut s = started_after_first_frame(0x80);
    frame_len(s.next_frame_at(&mut out, ms(1)));
    s.frame_confirmed(ms(1));
    assert_eq!(
        s.next_frame_at(&mut out, ms(100)),
        Ok(SegmentResult::WaitForSeparation { ready_at: ms(128) })
    );
}

#[test]
fn st_min_zero_never_waits() {
    let mut s = started_after_first_frame(0);
    let mut out = [0u8; 8];
    frame_len(s.next_frame_at(&mut out, ms(1)));
    s.frame_confirmed(ms(1));
    assert_eq!(frame_len(s.next_frame_at(&mut out, ms(1))), 8);
}

// endregion: STmin

// region: N_As

#[test]
fn n_as_expires_without_a_confirmation() {
    let mut s = segmenter(SegmenterConfig::classic(NORMAL));
    s.start(&[1, 2, 3]).unwrap();
    let mut out = [0u8; 8];
    frame_len(s.next_frame_at(&mut out, ms(0)));

    assert_eq!(s.poll_timeout(ms(999)), Ok(()));
    assert_eq!(s.poll_timeout(ms(1_000)), Err(IsoTpError::TimeoutNAs));
}

#[test]
fn n_as_does_not_expire_after_a_confirmation() {
    let mut s = segmenter(SegmenterConfig::classic(NORMAL));
    s.start(&[1, 2, 3]).unwrap();
    let mut out = [0u8; 8];
    frame_len(s.next_frame_at(&mut out, ms(0)));
    s.frame_confirmed(ms(5));

    assert_eq!(s.poll_timeout(ms(60_000)), Ok(()));
}

#[test]
fn n_as_is_configurable() {
    let config = SegmenterConfig {
        n_as: Duration::from_millis(50),
        ..SegmenterConfig::classic(NORMAL)
    };
    let mut s = segmenter(config);
    s.start(&[1, 2, 3]).unwrap();
    let mut out = [0u8; 8];
    frame_len(s.next_frame_at(&mut out, ms(0)));

    assert_eq!(s.poll_timeout(ms(49)), Ok(()));
    assert_eq!(s.poll_timeout(ms(50)), Err(IsoTpError::TimeoutNAs));
}

// endregion: N_As

// region: N_Bs

fn after_first_frame_confirmed(config: SegmenterConfig) -> Segmenter<64> {
    let mut s = segmenter(config);
    s.start(&[0xAA; 20]).unwrap();
    let mut out = [0u8; 8];
    frame_len(s.next_frame_at(&mut out, ms(0)));
    s.frame_confirmed(ms(0));
    s
}

#[test]
fn n_bs_expires_without_flow_control() {
    let mut s = after_first_frame_confirmed(SegmenterConfig::classic(NORMAL));
    assert_eq!(s.poll_timeout(ms(999)), Ok(()));
    assert_eq!(s.poll_timeout(ms(1_000)), Err(IsoTpError::TimeoutNBs));

    // The session is over.
    let mut out = [0u8; 8];
    assert_eq!(
        s.next_frame_at(&mut out, ms(1_001)),
        Ok(SegmentResult::Complete)
    );
}

#[test]
fn n_bs_does_not_expire_once_flow_control_arrives() {
    let mut s = after_first_frame_confirmed(SegmenterConfig::classic(NORMAL));
    s.handle_flow_control_at(&[0x30, 0, 0], ms(999)).unwrap();
    assert_eq!(s.poll_timeout(ms(60_000)), Ok(()));
}

#[test]
fn a_wait_flow_control_restarts_n_bs() {
    let mut s = after_first_frame_confirmed(SegmenterConfig::classic(NORMAL));
    s.handle_flow_control_at(&[0x31, 0, 0], ms(900)).unwrap();

    assert_eq!(s.poll_timeout(ms(1_899)), Ok(()));
    assert_eq!(s.poll_timeout(ms(1_900)), Err(IsoTpError::TimeoutNBs));
}

#[test]
fn n_bs_is_configurable() {
    let config = SegmenterConfig {
        n_bs: Duration::from_millis(200),
        ..SegmenterConfig::classic(NORMAL)
    };
    let mut s = after_first_frame_confirmed(config);
    assert_eq!(s.poll_timeout(ms(199)), Ok(()));
    assert_eq!(s.poll_timeout(ms(200)), Err(IsoTpError::TimeoutNBs));
}

#[test]
fn n_bs_runs_again_at_the_end_of_a_block() {
    let mut s = segmenter(SegmenterConfig::classic(NORMAL));
    s.start(&[0xAA; 30]).unwrap();
    let mut out = [0u8; 8];
    frame_len(s.next_frame_at(&mut out, ms(0)));
    s.frame_confirmed(ms(0));
    // A block of one consecutive frame.
    s.handle_flow_control_at(&[0x30, 1, 0], ms(1)).unwrap();
    frame_len(s.next_frame_at(&mut out, ms(2)));
    s.frame_confirmed(ms(2));

    assert_eq!(s.poll_timeout(ms(1_001)), Ok(()));
    assert_eq!(s.poll_timeout(ms(1_002)), Err(IsoTpError::TimeoutNBs));
}

// endregion: N_Bs

// region: N_Cr

fn first_frame(total: u8) -> [u8; 8] {
    [0x10, total, 1, 2, 3, 4, 5, 6]
}

#[test]
fn n_cr_expires_when_the_next_frame_is_late() {
    let mut r: Reassembler<32> = Reassembler::new(ReassemblerConfig::new(NORMAL));
    assert!(matches!(
        r.feed_at(&first_frame(20), ms(0)),
        Ok(ReassembleResult::FlowControl { .. })
    ));

    // A consecutive frame at exactly the deadline is late.
    assert_eq!(
        r.feed_at(&[0x21, 7, 8, 9, 10, 11, 12, 13], ms(1_000)),
        Err(IsoTpError::TimeoutNCr)
    );
    // The session is gone.
    assert_eq!(
        r.feed_at(&[0x22, 14, 15, 16, 17, 18, 19, 20], ms(1_001)),
        Err(IsoTpError::UnexpectedConsecutiveFrame)
    );
}

#[test]
fn n_cr_does_not_expire_when_frames_arrive_in_time() {
    let mut r: Reassembler<32> = Reassembler::new(ReassemblerConfig::new(NORMAL));
    r.feed_at(&first_frame(20), ms(0)).unwrap();

    assert_eq!(
        r.feed_at(&[0x21, 7, 8, 9, 10, 11, 12, 13], ms(999)),
        Ok(ReassembleResult::InProgress)
    );
    // Each frame restarts the timer.
    assert_eq!(
        r.feed_at(&[0x22, 14, 15, 16, 17, 18, 19, 20], ms(1_998)),
        Ok(ReassembleResult::Complete { len: 20 })
    );
    // A finished message has no deadline.
    assert_eq!(r.poll_timeout(ms(100_000)), Ok(()));
}

#[test]
fn n_cr_is_found_by_polling_and_is_configurable() {
    let config = ReassemblerConfig {
        n_cr: Duration::from_millis(100),
        ..ReassemblerConfig::new(NORMAL)
    };
    let mut r: Reassembler<32> = Reassembler::new(config);
    r.feed_at(&first_frame(20), ms(0)).unwrap();

    assert_eq!(r.poll_timeout(ms(99)), Ok(()));
    assert_eq!(r.poll_timeout(ms(100)), Err(IsoTpError::TimeoutNCr));
}

#[test]
fn feed_without_a_clock_has_no_deadline() {
    let mut r: Reassembler<32> = Reassembler::new(ReassemblerConfig::new(NORMAL));
    r.feed(&first_frame(20)).unwrap();
    assert_eq!(r.poll_timeout(ms(1_000_000)), Ok(()));
}

// endregion: N_Cr
