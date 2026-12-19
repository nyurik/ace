//! DoIP framing and the `DoipMessage` decoder: negative-path tests.

use ace_core::FrameRead;
use ace_doip::automotive_diag::doip::ProtocolVersion;
use ace_doip::codec::{DecodeOutcome, FrameLimits, decode_frame};
use ace_doip::error::{DoipError, DoipValidationError};
use ace_doip::ext::DoipFrameExt;
use ace_doip::message::DoipMessage;
use ace_proto::DoipFrame;

/// Alive check request: version 0x02, inverse 0xFD, payload type 0x0007, no payload.
const ALIVE_CHECK_REQUEST: [u8; 8] = [0x02, 0xFD, 0x00, 0x07, 0, 0, 0, 0];

const LIMITS: FrameLimits = FrameLimits {
    max_payload_bytes: 64,
};

#[test]
fn decode_frame_wants_a_full_header_first() {
    assert!(matches!(
        decode_frame(&ALIVE_CHECK_REQUEST[..7], &LIMITS),
        DecodeOutcome::NeedMoreForHeader
    ));
}

#[test]
fn decode_frame_refuses_a_payload_over_the_limit_before_reading_it() {
    // The header declares 100 payload bytes against a limit of 64. Only the header is here.
    let header = [0x02, 0xFD, 0x80, 0x01, 0, 0, 0, 100];

    assert!(matches!(
        decode_frame(&header, &LIMITS),
        DecodeOutcome::Invalid(DoipValidationError::FrameTooLarge {
            actual: 100,
            limit: 64
        })
    ));
}

#[test]
fn decode_frame_waits_for_the_rest_of_the_payload() {
    // The header declares 4 payload bytes and 2 have arrived.
    let partial = [0x02, 0xFD, 0x80, 0x01, 0, 0, 0, 4, 0x0E, 0x80];

    assert!(matches!(
        decode_frame(&partial, &LIMITS),
        DecodeOutcome::NeedMorePayload { remaining: 2 }
    ));
}

#[test]
fn decode_frame_takes_one_frame_and_leaves_the_next_byte() {
    let mut buf = ALIVE_CHECK_REQUEST.to_vec();
    buf.push(0xFF);

    assert!(matches!(
        decode_frame(&buf, &LIMITS),
        DecodeOutcome::Frame { frame_len: 8 }
    ));
}

#[test]
fn bad_inverse_version_is_rejected_by_both_decoders() {
    let bad = [0x02, 0x00, 0x00, 0x07, 0, 0, 0, 0];

    assert_eq!(
        DoipFrame::from_slice(&bad).validate_header(),
        Err(DoipValidationError::InvalidInverseProtocolVersion {
            version: ProtocolVersion::V2012.into(),
            inverse: 0x00,
        })
    );

    let mut cursor: &[u8] = &bad;
    assert!(matches!(
        DoipMessage::decode(&mut cursor),
        Err(DoipError::Validation(
            DoipValidationError::InvalidInverseProtocolVersion { inverse: 0x00, .. }
        ))
    ));
}

#[test]
fn well_formed_frame_is_accepted_by_both_decoders() {
    assert_eq!(
        DoipFrame::from_slice(&ALIVE_CHECK_REQUEST).validate_header(),
        Ok(())
    );

    let mut cursor: &[u8] = &ALIVE_CHECK_REQUEST;
    assert!(DoipMessage::decode(&mut cursor).is_ok());
}
