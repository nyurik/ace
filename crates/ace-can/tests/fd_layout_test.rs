//! CAN FD byte layout: [0..4] ID word, [4] flags, [5] DLC, [6..] data.
//!
//! The FD accessors once read the DLC from byte 4, the flags byte, so a frame with
//! flags set and any DLC failed validation with `InvalidFlags`. These tests write
//! and read back every DLC.

use ace_can::constants::{BRS_FLAG, CAN_FD_MAX_DLC, EDL_FLAG};
use ace_can::{CanFdFrameExt, CanFdFrameMutExt, dlc_to_len};
use ace_proto::can::frame::fd::CanFdFrameMut;

#[test]
fn fd_frame_round_trips_every_dlc() {
    for dlc in 0..=CAN_FD_MAX_DLC {
        let data: Vec<u8> = (0..dlc_to_len(dlc)).map(|i| i as u8 ^ 0x5A).collect();
        let mut buf = [0u8; 80];
        let mut frame = CanFdFrameMut::from_slice(&mut buf);

        frame.set_id_word(0x123).expect("id word fits");
        frame.set_flags(true, true, false).expect("EDL set");
        frame.write_data(&data).expect("data fits");

        assert_eq!(frame.dlc(), Some(dlc), "DLC {dlc}");
        assert_eq!(
            frame.flags_byte(),
            Some(EDL_FLAG | BRS_FLAG),
            "flags kept, DLC {dlc}"
        );
        assert_eq!(frame.data_bytes(), Some(data.as_slice()), "data, DLC {dlc}");
        assert!(frame.validate().is_ok(), "DLC {dlc} must validate");
    }
}

#[test]
fn set_dlc_leaves_flags_byte_alone() {
    let mut buf = [0u8; 16];
    let mut frame = CanFdFrameMut::from_slice(&mut buf);

    frame.set_flags(true, false, false).expect("EDL set");
    frame.set_dlc(8).expect("DLC 8 is valid");

    assert_eq!(frame.flags_byte(), Some(EDL_FLAG));
    assert_eq!(frame.dlc(), Some(8));
}

#[test]
fn fd_dlc_above_15_is_rejected() {
    // ID word, EDL flags, then DLC 16, which CAN FD does not define.
    let mut raw = [0x00, 0x00, 0x01, 0x23, EDL_FLAG, 16, 0, 0, 0, 0];
    let frame = CanFdFrameMut::from_slice(&mut raw);

    assert!(frame.validate().is_err());
}
