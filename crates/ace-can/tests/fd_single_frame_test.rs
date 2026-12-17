//! CAN FD single frames: sized from the configured frame length, and the escape form (SF_DL in
//! the second byte) whenever the frame is longer than 8 bytes.

use ace_can::isotp::address::IsoTpAddressingMode;
use ace_can::isotp::reassembler::{ReassembleResult, Reassembler, ReassemblerConfig};
use ace_can::isotp::segmenter::{SegmentResult, Segmenter, SegmenterConfig};

fn first_frame(mode: IsoTpAddressingMode, frame_len: usize, payload: &[u8]) -> Vec<u8> {
    let mut config = SegmenterConfig::fd(mode);
    config.max_frame_data_len = frame_len;
    let mut s = Segmenter::<128>::new(config);
    s.start(payload).unwrap();
    let mut out = [0u8; 64];
    match s.next_frame(&mut out).unwrap() {
        SegmentResult::Frame { len } => out[..len].to_vec(),
        other => panic!("expected a frame, got {other:?}"),
    }
}

#[test]
fn up_to_seven_bytes_use_the_short_form() {
    let frame = first_frame(IsoTpAddressingMode::Normal, 64, &[1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(frame, [0x07, 1, 2, 3, 4, 5, 6, 7]);
}

#[test]
fn eight_to_fifteen_bytes_use_the_escape_form() {
    let payload: Vec<u8> = (1..=12).collect();
    let frame = first_frame(IsoTpAddressingMode::Normal, 64, &payload);
    assert_eq!(frame[..2], [0x00, 12], "SF_DL in the second byte");
    assert_eq!(frame[2..], payload[..]);
}

#[test]
fn the_single_frame_limit_follows_the_frame_length() {
    // A 12-byte FD frame holds 10 payload bytes in a single frame, 11 need a first frame.
    let frame = first_frame(IsoTpAddressingMode::Normal, 12, &[0xAA; 10]);
    assert_eq!(frame[..2], [0x00, 10]);
    let frame = first_frame(IsoTpAddressingMode::Normal, 12, &[0xAA; 11]);
    assert_eq!(frame[0] >> 4, 0x1, "first frame");
    assert_eq!(frame.len(), 12);
}

#[test]
fn the_reassembler_reads_the_escape_form() {
    let payload: Vec<u8> = (1..=12).collect();
    let frame = first_frame(IsoTpAddressingMode::Normal, 64, &payload);
    let mut r = Reassembler::<64>::new(ReassemblerConfig::new(IsoTpAddressingMode::Normal));
    assert_eq!(r.feed(&frame), Ok(ReassembleResult::Complete { len: 12 }));
    assert_eq!(r.message(12), Some(&payload[..]));
}
