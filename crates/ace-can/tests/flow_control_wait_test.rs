//! FC WAIT handling on the sender: N_Bs restarts on every WAIT, and an optional limit (the
//! sender-side counterpart of the receiver's N_WFTmax) bounds
//! how many WAITs in a row the receiver may send.

use ace_can::IsoTpError;
use ace_can::isotp::address::IsoTpAddressingMode;
use ace_can::isotp::segmenter::{SegmentResult, Segmenter, SegmenterConfig};
use ace_core::clock::{Duration, Instant};

const WAIT: [u8; 3] = [0x31, 0x00, 0x00];
const CONTINUE: [u8; 3] = [0x30, 0x00, 0x00];

fn ms(n: u64) -> Instant {
    Instant::from_micros(n * 1_000)
}

/// A segmenter that has sent the first frame of a 20-byte message and awaits flow control.
fn after_first_frame(max_wait_frames: Option<u8>) -> Segmenter<64> {
    let mut config = SegmenterConfig::classic(IsoTpAddressingMode::Normal);
    config.n_bs = Duration::from_millis(100);
    let mut s = Segmenter::new(config);
    if let Some(max) = max_wait_frames {
        s = s.with_max_wait_frames(max);
    }
    s.start(&[0x11; 20]).unwrap();
    let mut out = [0u8; 8];
    assert!(matches!(
        s.next_frame_at(&mut out, ms(0)),
        Ok(SegmentResult::Frame { len: 8 })
    ));
    s
}

fn next(s: &mut Segmenter<64>, now: Instant) -> Result<SegmentResult, IsoTpError> {
    let mut out = [0u8; 8];
    s.next_frame_at(&mut out, now)
}

#[test]
fn without_a_limit_any_number_of_waits_is_accepted() {
    let mut s = after_first_frame(None);
    for i in 1..=300u64 {
        s.handle_flow_control_at(&WAIT, ms(i))
            .expect("WAIT accepted");
    }
    s.handle_flow_control_at(&CONTINUE, ms(301)).unwrap();
    assert!(matches!(
        next(&mut s, ms(301)),
        Ok(SegmentResult::Frame { .. })
    ));
}

#[test]
fn up_to_the_limit_waits_are_accepted_then_continue_to_send_resumes() {
    let mut s = after_first_frame(Some(3));
    for i in 1..=3 {
        s.handle_flow_control_at(&WAIT, ms(i))
            .expect("within the limit");
    }
    s.handle_flow_control_at(&CONTINUE, ms(4)).unwrap();
    assert!(matches!(
        next(&mut s, ms(4)),
        Ok(SegmentResult::Frame { .. })
    ));
}

#[test]
fn one_wait_more_than_the_limit_ends_the_transfer() {
    let mut s = after_first_frame(Some(3));
    for i in 1..=3 {
        s.handle_flow_control_at(&WAIT, ms(i)).unwrap();
    }
    assert_eq!(
        s.handle_flow_control_at(&WAIT, ms(4)),
        Err(IsoTpError::WaitLimit)
    );
    assert!(
        matches!(next(&mut s, ms(5)), Ok(SegmentResult::Complete)),
        "the segmenter is idle"
    );
}

#[test]
fn a_limit_of_zero_refuses_the_first_wait() {
    let mut s = after_first_frame(Some(0));
    assert_eq!(s.handle_flow_control(&WAIT), Err(IsoTpError::WaitLimit));
}

#[test]
fn the_count_restarts_after_continue_to_send() {
    // Block size 1: every consecutive frame is followed by another flow control.
    let mut s = after_first_frame(Some(1));
    s.handle_flow_control_at(&WAIT, ms(1)).unwrap();
    s.handle_flow_control_at(&[0x30, 0x01, 0x00], ms(2))
        .unwrap();
    assert!(matches!(
        next(&mut s, ms(2)),
        Ok(SegmentResult::Frame { .. })
    ));
    assert!(matches!(
        next(&mut s, ms(2)),
        Ok(SegmentResult::WaitForFlowControl)
    ));

    // The next block may again see one WAIT.
    s.handle_flow_control_at(&WAIT, ms(3))
        .expect("count restarted");
    assert_eq!(
        s.handle_flow_control_at(&WAIT, ms(4)),
        Err(IsoTpError::WaitLimit)
    );
}

#[test]
fn every_wait_restarts_n_bs() {
    // N_Bs is 100 ms. WAITs every 90 ms keep the transfer alive well past 100 ms.
    let mut s = after_first_frame(None);
    for i in 1..=5 {
        s.handle_flow_control_at(&WAIT, ms(90 * i)).unwrap();
    }
    assert_eq!(s.poll_timeout(ms(450 + 99)), Ok(()));
    assert_eq!(s.poll_timeout(ms(450 + 100)), Err(IsoTpError::TimeoutNBs));
}
