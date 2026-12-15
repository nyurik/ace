//! With extended or mixed addressing the caller puts an address byte in front of every frame,
//! so the segmenter must leave room for it: an 8-byte classic frame carries 7 bytes of PCI and
//! data.

use ace_can::isotp::address::IsoTpAddressingMode;
use ace_can::isotp::reassembler::{ReassembleResult, Reassembler, ReassemblerConfig};
use ace_can::isotp::segmenter::{SegmentResult, Segmenter, SegmenterConfig};

fn frames(mode: IsoTpAddressingMode, payload: &[u8]) -> Vec<Vec<u8>> {
    let mut s = Segmenter::<64>::new(SegmenterConfig::classic(mode));
    s.start(payload).unwrap();
    let mut frames = Vec::new();
    loop {
        let mut out = [0u8; 8];
        match s.next_frame(&mut out).unwrap() {
            SegmentResult::Frame { len } => frames.push(out[..len].to_vec()),
            SegmentResult::WaitForFlowControl => s.handle_flow_control(&[0x30, 0, 0]).unwrap(),
            SegmentResult::Complete => return frames,
            SegmentResult::WaitForSeparation { .. } => unreachable!("next_frame has no clock"),
        }
    }
}

#[test]
fn every_frame_leaves_room_for_the_address_byte() {
    for mode in [IsoTpAddressingMode::Extended, IsoTpAddressingMode::Mixed] {
        for len in 1..=40 {
            let payload: Vec<u8> = (0..len).collect();
            for frame in frames(mode.clone(), &payload) {
                assert!(
                    frame.len() <= 7,
                    "{mode:?}, {len} bytes: frame {frame:02X?}"
                );
            }
        }
    }
}

#[test]
fn six_bytes_fit_a_single_frame_and_seven_need_a_first_frame() {
    let mode = IsoTpAddressingMode::Extended;
    assert_eq!(
        frames(mode.clone(), &[1, 2, 3, 4, 5, 6]),
        [vec![0x06, 1, 2, 3, 4, 5, 6]]
    );
    assert_eq!(
        frames(mode, &[1, 2, 3, 4, 5, 6, 7]),
        [vec![0x10, 0x07, 1, 2, 3, 4, 5], vec![0x21, 6, 7]]
    );
}

#[test]
fn normal_addressing_is_unchanged() {
    let mode = IsoTpAddressingMode::Normal;
    assert_eq!(
        frames(mode.clone(), &[1, 2, 3, 4, 5, 6, 7]),
        [vec![0x07, 1, 2, 3, 4, 5, 6, 7]]
    );
    assert_eq!(
        frames(mode, &[1, 2, 3, 4, 5, 6, 7, 8]),
        [vec![0x10, 0x08, 1, 2, 3, 4, 5, 6], vec![0x21, 7, 8]]
    );
}

#[test]
fn a_receiver_with_the_same_addressing_reassembles_the_frames() {
    let mode = IsoTpAddressingMode::Extended;
    let payload: Vec<u8> = (0..30).collect();
    let mut r = Reassembler::<64>::new(ReassemblerConfig::new(mode.clone()));
    let mut result = None;
    for frame in frames(mode, &payload) {
        result = Some(r.feed(&frame).unwrap());
    }
    assert_eq!(result, Some(ReassembleResult::Complete { len: 30 }));
    assert_eq!(r.message(30), Some(&payload[..]));
}
