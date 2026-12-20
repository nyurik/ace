//! `0x78` requestCorrectlyReceivedResponsePending.
//!
//! Until now this NRC was declared, implemented for `BuiltinNrc`, and never once emitted: the
//! server advertised a response-pending timeout (P2*) in its DiagnosticSessionControl response
//! and then had no pending state, no deadline, and no way for a handler to say "accepted, not
//! finished". The client already handled receiving it.
//!
//! The governing clause, from ISO 14229-1:2026:
//!
//! > When this NRC is used, the server shall always send a final response independent of the
//! > suppressPosRspMsgIndicationBit value or the suppress requirement for responses with NRCs
//! > SNS, SFNS, SNSIAS, SFNSIAS, and ROOR on functionally addressed requests.
//!
//! That makes `0x78` an override of both suppression rules, and makes the obligation *state*
//! rather than a property of any frame - which is why a stateless predicate could not express
//! it and why the tests below check what happens after the request is gone.

use ace_core::Vec;
use ace_core::clock::{Duration, Instant};
use ace_core::io::{InboundFrame, NodeAddress};
use ace_server::BuiltinNrc;
use ace_server::config::{
    DidConfig, SecurityLevelConfig, ServerConfig, ServiceConfig, SessionConfig,
};
use ace_server::handler::ServerHandler;
use ace_server::security_provider::{SecurityError, SecurityProvider};
use ace_server::server::{ServerError, UdsServer};

// region: Fixture

const MAX_FRAME: usize = 32;
const MAX_OUTBOX: usize = 4;

const PHYSICAL: u16 = 0x1000;
const FUNCTIONAL: u16 = 0x7DF;
const TESTER: u32 = 0x0E80;

/// Response-pending timeout (P2*) for the default session, in milliseconds.
const PENDING_TIMEOUT_MS: u64 = 2_000;

/// Reports work as still in progress until told otherwise.
struct Handler {
    still_working: bool,
}

impl ServerHandler for Handler {
    type Error = BuiltinNrc;

    fn read_did(&self, _did: u16, buf: &mut [u8]) -> Result<usize, Self::Error> {
        if self.still_working {
            return Err(BuiltinNrc::ResponsePending);
        }

        if buf.len() < 2 {
            return Err(BuiltinNrc::ResponseTooLong);
        }

        buf[0] = 0xAA;
        buf[1] = 0xBB;
        Ok(2)
    }

    fn write_did(&mut self, _did: u16, _data: &[u8]) -> Result<(), Self::Error> {
        Err(BuiltinNrc::RequestOutOfRange)
    }

    fn ecu_reset(&mut self, _reset_type: u8) -> Result<(), Self::Error> {
        Err(BuiltinNrc::ServiceNotSupported)
    }
}

struct Provider;

impl SecurityProvider for Provider {
    fn generate_seed(&mut self, _level: u8, buf: &mut [u8]) -> Result<usize, SecurityError> {
        if buf.is_empty() {
            return Err(SecurityError::InvalidKey);
        }
        buf[0] = 0xAA;
        Ok(1)
    }

    fn validate_key(&self, _level: u8, _seed: &[u8], _key: &[u8]) -> Result<(), SecurityError> {
        Err(SecurityError::InvalidKey)
    }
}

type TestServer = UdsServer<
    MAX_FRAME,
    MAX_OUTBOX,
    2,
    4,
    2,
    4,
    5_000,
    50,
    PENDING_TIMEOUT_MS,
    10_000,
    3,
    4,
    2,
    Handler,
    Provider,
>;

fn server() -> TestServer {
    server_with_pending_timeout(PENDING_TIMEOUT_MS)
}

fn server_with_pending_timeout(timeout_ms: u64) -> TestServer {
    // No builder for the response-pending timeout - the field is public and the default
    // sessions all use 5 s.
    let mut default_session = SessionConfig::default_session();
    default_session.response_pending_timeout = Duration::from_millis(timeout_ms);

    let config = ServerConfig::new(PHYSICAL, FUNCTIONAL)
        .with_session(default_session)
        .with_service(ServiceConfig::new(0x22, &[0x01]))
        .with_did(DidConfig::read_only(0xF190, &[0x01]))
        .with_security_level(SecurityLevelConfig {
            level: 0x01,
            max_attempts: 3,
            lockout_duration: Duration::from_millis(10_000),
            seed_length: 1,
            key_length: 1,
        });

    UdsServer::new(
        config,
        Handler {
            still_working: true,
        },
        Provider,
        NodeAddress(u32::from(PHYSICAL)),
    )
}

fn out(s: &mut TestServer) -> Vec<(NodeAddress, Vec<u8, MAX_FRAME>), MAX_OUTBOX> {
    let mut buf = Vec::new();
    s.drain_outbox(&mut buf).expect("outbox fits");
    buf
}

/// Sends a ReadDataByIdentifier for the one supported DID.
///
/// ReadDataByIdentifier carries no sub-function byte, so there is no suppress-positive bit to
/// set on it. The clause's suppress-bit clause is covered by the functional-addressing test.
fn read_did(s: &mut TestServer, dst: u16) {
    let request = [0x22, 0xF1, 0x90];
    let frame = InboundFrame::new(NodeAddress(TESTER), NodeAddress(u32::from(dst)), &request);
    s.handle(&frame, Instant::ZERO).expect("handled");
}

// endregion: Fixture

// region: The promise is made

/// A handler reporting work in progress produces `0x78` and leaves the request outstanding.
#[test]
fn a_handler_reporting_pending_work_emits_0x78() {
    let mut s = server();
    read_did(&mut s, PHYSICAL);

    let sent = out(&mut s);
    assert_eq!(sent.len(), 1, "the client is told the request was accepted");
    assert_eq!(
        sent[0].1.as_slice(),
        &[0x7F, 0x22, 0x78],
        "requestCorrectlyReceivedResponsePending for the requested SID"
    );
    assert!(
        s.has_pending_request(),
        "the obligation to answer outlives the request"
    );
}

// endregion: The promise is made

// region: The promise is kept

/// The final response carries the original SID and reaches the original requester, even
/// though no frame is in hand when the work finishes.
#[test]
fn completing_a_pending_request_answers_the_original_requester() {
    let mut s = server();
    read_did(&mut s, PHYSICAL);
    let _ = out(&mut s);

    s.complete_pending(&[0xF1, 0x90, 0xAA], Instant::ZERO)
        .expect("a request was pending");

    let sent = out(&mut s);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].0.0, TESTER, "answered to whoever asked");
    assert_eq!(sent[0].1[0], 0x62, "0x22 + 0x40");
    assert!(!s.has_pending_request(), "the obligation is discharged");
}

/// Work that was accepted and then failed still gets an answer.
#[test]
fn failing_a_pending_request_still_answers() {
    let mut s = server();
    read_did(&mut s, PHYSICAL);
    let _ = out(&mut s);

    s.fail_pending(BuiltinNrc::ConditionsNotCorrect, Instant::ZERO)
        .expect("a request was pending");

    let sent = out(&mut s);
    assert_eq!(sent[0].1.as_slice(), &[0x7F, 0x22, 0x22]);
    assert!(!s.has_pending_request());
}

/// Answering when nothing is outstanding is reported, not ignored.
#[test]
fn completing_with_nothing_pending_is_an_error() {
    let mut s = server();

    let result = s.complete_pending(&[0x00], Instant::ZERO);
    assert!(
        matches!(result, Err(ServerError::NoPendingRequest)),
        "a caller that has lost track of its own work should hear about it"
    );
}

/// The session timer (S3) restarts when the final response goes out, not when the request came
/// in, so work that outlasts S3 does not end the session as soon as it is answered.
#[test]
fn the_final_response_restarts_s3() {
    const EXTENDED: u8 = 0x03;
    const S3_MS: u64 = 5_000;
    let mut extended = SessionConfig::default_session();
    extended.session_type = EXTENDED;
    extended.s3_timeout = Duration::from_millis(S3_MS);

    let config = ServerConfig::new(PHYSICAL, FUNCTIONAL)
        .with_session(SessionConfig::default_session())
        .with_session(extended)
        .with_service(ServiceConfig::new(0x10, &[0x01, EXTENDED]))
        .with_service(ServiceConfig::new(0x22, &[EXTENDED]))
        .with_did(DidConfig::read_only(0xF190, &[EXTENDED]));
    let mut s = TestServer::new(
        config,
        Handler {
            still_working: true,
        },
        Provider,
        NodeAddress(u32::from(PHYSICAL)),
    );

    let send = |s: &mut TestServer, request: &[u8], at: Instant| {
        let frame = InboundFrame::new(
            NodeAddress(TESTER),
            NodeAddress(u32::from(PHYSICAL)),
            request,
        );
        s.handle(&frame, at).expect("handled");
    };
    send(&mut s, &[0x10, EXTENDED], Instant::ZERO);
    send(&mut s, &[0x22, 0xF1, 0x90], Instant::ZERO);
    assert!(s.has_pending_request());
    let _ = out(&mut s);

    // The work finishes after S3 has elapsed since the request.
    let done = Instant::ZERO + Duration::from_millis(S3_MS + 1_000);
    s.complete_pending(&[0xF1, 0x90, 0xAA], done)
        .expect("a request was pending");
    let _ = out(&mut s);

    s.tick(done + Duration::from_millis(S3_MS)).expect("tick");
    assert_eq!(
        s.session_type(),
        EXTENDED,
        "S3 runs from the final response"
    );

    s.tick(done + Duration::from_millis(S3_MS + 1))
        .expect("tick");
    assert_eq!(
        s.session_type(),
        0x01,
        "and still ends the session after S3"
    );
}

// endregion: The promise is kept

// region: The promise is renewed

/// The response-pending timeout expiring re-sends `0x78` rather than letting the client time
/// out on a request the server still intends to answer.
#[test]
fn pending_timeout_expiry_re_sends_0x78() {
    // No margin: the repeat is due exactly when the timeout runs out (the margin has its own
    // tests).
    let mut s = server().with_response_pending_margin(Duration::ZERO);
    read_did(&mut s, PHYSICAL);
    let _ = out(&mut s);

    // Just before the deadline, nothing more is due.
    s.tick(Instant::ZERO + Duration::from_millis(PENDING_TIMEOUT_MS - 1))
        .expect("tick");
    assert!(out(&mut s).is_empty(), "the timeout has not expired yet");

    s.tick(Instant::ZERO + Duration::from_millis(PENDING_TIMEOUT_MS))
        .expect("tick");

    let sent = out(&mut s);
    assert_eq!(sent.len(), 1, "the promise is renewed");
    assert_eq!(sent[0].1.as_slice(), &[0x7F, 0x22, 0x78]);
    assert!(s.has_pending_request(), "still outstanding");
}

/// Ticks at `at_us - 1` (nothing due) and at `at_us` (a repeated `0x78` is due).
fn expect_refresh_at(s: &mut TestServer, at_us: u64) {
    s.tick(Instant::from_micros(at_us - 1)).expect("tick");
    assert!(
        out(s).is_empty(),
        "no repeat before {at_us} us (the timeout minus the margin)"
    );
    s.tick(Instant::from_micros(at_us)).expect("tick");
    let sent = out(s);
    assert_eq!(sent.len(), 1, "a repeat at {at_us} us");
    assert_eq!(sent[0].0.0, TESTER);
    assert_eq!(sent[0].1.as_slice(), &[0x7F, 0x22, 0x78]);
}

/// By default the repeat goes out a tenth of the response-pending timeout early (at most
/// 500 ms), so it reaches the client before the client's timer, started when the previous
/// `0x78` arrived, runs out. Each repeat restarts the timeout from the moment it is sent.
#[test]
fn the_repeat_is_sent_before_the_pending_timeout_runs_out() {
    // (timeout, default margin) in microseconds: a tenth of the timeout, capped at 500 ms.
    for (timeout_ms, margin_us) in [(20, 2_000), (50, 5_000), (5_000, 500_000)] {
        let timeout_us = timeout_ms * 1_000;
        let mut s = server_with_pending_timeout(timeout_ms);
        read_did(&mut s, PHYSICAL);
        let _ = out(&mut s);

        let first = timeout_us - margin_us;
        expect_refresh_at(&mut s, first);
        expect_refresh_at(&mut s, first + timeout_us - margin_us);
        assert!(s.has_pending_request());
    }
}

/// A configured margin is used as given, and limited to half the response-pending timeout so a
/// large margin cannot turn the repeat into a flood.
#[test]
fn a_configured_margin_is_limited_to_half_the_pending_timeout() {
    // (timeout, configured margin, effective margin), all in milliseconds.
    for (timeout_ms, margin_ms, effective_ms) in [(20, 5, 5), (20, 15, 10), (5_000, 1_000, 1_000)] {
        let mut s = server_with_pending_timeout(timeout_ms)
            .with_response_pending_margin(Duration::from_millis(margin_ms));
        read_did(&mut s, PHYSICAL);
        let _ = out(&mut s);

        expect_refresh_at(&mut s, (timeout_ms - effective_ms) * 1_000);
    }
}

/// Whatever the margin, a tick at or after the deadline always sends the repeat: a late tick
/// never skips it.
#[test]
fn a_late_tick_still_sends_the_repeat() {
    let mut s = server();
    read_did(&mut s, PHYSICAL);
    let _ = out(&mut s);

    s.tick(Instant::ZERO + Duration::from_millis(PENDING_TIMEOUT_MS * 3))
        .expect("tick");
    let sent = out(&mut s);
    assert_eq!(sent.len(), 1, "one repeat, not one per missed period");
    assert_eq!(sent[0].1.as_slice(), &[0x7F, 0x22, 0x78]);
}

// endregion: The promise is renewed

// region: One request at a time

/// A second request while one is pending is refused with busyRepeatRequest.
///
/// Interleaving would leave two requests competing for one pending slot, and the first -
/// already promised an answer - would never receive one.
#[test]
fn a_second_request_while_pending_is_refused() {
    let mut s = server();
    read_did(&mut s, PHYSICAL);
    let _ = out(&mut s);

    read_did(&mut s, PHYSICAL);

    let sent = out(&mut s);
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0].1[2], 0x21,
        "busyRepeatRequest - retry, the request itself was fine"
    );
    assert_eq!(
        sent[0].0.0, TESTER,
        "the refusal goes to the requester, not to the server's own address"
    );
    assert!(
        s.has_pending_request(),
        "the first request is still the one owed an answer"
    );
}

/// A functionally addressed request while one is pending is refused too, and the refusal also
/// goes to the requester. busyRepeatRequest is not one of the codes withheld on a functional
/// request.
#[test]
fn a_functional_request_while_pending_is_refused_to_the_requester() {
    let mut s = server();
    read_did(&mut s, PHYSICAL);
    let _ = out(&mut s);

    read_did(&mut s, FUNCTIONAL);

    let sent = out(&mut s);
    assert_eq!(sent.len(), 1, "busyRepeatRequest is not suppressed");
    assert_eq!(sent[0].0.0, TESTER, "answered to whoever asked");
    assert_eq!(sent[0].1.as_slice(), &[0x7F, 0x22, 0x21]);
    assert!(s.has_pending_request());
}

/// A suppressed TesterPresent (`3E 80`) while a request is pending gets no answer (no
/// busyRepeatRequest), physically or functionally addressed.
#[test]
fn a_suppressed_tester_present_while_pending_is_accepted_silently() {
    let mut s = server();
    read_did(&mut s, PHYSICAL);
    let _ = out(&mut s);

    for dst in [FUNCTIONAL, PHYSICAL] {
        let frame = InboundFrame::new(
            NodeAddress(TESTER),
            NodeAddress(u32::from(dst)),
            &[0x3E, 0x80],
        );
        s.handle(&frame, Instant::ZERO).expect("handled");
        assert!(out(&mut s).is_empty(), "no busyRepeatRequest for 3E 80");
    }
    assert!(s.has_pending_request(), "the pending request is unaffected");
}

// endregion: One request at a time

// region: S3 while pending

/// S3 does not end the session while a request is still pending, however long the work takes.
#[test]
fn s3_does_not_end_the_session_while_pending() {
    const EXTENDED: u8 = 0x03;
    const S3_MS: u64 = 5_000;
    let mut extended = SessionConfig::default_session();
    extended.session_type = EXTENDED;
    extended.s3_timeout = Duration::from_millis(S3_MS);

    let config = ServerConfig::new(PHYSICAL, FUNCTIONAL)
        .with_session(SessionConfig::default_session())
        .with_session(extended)
        .with_service(ServiceConfig::new(0x10, &[0x01, EXTENDED]))
        .with_service(ServiceConfig::new(0x22, &[EXTENDED]))
        .with_did(DidConfig::read_only(0xF190, &[EXTENDED]));
    let mut s = TestServer::new(
        config,
        Handler {
            still_working: true,
        },
        Provider,
        NodeAddress(u32::from(PHYSICAL)),
    );
    for request in [&[0x10, EXTENDED][..], &[0x22, 0xF1, 0x90]] {
        let frame = InboundFrame::new(
            NodeAddress(TESTER),
            NodeAddress(u32::from(PHYSICAL)),
            request,
        );
        s.handle(&frame, Instant::ZERO).expect("handled");
    }
    assert!(s.has_pending_request());

    s.tick(Instant::ZERO + Duration::from_millis(S3_MS * 2))
        .expect("tick");
    assert_eq!(
        s.session_type(),
        EXTENDED,
        "still in the session while pending"
    );
}

// endregion: S3 while pending

// region: Precedence over both suppression rules

/// `0x78` and its final response are sent on a functionally addressed request.
///
/// The five "not implemented" codes are withheld on a broadcast, but `0x78` is not one of
/// them and the clause makes the final response mandatory regardless. A promise that could
/// itself be suppressed would commit the server to an answer the client never learns to
/// expect.
#[test]
fn a_functionally_addressed_request_still_gets_0x78_and_its_final_response() {
    let mut s = server();
    read_did(&mut s, FUNCTIONAL);

    let sent = out(&mut s);
    assert_eq!(
        sent[0].1.as_slice(),
        &[0x7F, 0x22, 0x78],
        "0x78 is not suppressed on a functional request"
    );

    s.complete_pending(&[0xF1, 0x90, 0xAA], Instant::ZERO)
        .expect("a request was pending");

    let sent = out(&mut s);
    assert_eq!(
        sent.len(),
        1,
        "the final response is mandatory once 0x78 has been sent"
    );
    assert_eq!(sent[0].1[0], 0x62);
}

// endregion: Precedence over both suppression rules
