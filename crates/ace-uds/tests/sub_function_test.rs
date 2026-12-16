//! Services that carry a sub-function byte, and so a suppress bit, per ISO 14229-1.
//!
//! DynamicallyDefineDataIdentifier (0x2C) and AccessTimingParameter (0x83) carry a sub-function
//! byte; ReadDataByPeriodicIdentifier (0x2A) does not (its second byte is transmissionMode data).

use ace_proto::uds::UdsFrame;
use ace_uds::ext::UdsFrameExt;
use ace_uds::message::ServiceIdentifier;
use automotive_diag::uds::UdsCommand;

#[test]
fn sub_function_services_follow_iso_14229_1() {
    // DynamicallyDefineDataIdentifier and AccessTimingParameter carry a sub-function.
    for cmd in [
        UdsCommand::DynamicallyDefineDataIdentifier,
        UdsCommand::AccessTimingParameter,
    ] {
        assert!(ServiceIdentifier::UdsServiceRequest(cmd).has_sub_function());
        assert!(ServiceIdentifier::UdsServiceResponse(cmd).has_sub_function());
    }
    // ReadDataByPeriodicIdentifier's second byte is transmissionMode data, not a sub-function.
    let periodic = UdsCommand::ReadDataByPeriodicIdentifier;
    assert!(!ServiceIdentifier::UdsServiceRequest(periodic).has_sub_function());
    assert!(!ServiceIdentifier::UdsServiceResponse(periodic).has_sub_function());
}

#[test]
fn suppress_bit_of_ddid_requests_is_read() {
    // 0x2A's second byte is transmissionMode data: no suppress bit.
    let periodic = UdsFrame::from_slice(&[0x2A, 0x81, 0x90]);
    assert!(!periodic.is_suppressed());
    assert_eq!(periodic.sub_function_value(), None);

    let ddid = UdsFrame::from_slice(&[0x2C, 0x81, 0xF3, 0x00]);
    assert!(ddid.is_suppressed());
    assert_eq!(ddid.sub_function_value(), Some(0x01));
}

#[test]
fn a_sub_function_service_with_no_sub_function_byte_is_invalid() {
    // 0x2A has no sub-function byte, so a bare SID is long enough.
    assert!(UdsFrame::from_slice(&[0x2A]).validate().is_ok());
    assert!(UdsFrame::from_slice(&[0x2C]).validate().is_err());
}
