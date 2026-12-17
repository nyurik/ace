//! Opt-in classic CAN length rules on the receiver (`Reassembler::with_strict_classic_dlc`).

use ace_can::IsoTpError;
use ace_can::isotp::address::IsoTpAddressingMode;
use ace_can::isotp::reassembler::{ReassembleResult, Reassembler, ReassemblerConfig};
use ace_core::clock::{Duration, Instant};

fn reassembler(mode: IsoTpAddressingMode, strict: bool) -> Reassembler<64> {
    Reassembler::new(ReassemblerConfig::new(mode)).with_strict_classic_dlc(strict)
}

fn strict() -> Reassembler<64> {
    reassembler(IsoTpAddressingMode::Normal, true)
}

#[test]
fn valid_classic_frames_pass() {
    let mut r = strict();
    assert_eq!(
        r.feed(&[0x07, 1, 2, 3, 4, 5, 6, 7]),
        Ok(ReassembleResult::Complete { len: 7 })
    );
    // A single frame shorter than 8 bytes (no padding) is fine.
    assert_eq!(
        r.feed(&[0x02, 0x3E, 0x00]),
        Ok(ReassembleResult::Complete { len: 2 })
    );
    // The smallest first frame: FF_DL 8.
    assert!(matches!(
        r.feed(&[0x10, 0x08, 1, 2, 3, 4, 5, 6]),
        Ok(ReassembleResult::FlowControl { .. })
    ));
    assert_eq!(
        r.feed(&[0x21, 7, 8]),
        Ok(ReassembleResult::Complete { len: 8 })
    );
}

#[test]
fn single_frame_lengths_outside_1_to_7_are_refused() {
    let mut r = strict();
    // SF_DL 0 is the CAN FD escape (length in the second byte).
    assert_eq!(
        r.feed(&[0x00, 0x03, 1, 2, 3]),
        Err(IsoTpError::InvalidLength)
    );
    assert_eq!(
        r.feed(&[0x08, 1, 2, 3, 4, 5, 6, 7]),
        Err(IsoTpError::InvalidLength)
    );
}

#[test]
fn first_frames_must_fill_the_frame_and_need_more_than_one_single_frame() {
    let mut r = strict();
    assert_eq!(
        r.feed(&[0x10, 0x14, 1, 2, 3, 4, 5]),
        Err(IsoTpError::InvalidLength),
        "a first frame shorter than 8 bytes"
    );
    assert_eq!(
        r.feed(&[0x10, 0x07, 1, 2, 3, 4, 5, 6]),
        Err(IsoTpError::InvalidLength),
        "FF_DL 7 fits a single frame"
    );
    assert_eq!(
        r.feed(&[0x10, 0x00, 0x00, 0x00, 0x00, 0x14, 1, 2]),
        Err(IsoTpError::InvalidLength),
        "the CAN FD escape (FF_DL 0)"
    );
}

#[test]
fn frames_longer_than_a_classic_frame_are_refused() {
    let mut r = strict();
    let mut fd_first_frame = [0u8; 64];
    fd_first_frame[0] = 0x10;
    fd_first_frame[1] = 0x40;
    assert_eq!(r.feed(&fd_first_frame), Err(IsoTpError::InvalidLength));
}

#[test]
fn extended_addressing_leaves_one_byte_less() {
    // The caller strips the addressing byte, so a full frame has 7 PCI bytes.
    let mut r = reassembler(IsoTpAddressingMode::Extended, true);
    assert_eq!(
        r.feed(&[0x07, 1, 2, 3, 4, 5, 6]),
        Err(IsoTpError::InvalidLength),
        "SF_DL 7 does not fit beside an addressing byte"
    );
    assert_eq!(
        r.feed(&[0x06, 1, 2, 3, 4, 5, 6]),
        Ok(ReassembleResult::Complete { len: 6 })
    );
    assert_eq!(
        r.feed(&[0x10, 0x07, 1, 2, 3, 4, 5, 6]),
        Err(IsoTpError::InvalidLength),
        "8 PCI bytes are too many"
    );
    assert!(
        matches!(
            r.feed(&[0x10, 0x07, 1, 2, 3, 4, 5]),
            Ok(ReassembleResult::FlowControl { .. })
        ),
        "FF_DL 7 needs a first frame here"
    );
}

#[test]
fn a_refused_frame_leaves_the_reception_in_progress() {
    let mut r = strict();
    assert!(matches!(
        r.feed(&[0x10, 0x0A, 1, 2, 3, 4, 5, 6]),
        Ok(ReassembleResult::FlowControl { .. })
    ));
    assert_eq!(r.feed(&[0x00, 0x01, 0xFF]), Err(IsoTpError::InvalidLength));
    assert_eq!(
        r.feed(&[0x21, 7, 8, 9, 10]),
        Ok(ReassembleResult::Complete { len: 10 })
    );
    assert_eq!(r.message(10), Some(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10][..]));
}

#[test]
fn a_refused_frame_does_not_restart_n_cr() {
    let at = |ms| Instant::ZERO + Duration::from_millis(ms);
    let config = ReassemblerConfig {
        n_cr: Duration::from_millis(100),
        ..ReassemblerConfig::new(IsoTpAddressingMode::Normal)
    };
    let mut r = Reassembler::<64>::new(config).with_strict_classic_dlc(true);
    assert!(matches!(
        r.feed_at(&[0x10, 0x0A, 1, 2, 3, 4, 5, 6], at(0)),
        Ok(ReassembleResult::FlowControl { .. })
    ));
    assert_eq!(
        r.feed_at(&[0x00, 0x01, 0xFF], at(90)),
        Err(IsoTpError::InvalidLength)
    );
    assert_eq!(r.poll_timeout(at(100)), Err(IsoTpError::TimeoutNCr));
}

#[test]
fn off_by_default() {
    let mut r = Reassembler::<64>::new(ReassemblerConfig::new(IsoTpAddressingMode::Normal));
    assert_eq!(
        r.feed(&[0x00, 0x03, 1, 2, 3]),
        Ok(ReassembleResult::Complete { len: 3 }),
        "the CAN FD single frame is accepted as before"
    );
    let mut r = reassembler(IsoTpAddressingMode::Normal, false);
    assert!(matches!(
        r.feed(&[0x10, 0x14, 1, 2, 3, 4, 5]),
        Ok(ReassembleResult::FlowControl { .. })
    ));
}
