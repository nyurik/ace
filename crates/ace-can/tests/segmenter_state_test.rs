//! Read-only state accessors of the segmenter.

use ace_can::isotp::address::IsoTpAddressingMode;
use ace_can::isotp::segmenter::{SegmentResult, Segmenter, SegmenterConfig};

fn segmenter() -> Segmenter<64> {
    Segmenter::new(SegmenterConfig::classic(IsoTpAddressingMode::Normal))
}

fn send_frame(s: &mut Segmenter<64>) {
    let mut out = [0u8; 8];
    assert!(matches!(
        s.next_frame(&mut out),
        Ok(SegmentResult::Frame { .. })
    ));
}

#[test]
fn a_new_segmenter_is_idle() {
    let s = segmenter();
    assert!(s.is_idle());
    assert!(!s.is_waiting_for_flow_control());
    assert_eq!(s.peer_st_min(), None);
}

#[test]
fn a_single_frame_transfer_goes_back_to_idle() {
    let mut s = segmenter();
    s.start(&[1, 2, 3]).unwrap();
    assert!(!s.is_idle(), "started");
    assert_eq!(s.peer_st_min(), None, "no flow control yet");
    send_frame(&mut s);
    assert!(s.is_idle());
}

#[test]
fn a_multi_frame_transfer_reports_each_phase() {
    let mut s = segmenter();
    s.start(&[0x11; 30]).unwrap();
    send_frame(&mut s);
    assert!(s.is_waiting_for_flow_control());
    assert!(!s.is_idle());
    assert_eq!(s.peer_st_min(), None);

    // Block size 2, STmin 0xF5 (500 us).
    s.handle_flow_control(&[0x30, 0x02, 0xF5]).unwrap();
    assert!(!s.is_waiting_for_flow_control());
    assert_eq!(s.peer_st_min(), Some(0xF5));

    send_frame(&mut s);
    assert_eq!(s.peer_st_min(), Some(0xF5));
    send_frame(&mut s);
    assert!(s.is_waiting_for_flow_control(), "end of the block");
    assert_eq!(s.peer_st_min(), None);

    s.handle_flow_control(&[0x30, 0x00, 0x0A]).unwrap();
    assert_eq!(
        s.peer_st_min(),
        Some(0x0A),
        "the latest flow control counts"
    );
    // 30 bytes: 6 in the first frame, then 7 + 7 + 7 + 3.
    send_frame(&mut s);
    assert!(!s.is_idle());
    send_frame(&mut s);
    assert!(s.is_idle(), "the last consecutive frame went out");
    assert_eq!(s.peer_st_min(), None);
}

#[test]
fn reset_returns_to_idle() {
    let mut s = segmenter();
    s.start(&[0x11; 20]).unwrap();
    send_frame(&mut s);
    s.reset();
    assert!(s.is_idle());
    assert!(!s.is_waiting_for_flow_control());
}
