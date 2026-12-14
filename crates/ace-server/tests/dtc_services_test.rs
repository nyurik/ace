//! DTC services: ClearDiagnosticInformation (0x14), ReadDTCInformation (0x19) and
//! ControlDTCSetting (0x85).
//!
//! The server owns the protocol: lengths, reserved sub-functions, the suppress bit and the
//! on/off state of DTC setting. The handler owns the data. These tests check both halves, and
//! that a service nobody configured is still refused.

use std::cell::RefCell;
use std::rc::Rc;

use ace_core::Vec;
use ace_core::clock::{Duration, Instant};
use ace_core::io::{InboundFrame, NodeAddress};
use ace_server::BuiltinNrc;
use ace_server::config::{ServerConfig, ServiceConfig, SessionConfig};
use ace_server::handler::ServerHandler;
use ace_server::security_provider::{SecurityError, SecurityProvider};
use ace_server::server::UdsServer;

// region: Fixture

const MAX_FRAME: usize = 32;
const MAX_OUTBOX: usize = 4;

const PHYSICAL: u16 = 0x1000;
const FUNCTIONAL: u16 = 0x7DF;
const TESTER: u32 = 0x0E80;

/// The one DTC this fake ECU stores: number 0x123456, status 0x2F.
const STORED_DTC: [u8; 3] = [0x12, 0x34, 0x56];
const STORED_STATUS: u8 = 0x2F;

/// What the handler was last asked, shared so a test can read it after the server owns the handler.
#[derive(Default)]
struct Observed {
    /// What the last accepted clear request carried.
    last_clear: Option<([u8; 3], Option<u8>)>,
    /// What the last ControlDTCSetting call carried.
    last_setting: Option<(u8, Vec<u8, 8>)>,
}

type Seen = Rc<RefCell<Observed>>;

#[derive(Default)]
struct Handler {
    dtc_stored: bool,
    /// When set, ControlDTCSetting is refused with conditionsNotCorrect.
    refuse_dtc_setting: bool,
    /// When set, ControlDTCSetting is accepted and answered with response-pending (0x78).
    defer_dtc_setting: bool,
    seen: Seen,
}

impl ServerHandler for Handler {
    type Error = BuiltinNrc;

    fn read_did(&self, _did: u16, _buf: &mut [u8]) -> Result<usize, Self::Error> {
        Err(BuiltinNrc::RequestOutOfRange)
    }

    fn write_did(&mut self, _did: u16, _data: &[u8]) -> Result<(), Self::Error> {
        Err(BuiltinNrc::RequestOutOfRange)
    }

    fn ecu_reset(&mut self, _reset_type: u8) -> Result<(), Self::Error> {
        Ok(())
    }

    fn clear_dtc(
        &mut self,
        group_of_dtc: [u8; 3],
        memory_selection: Option<u8>,
    ) -> Result<(), Self::Error> {
        // Supports "all" and the group the stored DTC sits in. Anything else is out of range.
        if group_of_dtc != [0xFF, 0xFF, 0xFF] && group_of_dtc != STORED_DTC {
            return Err(BuiltinNrc::RequestOutOfRange);
        }
        self.dtc_stored = false;
        self.seen.borrow_mut().last_clear = Some((group_of_dtc, memory_selection));
        Ok(())
    }

    fn read_dtc_information(
        &mut self,
        sub_function: u8,
        parameters: &[u8],
        buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        match sub_function {
            // reportNumberOfDTCByStatusMask: availability mask, format, count (2 bytes).
            0x01 => {
                let matches = self.dtc_stored && parameters[0] & STORED_STATUS != 0;
                buf[..4].copy_from_slice(&[0xFF, 0x01, 0x00, u8::from(matches)]);
                Ok(4)
            }
            // reportDTCByStatusMask: availability mask, then one 4 byte record per match.
            0x02 => {
                buf[0] = 0xFF;
                if self.dtc_stored && parameters[0] & STORED_STATUS != 0 {
                    buf[1..4].copy_from_slice(&STORED_DTC);
                    buf[4] = STORED_STATUS;
                    Ok(5)
                } else {
                    Ok(1)
                }
            }
            _ => Err(BuiltinNrc::SubFunctionNotSupported),
        }
    }

    fn control_dtc_setting(
        &mut self,
        setting_type: u8,
        option_record: &[u8],
    ) -> Result<(), Self::Error> {
        if self.refuse_dtc_setting {
            return Err(BuiltinNrc::ConditionsNotCorrect);
        }
        if self.defer_dtc_setting {
            return Err(BuiltinNrc::ResponsePending);
        }
        let mut record = Vec::new();
        record.extend_from_slice(option_record).expect("fits");
        self.seen.borrow_mut().last_setting = Some((setting_type, record));
        Ok(())
    }
}

struct Provider;

impl SecurityProvider for Provider {
    fn generate_seed(&mut self, _level: u8, _buf: &mut [u8]) -> Result<usize, SecurityError> {
        Err(SecurityError::InvalidKey)
    }

    fn validate_key(&self, _level: u8, _seed: &[u8], _key: &[u8]) -> Result<(), SecurityError> {
        Err(SecurityError::InvalidKey)
    }
}

type TestServer = UdsServer<
    MAX_FRAME,
    MAX_OUTBOX,
    3,
    8,
    2,
    2,
    5_000,
    50,
    2_000,
    10_000,
    3,
    4,
    2,
    Handler,
    Provider,
>;

/// Default and extended sessions. Every DTC service is allowed in both.
fn server_with(handler: Handler) -> TestServer {
    let both: &[u8] = &[0x01, 0x03];
    let config = ServerConfig::new(PHYSICAL, FUNCTIONAL)
        .with_session(SessionConfig::default_session())
        .with_session(SessionConfig::extended_session())
        .with_service(ServiceConfig::new(0x10, both))
        .with_service(ServiceConfig::new(0x11, both))
        .with_service(ServiceConfig::new(0x14, both))
        .with_service(ServiceConfig::new(0x19, both))
        .with_service(ServiceConfig::new(0x85, both));

    UdsServer::new(config, handler, Provider, NodeAddress(u32::from(PHYSICAL)))
}

fn server() -> TestServer {
    server_seen().0
}

/// A server holding one stored DTC, and a handle on what its handler is asked.
fn server_seen() -> (TestServer, Seen) {
    let seen = Seen::default();
    let s = server_with(Handler {
        dtc_stored: true,
        seen: Rc::clone(&seen),
        ..Handler::default()
    });
    (s, seen)
}

/// Sends `request` to `dst` and returns the single response, if any.
fn exchange_to(s: &mut TestServer, dst: u16, request: &[u8]) -> Option<Vec<u8, MAX_FRAME>> {
    let frame = InboundFrame::new(NodeAddress(TESTER), NodeAddress(u32::from(dst)), request);
    s.handle(&frame, Instant::ZERO).expect("handled");

    let mut sent: Vec<(NodeAddress, Vec<u8, MAX_FRAME>), MAX_OUTBOX> = Vec::new();
    s.drain_outbox(&mut sent).expect("outbox fits");
    assert!(sent.len() <= 1, "at most one response per request");
    sent.into_iter().next().map(|(_, bytes)| bytes)
}

fn exchange(s: &mut TestServer, request: &[u8]) -> Option<Vec<u8, MAX_FRAME>> {
    exchange_to(s, PHYSICAL, request)
}

fn expect_nrc(response: Option<Vec<u8, MAX_FRAME>>, sid: u8, nrc: u8) {
    let r = response.expect("a negative response");
    assert_eq!(r.as_slice(), &[0x7F, sid, nrc]);
}

// endregion: Fixture

// region: 0x14 ClearDiagnosticInformation

#[test]
fn clear_all_dtcs_answers_positively_and_reaches_the_handler() {
    let (mut s, seen) = server_seen();

    let r = exchange(&mut s, &[0x14, 0xFF, 0xFF, 0xFF]).expect("response");

    assert_eq!(r.as_slice(), &[0x54], "0x14 + 0x40, no data");
    assert_eq!(seen.borrow().last_clear, Some(([0xFF, 0xFF, 0xFF], None)));
}

#[test]
fn clear_passes_the_optional_memory_selection() {
    let (mut s, seen) = server_seen();

    let r = exchange(&mut s, &[0x14, 0x12, 0x34, 0x56, 0x02]).expect("response");

    assert_eq!(r.as_slice(), &[0x54]);
    assert_eq!(seen.borrow().last_clear, Some((STORED_DTC, Some(0x02))));
}

#[test]
fn clear_with_the_wrong_length_is_refused_with_0x13() {
    for request in [
        &[0x14][..],
        &[0x14, 0xFF][..],
        &[0x14, 0xFF, 0xFF][..],
        &[0x14, 0xFF, 0xFF, 0xFF, 0x01, 0x02][..],
    ] {
        let (mut s, seen) = server_seen();
        expect_nrc(exchange(&mut s, request), 0x14, 0x13);
        assert!(
            seen.borrow().last_clear.is_none(),
            "the handler is not called on a malformed request"
        );
    }
}

#[test]
fn clear_of_a_group_the_ecu_does_not_support_is_out_of_range() {
    let mut s = server();

    expect_nrc(exchange(&mut s, &[0x14, 0x00, 0x00, 0x01]), 0x14, 0x31);
}

// endregion: 0x14 ClearDiagnosticInformation

// region: 0x19 ReadDTCInformation

#[test]
fn report_number_of_dtc_by_status_mask_echoes_the_sub_function() {
    let mut s = server();

    let r = exchange(&mut s, &[0x19, 0x01, 0xFF]).expect("response");

    assert_eq!(r.as_slice(), &[0x59, 0x01, 0xFF, 0x01, 0x00, 0x01]);
}

#[test]
fn report_dtc_by_status_mask_returns_the_stored_record() {
    let mut s = server();

    let r = exchange(&mut s, &[0x19, 0x02, 0x08]).expect("response");

    assert_eq!(
        r.as_slice(),
        &[0x59, 0x02, 0xFF, 0x12, 0x34, 0x56, STORED_STATUS],
        "sub-function, availability mask, then DTC and status"
    );
}

#[test]
fn a_report_with_no_matching_dtc_is_still_a_positive_response() {
    let mut s = server_with(Handler::default());

    let r = exchange(&mut s, &[0x19, 0x02, 0xFF]).expect("response");

    assert_eq!(r.as_slice(), &[0x59, 0x02, 0xFF]);
}

#[test]
fn a_clear_empties_what_a_later_report_returns() {
    let mut s = server();
    exchange(&mut s, &[0x14, 0xFF, 0xFF, 0xFF]).expect("cleared");

    let r = exchange(&mut s, &[0x19, 0x02, 0xFF]).expect("response");

    assert_eq!(r.as_slice(), &[0x59, 0x02, 0xFF]);
}

#[test]
fn a_reserved_report_type_is_refused_with_0x12_before_the_handler_is_asked() {
    // 0x00 and 0x1B..=0x41 are reserved by ISO 14229-1.
    for sub in [0x00u8, 0x1B, 0x41, 0x7F] {
        let mut s = server();
        expect_nrc(exchange(&mut s, &[0x19, sub]), 0x19, 0x12);
    }
}

#[test]
fn a_report_with_the_wrong_length_is_refused_with_0x13() {
    for request in [
        &[0x19][..],
        &[0x19, 0x01][..],             // missing the status mask
        &[0x19, 0x01, 0xFF, 0x00][..], // one byte too many
        &[0x19, 0x03, 0x00][..],       // snapshot identification takes no parameters
    ] {
        let mut s = server();
        expect_nrc(exchange(&mut s, request), 0x19, 0x13);
    }
}

#[test]
fn a_report_type_the_handler_lacks_is_refused_by_the_handler() {
    let mut s = server();

    // 0x0A reportSupportedDTC is valid and well formed, so the handler decides.
    expect_nrc(exchange(&mut s, &[0x19, 0x0A]), 0x19, 0x12);
}

#[test]
fn suppress_positive_response_silences_a_good_report() {
    let mut s = server();

    let r = exchange(&mut s, &[0x19, 0x81, 0xFF]);

    assert!(
        r.is_none(),
        "bit 7 of the sub-function suppresses the answer"
    );
}

#[test]
fn suppress_does_not_hide_a_negative_response_to_a_physical_request() {
    let mut s = server();

    // 0x81 is sub-function 0x01 with the suppress bit, and it is too short.
    expect_nrc(exchange(&mut s, &[0x19, 0x81]), 0x19, 0x13);
}

// endregion: 0x19 ReadDTCInformation

// region: 0x85 ControlDTCSetting

#[test]
fn dtc_setting_is_on_at_power_up() {
    assert!(server().dtc_setting_enabled());
}

#[test]
fn turning_dtc_setting_off_and_on_is_tracked_and_echoed() {
    let mut s = server();

    let off = exchange(&mut s, &[0x85, 0x02]).expect("response");
    assert_eq!(off.as_slice(), &[0xC5, 0x02]);
    assert!(!s.dtc_setting_enabled());

    let on = exchange(&mut s, &[0x85, 0x01]).expect("response");
    assert_eq!(on.as_slice(), &[0xC5, 0x01]);
    assert!(s.dtc_setting_enabled());
}

#[test]
fn the_option_record_reaches_the_handler() {
    let (mut s, seen) = server_seen();

    exchange(&mut s, &[0x85, 0x02, 0xAA, 0xBB]).expect("response");

    let (setting, record) = seen.borrow().last_setting.clone().expect("handler called");
    assert_eq!(setting, 0x02);
    assert_eq!(record.as_slice(), &[0xAA, 0xBB]);
}

#[test]
fn a_refused_change_leaves_the_setting_as_it_was() {
    let mut s = server_with(Handler {
        refuse_dtc_setting: true,
        ..Handler::default()
    });

    expect_nrc(exchange(&mut s, &[0x85, 0x02]), 0x85, 0x22);

    assert!(s.dtc_setting_enabled(), "off was refused, so it stays on");
}

#[test]
fn a_reserved_setting_type_is_refused_with_0x12() {
    for sub in [0x00u8, 0x03, 0x3F, 0x7F] {
        let mut s = server();
        expect_nrc(exchange(&mut s, &[0x85, sub]), 0x85, 0x12);
        assert!(s.dtc_setting_enabled());
    }
}

#[test]
fn a_manufacturer_specific_type_goes_to_the_handler_and_keeps_the_state() {
    let (mut s, seen) = server_seen();
    exchange(&mut s, &[0x85, 0x02]).expect("off");

    let r = exchange(&mut s, &[0x85, 0x40]).expect("response");

    assert_eq!(r.as_slice(), &[0xC5, 0x40]);
    assert_eq!(seen.borrow().last_setting.as_ref().map(|x| x.0), Some(0x40));
    assert!(!s.dtc_setting_enabled(), "0x40 is neither on nor off");
}

#[test]
fn a_request_with_no_setting_type_is_refused_with_0x13() {
    let mut s = server();

    expect_nrc(exchange(&mut s, &[0x85]), 0x85, 0x13);
}

#[test]
fn suppress_positive_response_still_changes_the_setting() {
    let mut s = server();

    let r = exchange(&mut s, &[0x85, 0x82]);

    assert!(r.is_none(), "answer suppressed");
    assert!(!s.dtc_setting_enabled(), "but 0x02 was applied");
}

#[test]
fn entering_the_default_session_switches_dtc_setting_back_on() {
    let mut s = server();
    exchange(&mut s, &[0x10, 0x03]).expect("extended session");
    exchange(&mut s, &[0x85, 0x02]).expect("off");
    assert!(!s.dtc_setting_enabled());

    exchange(&mut s, &[0x10, 0x01]).expect("default session");

    assert!(s.dtc_setting_enabled());
}

#[test]
fn an_s3_timeout_switches_dtc_setting_back_on() {
    let mut s = server();
    exchange(&mut s, &[0x10, 0x03]).expect("extended session");
    exchange(&mut s, &[0x85, 0x02]).expect("off");

    // The test fixture sends every frame at Instant::ZERO, so S3 (5 s) is exceeded here.
    s.tick(Instant::ZERO + Duration::from_millis(6_000))
        .expect("tick");

    assert_eq!(s.session_type(), 0x01, "back in the default session");
    assert!(s.dtc_setting_enabled());
}

#[test]
fn an_ecu_reset_switches_dtc_setting_back_on() {
    let mut s = server();
    exchange(&mut s, &[0x10, 0x03]).expect("extended session");
    exchange(&mut s, &[0x85, 0x02]).expect("off");
    assert!(!s.dtc_setting_enabled());

    exchange(&mut s, &[0x11, 0x01]).expect("reset answered");

    assert!(s.dtc_setting_enabled());
    assert_eq!(s.session_type(), 0x01);
}

// endregion: 0x85 ControlDTCSetting

// region: Not configured

#[test]
fn a_dtc_service_that_is_not_configured_is_not_supported() {
    let config = ServerConfig::new(PHYSICAL, FUNCTIONAL)
        .with_session(SessionConfig::default_session())
        .with_service(ServiceConfig::new(0x10, &[0x01]));
    let mut s: TestServer = UdsServer::new(
        config,
        Handler::default(),
        Provider,
        NodeAddress(u32::from(PHYSICAL)),
    );

    expect_nrc(exchange(&mut s, &[0x14, 0xFF, 0xFF, 0xFF]), 0x14, 0x11);
    expect_nrc(exchange(&mut s, &[0x19, 0x01, 0xFF]), 0x19, 0x11);
    expect_nrc(exchange(&mut s, &[0x85, 0x01]), 0x85, 0x11);
}

#[test]
fn the_default_handler_refuses_clear_and_report_but_accepts_dtc_setting() {
    struct Bare;
    impl ServerHandler for Bare {
        type Error = BuiltinNrc;
        fn read_did(&self, _: u16, _: &mut [u8]) -> Result<usize, Self::Error> {
            Err(BuiltinNrc::RequestOutOfRange)
        }
        fn write_did(&mut self, _: u16, _: &[u8]) -> Result<(), Self::Error> {
            Err(BuiltinNrc::RequestOutOfRange)
        }
        fn ecu_reset(&mut self, _: u8) -> Result<(), Self::Error> {
            Ok(())
        }
    }

    let both: &[u8] = &[0x01];
    let config = ServerConfig::new(PHYSICAL, FUNCTIONAL)
        .with_session(SessionConfig::default_session())
        .with_service(ServiceConfig::new(0x14, both))
        .with_service(ServiceConfig::new(0x19, both))
        .with_service(ServiceConfig::new(0x85, both));
    let mut s: UdsServer<
        MAX_FRAME,
        MAX_OUTBOX,
        3,
        8,
        2,
        2,
        5_000,
        50,
        2_000,
        10_000,
        3,
        4,
        2,
        Bare,
        Provider,
    > = UdsServer::new(config, Bare, Provider, NodeAddress(u32::from(PHYSICAL)));

    let mut send = |request: &[u8]| {
        let frame = InboundFrame::new(
            NodeAddress(TESTER),
            NodeAddress(u32::from(PHYSICAL)),
            request,
        );
        s.handle(&frame, Instant::ZERO).expect("handled");
        let mut sent: Vec<(NodeAddress, Vec<u8, MAX_FRAME>), MAX_OUTBOX> = Vec::new();
        s.drain_outbox(&mut sent).expect("outbox fits");
        sent.into_iter().next().map(|(_, b)| b).expect("response")
    };

    assert_eq!(
        send(&[0x14, 0xFF, 0xFF, 0xFF]).as_slice(),
        &[0x7F, 0x14, 0x11]
    );
    assert_eq!(send(&[0x19, 0x01, 0xFF]).as_slice(), &[0x7F, 0x19, 0x11]);
    assert_eq!(send(&[0x85, 0x02]).as_slice(), &[0xC5, 0x02]);
}

// endregion: Not configured

// region: Short frames

/// A one byte request to a service that has a sub-function used to come back to the caller as a
/// codec error, with nothing sent to the tester. It is a length error, NRC 0x13.
#[test]
fn a_one_byte_request_to_a_sub_function_service_is_answered_with_0x13() {
    let mut s = server();

    expect_nrc(exchange(&mut s, &[0x10]), 0x10, 0x13);
    expect_nrc(exchange(&mut s, &[0x19]), 0x19, 0x13);
    expect_nrc(exchange(&mut s, &[0x85]), 0x85, 0x13);
}

#[test]
fn a_one_byte_request_to_an_unconfigured_service_is_not_supported_before_it_is_too_short() {
    let mut s = server();

    // 0x27 has a sub-function and is not in this fixture's service table.
    expect_nrc(exchange(&mut s, &[0x27]), 0x27, 0x11);
}

// endregion: Short frames

// region: Functional addressing

#[test]
fn a_functional_clear_is_answered_like_a_physical_one() {
    let mut s = server();

    let r = exchange_to(&mut s, FUNCTIONAL, &[0x14, 0xFF, 0xFF, 0xFF]).expect("response");

    assert_eq!(r.as_slice(), &[0x54]);
}

#[test]
fn a_functional_out_of_range_clear_is_silent() {
    let mut s = server();

    // ROOR (0x31) is one of the five NRCs suppressed on a functional request.
    let r = exchange_to(&mut s, FUNCTIONAL, &[0x14, 0x00, 0x00, 0x01]);

    assert!(r.is_none());
}

// endregion: Functional addressing

// region: A deferred ControlDTCSetting changes the setting only when it succeeds

fn deferring_server() -> TestServer {
    server_with(Handler {
        defer_dtc_setting: true,
        ..Handler::default()
    })
}

fn drained(s: &mut TestServer) -> std::vec::Vec<u8> {
    let mut sent: Vec<(NodeAddress, Vec<u8, MAX_FRAME>), MAX_OUTBOX> = Vec::new();
    s.drain_outbox(&mut sent).expect("drained");
    sent.into_iter().next().expect("one frame").1.to_vec()
}

#[test]
fn a_deferred_setting_change_applies_when_it_completes() {
    let mut s = deferring_server();

    expect_nrc(exchange(&mut s, &[0x85, 0x02]), 0x85, 0x78);
    assert!(
        s.dtc_setting_enabled(),
        "nothing changes while it is pending"
    );

    s.complete_pending(&[0x02], Instant::ZERO)
        .expect("completed");
    assert_eq!(drained(&mut s), vec![0xC5, 0x02]);
    assert!(!s.dtc_setting_enabled(), "off once the request completes");
}

#[test]
fn a_deferred_setting_change_that_fails_changes_nothing() {
    let mut s = deferring_server();

    expect_nrc(exchange(&mut s, &[0x85, 0x02]), 0x85, 0x78);
    s.fail_pending(BuiltinNrc::ConditionsNotCorrect, Instant::ZERO)
        .expect("failure sent");
    assert_eq!(drained(&mut s), vec![0x7F, 0x85, 0x22]);
    assert!(s.dtc_setting_enabled(), "the failed request left it on");
}

// endregion: A deferred ControlDTCSetting changes the setting only when it succeeds
