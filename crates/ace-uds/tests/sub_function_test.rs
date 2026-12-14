//! Services that carry a sub-function byte, and so a suppress bit, per ISO 14229-1.
//!
//! ReadDataByPeriodicIdentifier (0x2A) and DynamicallyDefineDataIdentifier (0x2C) carry a
//! sub-function byte. Both must be listed in `has_sub_function`, or their suppress bit is ignored
//! and the length check that protects the sub-function byte is skipped.

use ace_proto::uds::UdsFrame;
use ace_uds::ext::UdsFrameExt;
use ace_uds::message::ServiceIdentifier;
use ace_uds::message::service::{UdsServiceRequest, UdsServiceResponse};

#[test]
fn periodic_and_ddid_services_carry_a_sub_function() {
    assert!(
        ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::ReadDataByPeriodicIdentifier)
            .has_sub_function(),
        "0x2A must list its sub-function"
    );
    assert!(
        ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::DynamicallyDefineDataIdentifier)
            .has_sub_function(),
        "0x2C must list its sub-function"
    );

    assert!(
        ServiceIdentifier::UdsServiceResponse(UdsServiceResponse::ReadDataByPeriodicIdentifier)
            .has_sub_function()
    );
    assert!(
        ServiceIdentifier::UdsServiceResponse(UdsServiceResponse::DynamicallyDefineDataIdentifier)
            .has_sub_function()
    );
}

#[test]
fn suppress_bit_of_periodic_and_ddid_requests_is_read() {
    let periodic = UdsFrame::from_slice(&[0x2A, 0x81, 0x90]);
    assert!(periodic.is_suppressed());
    assert_eq!(periodic.sub_function_value(), Some(0x01));

    let ddid = UdsFrame::from_slice(&[0x2C, 0x81, 0xF3, 0x00]);
    assert!(ddid.is_suppressed());
    assert_eq!(ddid.sub_function_value(), Some(0x01));
}

#[test]
fn a_sub_function_service_with_no_sub_function_byte_is_invalid() {
    assert!(UdsFrame::from_slice(&[0x2A]).validate().is_err());
    assert!(UdsFrame::from_slice(&[0x2C]).validate().is_err());
}
