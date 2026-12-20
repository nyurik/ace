//! The optional security relock.
//!
//! A security level unlocked in the default session - where S3 does not run - stayed unlocked
//! until the next reset. `ServerConfig::with_security_timeout` relocks security after an idle period, in any
//! session.

use ace_core::Vec;
use ace_core::clock::{Duration, Instant};
use ace_core::io::{InboundFrame, NodeAddress};
use ace_server::BuiltinNrc;
use ace_server::config::{
    DidConfig, SecurityLevelConfig, ServerConfig, ServiceConfig, SessionConfig,
};
use ace_server::handler::ServerHandler;
use ace_server::security_provider::{SecurityError, SecurityProvider};
use ace_server::server::UdsServer;

// region: Fixture

const MAX_FRAME: usize = 32;
const MAX_OUTBOX: usize = 4;

const PHYSICAL: u16 = 0x1000;
const FUNCTIONAL: u16 = 0x7DF;
const TESTER: u32 = 0x0E80;

const EXTENDED: u8 = 0x03;
const S3_MS: u64 = 5_000;
const LEVEL: u8 = 0x01;
const OTHER_LEVEL: u8 = 0x03;

struct Handler;

impl ServerHandler for Handler {
    type Error = BuiltinNrc;

    fn read_did(&self, did: u16, buf: &mut [u8]) -> Result<usize, Self::Error> {
        // 0xF190 is long-running; the periodic DIDs answer at once.
        if did == 0xF190 {
            return Err(BuiltinNrc::ResponsePending);
        }
        let first = buf.first_mut().ok_or(BuiltinNrc::ResponseTooLong)?;
        *first = 0x11;
        Ok(1)
    }

    fn write_did(&mut self, _did: u16, _data: &[u8]) -> Result<(), Self::Error> {
        Err(BuiltinNrc::RequestOutOfRange)
    }

    fn ecu_reset(&mut self, _reset_type: u8) -> Result<(), Self::Error> {
        Ok(())
    }
}

/// Seed 0xAA; every key is accepted.
struct Provider;

impl SecurityProvider for Provider {
    fn generate_seed(&mut self, _level: u8, buf: &mut [u8]) -> Result<usize, SecurityError> {
        let Some(first) = buf.first_mut() else {
            return Err(SecurityError::InvalidKey);
        };
        *first = 0xAA;
        Ok(1)
    }

    fn validate_key(&self, _level: u8, _seed: &[u8], _key: &[u8]) -> Result<(), SecurityError> {
        Ok(())
    }
}

type TestServer = UdsServer<
    MAX_FRAME,
    MAX_OUTBOX,
    4,
    7,
    3,
    2,
    S3_MS,
    50,
    5_000,
    10_000,
    3,
    4,
    2,
    Handler,
    Provider,
>;

fn session(session_type: u8) -> SessionConfig {
    SessionConfig {
        session_type,
        response_timeout: Duration::from_millis(50),
        response_pending_timeout: Duration::from_millis(5_000),
        s3_timeout: Duration::from_millis(S3_MS),
    }
}

fn level(level: u8) -> SecurityLevelConfig {
    SecurityLevelConfig {
        level,
        max_attempts: 3,
        lockout_duration: Duration::from_millis(10_000),
        seed_length: 1,
        key_length: 1,
    }
}

fn server_with(security_timeout: Option<Duration>) -> TestServer {
    const SESSIONS: &[u8] = &[0x01, EXTENDED];
    let config = ServerConfig::new(PHYSICAL, FUNCTIONAL)
        .with_session(session(0x01))
        .with_session(session(EXTENDED))
        .with_service(ServiceConfig::new(0x10, SESSIONS))
        .with_service(ServiceConfig::new(0x11, SESSIONS))
        .with_service(ServiceConfig::new(0x22, SESSIONS))
        .with_service(ServiceConfig::new(0x27, SESSIONS))
        .with_service(ServiceConfig::new(0x3E, SESSIONS))
        .with_service(ServiceConfig::new(0x85, SESSIONS))
        .with_service(ServiceConfig::new(0x2A, SESSIONS))
        .with_did(DidConfig::read_only(0xF190, SESSIONS))
        .with_did(
            DidConfig::read_only(0xF201, SESSIONS)
                .periodic(Duration::ZERO)
                .secured(LEVEL),
        )
        .with_did(DidConfig::read_only(0xF202, SESSIONS).periodic(Duration::ZERO))
        .with_security_level(level(LEVEL))
        .with_security_level(level(OTHER_LEVEL));
    let config = match security_timeout {
        Some(t) => config.with_security_timeout(t),
        None => config,
    };

    UdsServer::new(config, Handler, Provider, NodeAddress(u32::from(PHYSICAL)))
}

fn ms(ms: u64) -> Instant {
    Instant::ZERO + Duration::from_millis(ms)
}

fn send(s: &mut TestServer, dst: u16, request: &[u8], at: Instant) {
    let frame = InboundFrame::new(NodeAddress(TESTER), NodeAddress(u32::from(dst)), request);
    s.handle(&frame, at).expect("handled");
}

fn out(s: &mut TestServer) -> Vec<(NodeAddress, Vec<u8, MAX_FRAME>), MAX_OUTBOX> {
    let mut buf = Vec::new();
    s.drain_outbox(&mut buf).expect("outbox fits");
    buf
}

/// Unlocks `LEVEL` with a seed request and a key.
fn unlock(s: &mut TestServer, at: Instant) {
    send(s, PHYSICAL, &[0x27, LEVEL], at);
    send(s, PHYSICAL, &[0x27, LEVEL + 1, 0x55], at);
    let sent = out(s);
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[1].1.as_slice(), &[0x67, LEVEL + 1], "key accepted");
    assert_eq!(s.security_level(), LEVEL);
}

// endregion: Fixture

// region: Security timeout

/// Without a security timeout, a level unlocked in the default session stays unlocked: S3 does
/// not run there. This is the behaviour before the setting existed.
#[test]
fn without_a_timeout_an_unlock_in_the_default_session_persists() {
    let mut s = server_with(None);
    unlock(&mut s, ms(0));

    s.tick(ms(S3_MS * 100)).expect("tick");
    assert_eq!(s.security_level(), LEVEL);
    assert_eq!(s.session_type(), 0x01);
}

/// With a security timeout, an idle unlock in the default session is locked again. The timer
/// runs from the last request, and the session does not change.
#[test]
fn a_security_timeout_relocks_after_idle_time() {
    const TIMEOUT_MS: u64 = 2_000;
    let mut s = server_with(Some(Duration::from_millis(TIMEOUT_MS)));
    unlock(&mut s, ms(0));

    s.tick(ms(TIMEOUT_MS)).expect("tick");
    assert_eq!(s.security_level(), LEVEL, "not exceeded yet");

    s.tick(ms(TIMEOUT_MS + 1)).expect("tick");
    assert_eq!(s.security_level(), 0, "relocked");
    assert_eq!(s.session_type(), 0x01, "the session is unchanged");
}

/// Any request restarts the timer, including a functionally addressed TesterPresent with the
/// suppress bit set.
#[test]
fn a_request_restarts_the_security_timeout() {
    const TIMEOUT_MS: u64 = 2_000;
    let mut s = server_with(Some(Duration::from_millis(TIMEOUT_MS)));
    unlock(&mut s, ms(0));

    send(&mut s, FUNCTIONAL, &[0x3E, 0x80], ms(TIMEOUT_MS - 1));
    assert!(out(&mut s).is_empty(), "suppressed");

    s.tick(ms(TIMEOUT_MS + 1)).expect("tick");
    assert_eq!(s.security_level(), LEVEL, "the timer restarted");

    s.tick(ms(2 * TIMEOUT_MS)).expect("tick");
    assert_eq!(s.security_level(), 0);
}

/// A seed request restarts the timer like any request; a seed still unanswered when the timer
/// runs out is discarded with the unlock, so the late key is a sequence error.
#[test]
fn an_abandoned_seed_does_not_block_the_relock() {
    const TIMEOUT_MS: u64 = 2_000;
    let mut s = server_with(Some(Duration::from_millis(TIMEOUT_MS)));
    unlock(&mut s, ms(0));

    // A seed request for another level, whose key does not come in time.
    send(&mut s, PHYSICAL, &[0x27, OTHER_LEVEL], ms(1_000));
    assert_eq!(out(&mut s)[0].1.as_slice(), &[0x67, OTHER_LEVEL, 0xAA]);

    s.tick(ms(1_000 + TIMEOUT_MS)).expect("tick");
    assert_eq!(
        s.security_level(),
        LEVEL,
        "the seed request restarted the timer"
    );

    s.tick(ms(1_000 + TIMEOUT_MS + 1)).expect("tick");
    assert_eq!(s.security_level(), 0, "relocked");

    send(
        &mut s,
        PHYSICAL,
        &[0x27, OTHER_LEVEL + 1, 0x55],
        ms(1_000 + TIMEOUT_MS + 2),
    );
    assert_eq!(
        out(&mut s)[0].1.as_slice(),
        &[0x7F, 0x27, 0x24],
        "the abandoned seed is gone: requestSequenceError"
    );
}

/// A seed requested while still locked also expires, so a late key is a sequence error.
#[test]
fn a_seed_requested_while_locked_expires() {
    const TIMEOUT_MS: u64 = 2_000;
    let mut s = server_with(Some(Duration::from_millis(TIMEOUT_MS)));
    send(&mut s, PHYSICAL, &[0x27, LEVEL], ms(0));
    assert_eq!(out(&mut s)[0].1.as_slice(), &[0x67, LEVEL, 0xAA]);

    s.tick(ms(TIMEOUT_MS + 1)).expect("tick");
    send(
        &mut s,
        PHYSICAL,
        &[0x27, LEVEL + 1, 0x55],
        ms(TIMEOUT_MS + 2),
    );
    assert_eq!(out(&mut s)[0].1.as_slice(), &[0x7F, 0x27, 0x24]);
    assert_eq!(s.security_level(), 0);
}

/// The relock ends periodic subscriptions to secured DIDs; unsecured ones keep streaming.
#[test]
fn the_relock_cancels_secured_periodic_subscriptions() {
    const TIMEOUT_MS: u64 = 1_000;
    let mut s = server_with(Some(Duration::from_millis(TIMEOUT_MS)));
    unlock(&mut s, ms(0));
    send(&mut s, PHYSICAL, &[0x2A, 0x01, 0x01, 0x02], ms(0));
    assert_eq!(out(&mut s)[0].1.as_slice(), &[0x6A, 0x01]);

    s.tick(ms(TIMEOUT_MS + 1)).expect("tick");
    assert_eq!(s.security_level(), 0, "relocked");

    // Slow rate: the first periodic data is due 2 s after the subscription.
    s.tick(ms(2_000)).expect("tick");
    let sent = out(&mut s);
    assert_eq!(sent.len(), 1, "only the unsecured DID is sent");
    assert_eq!(sent[0].1.as_slice(), &[0x02, 0x11]);
}

/// In a non-default session the security timeout also applies; S3 still drops the session.
#[test]
fn the_security_timeout_also_applies_in_a_non_default_session() {
    const TIMEOUT_MS: u64 = 1_000;
    let mut s = server_with(Some(Duration::from_millis(TIMEOUT_MS)));
    send(&mut s, PHYSICAL, &[0x10, EXTENDED], ms(0));
    let _ = out(&mut s);
    unlock(&mut s, ms(0));

    s.tick(ms(TIMEOUT_MS + 1)).expect("tick");
    assert_eq!(s.security_level(), 0, "relocked");
    assert_eq!(s.session_type(), EXTENDED, "S3 has not run out");

    s.tick(ms(S3_MS + 1)).expect("tick");
    assert_eq!(s.session_type(), 0x01);
}

/// The timeout never fires while a request is pending (0x78).
#[test]
fn the_security_timeout_does_not_fire_while_a_request_is_pending() {
    const TIMEOUT_MS: u64 = 2_000;
    let mut s = server_with(Some(Duration::from_millis(TIMEOUT_MS)));
    unlock(&mut s, ms(0));

    send(&mut s, PHYSICAL, &[0x22, 0xF1, 0x90], ms(1));
    assert!(s.has_pending_request());
    let _ = out(&mut s);

    s.tick(ms(10 * TIMEOUT_MS)).expect("tick");
    assert_eq!(
        s.security_level(),
        LEVEL,
        "nothing is relocked while pending"
    );
}

// endregion: Security timeout
