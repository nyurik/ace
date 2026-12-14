//! Negative-path tests for the CAN frame and ISO-TP reassembler.

use ace_can::isotp::address::IsoTpAddressingMode;
use ace_can::isotp::reassembler::{ReassembleResult, Reassembler, ReassemblerConfig};
use ace_can::{CanError, CanFrameExt, IsoTpError};
use ace_proto::can::frame::classic::CanFrame;
use proptest::prelude::*;

fn reassembler<const N: usize>() -> Reassembler<N> {
    Reassembler::new(ReassemblerConfig::new(IsoTpAddressingMode::Normal))
}

#[test]
fn short_single_frame_is_rejected_instead_of_returning_old_bytes() {
    let mut r: Reassembler<32> = reassembler();
    assert_eq!(
        r.feed(&[0x05, 1, 2, 3, 4, 5]),
        Ok(ReassembleResult::Complete { len: 5 })
    );

    // The PCI says 5 bytes, but this frame carries 2.
    assert_eq!(
        r.feed(&[0x05, 9, 9]),
        Err(IsoTpError::FrameTooShort { actual: 2 })
    );
}

#[test]
fn duplicate_consecutive_frame_is_a_sequence_error_and_ends_the_session() {
    let mut r: Reassembler<32> = reassembler();

    // First frame declares 20 bytes and carries 6.
    assert!(matches!(
        r.feed(&[0x10, 0x14, 1, 2, 3, 4, 5, 6]),
        Ok(ReassembleResult::FlowControl { .. })
    ));
    assert_eq!(
        r.feed(&[0x21, 7, 8, 9, 10, 11, 12, 13]),
        Ok(ReassembleResult::InProgress)
    );

    // Sequence 1 again, where 2 is expected.
    assert_eq!(
        r.feed(&[0x21, 7, 8, 9, 10, 11, 12, 13]),
        Err(IsoTpError::SequenceError {
            expected: 2,
            actual: 1
        })
    );

    // The session is gone, so the next consecutive frame has nothing to join.
    assert_eq!(
        r.feed(&[0x22, 14, 15, 16, 17, 18, 19, 20]),
        Err(IsoTpError::UnexpectedConsecutiveFrame)
    );
}

#[test]
fn classic_dlc_above_8_is_rejected() {
    // Standard ID 0x123, DLC 9.
    let raw = [0x00, 0x00, 0x01, 0x23, 9, 0, 0, 0, 0, 0, 0, 0];
    let frame = CanFrame::from_slice(&raw);

    assert_eq!(frame.validate(), Err(CanError::InvalidDlc(9)));
}

#[test]
fn classic_frame_shorter_than_its_dlc_is_rejected() {
    // DLC 8 declares 8 data bytes, but only 3 follow the header.
    let raw = [0x00, 0x00, 0x01, 0x23, 8, 1, 2, 3];
    let frame = CanFrame::from_slice(&raw);

    assert_eq!(
        frame.validate(),
        Err(CanError::BufferTooShort {
            expected: 13,
            actual: 8
        })
    );
}

proptest! {
    /// Arbitrary frames never panic the reassembler. A completed message is
    /// exactly as long as the reassembler reports.
    #[test]
    fn prop_reassembler_rejects_garbage_without_panicking(
        frames in proptest::collection::vec(proptest::collection::vec(any::<u8>(), 0..=8), 0..=32),
    ) {
        let mut r: Reassembler<64> = reassembler();
        for frame in &frames {
            if let Ok(ReassembleResult::Complete { len }) = r.feed(frame) {
                prop_assert!(len <= 64);
                prop_assert_eq!(r.message(len).map(<[u8]>::len), Some(len));
            }
        }
    }
}

#[test]
fn a_first_frame_larger_than_the_buffer_gets_an_overflow_flow_control() {
    let mut r: Reassembler<32> = reassembler();

    // First frame declares 100 bytes, which does not fit the 32-byte buffer.
    assert_eq!(
        r.feed(&[0x10, 0x64, 1, 2, 3, 4, 5, 6]),
        Ok(ReassembleResult::FlowControl {
            frame: [0x32, 0x00, 0x00],
            len: 3
        })
    );

    // No session was opened.
    assert_eq!(
        r.feed(&[0x21, 7, 8, 9, 10, 11, 12, 13]),
        Err(IsoTpError::UnexpectedConsecutiveFrame)
    );
}

#[test]
fn an_overflowing_first_frame_drops_the_session_in_progress() {
    let mut r: Reassembler<32> = reassembler();
    assert!(matches!(
        r.feed(&[0x10, 0x14, 1, 2, 3, 4, 5, 6]),
        Ok(ReassembleResult::FlowControl { .. })
    ));

    assert!(matches!(
        r.feed(&[0x10, 0x64, 1, 2, 3, 4, 5, 6]),
        Ok(ReassembleResult::FlowControl {
            frame: [0x32, 0, 0],
            ..
        })
    ));
    assert_eq!(
        r.feed(&[0x21, 7, 8, 9, 10, 11, 12, 13]),
        Err(IsoTpError::UnexpectedConsecutiveFrame)
    );
}

#[test]
fn a_first_frame_whose_length_fits_a_single_frame_is_rejected() {
    let mut r: Reassembler<32> = reassembler();

    // 7 bytes fit a classic single frame (one PCI byte), so a first frame must not announce them.
    assert_eq!(
        r.feed(&[0x10, 0x07, 1, 2, 3, 4, 5, 6]),
        Err(IsoTpError::InvalidLength)
    );
    // 8 bytes do not fit, so this is a valid first frame.
    assert!(matches!(
        r.feed(&[0x10, 0x08, 1, 2, 3, 4, 5, 6]),
        Ok(ReassembleResult::FlowControl {
            frame: [0x30, ..],
            ..
        })
    ));
}
