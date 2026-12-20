//! The configured default session.
//!
//! The server used to return to session 0x01 on an S3 timeout or an ECU reset whatever its
//! configuration said. `ServerConfig::with_default_session` names the session to return to.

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

/// A vehicle-manufacturer-specific session used as the power-on session.
const CUSTOM_DEFAULT: u8 = 0x41;
const EXTENDED: u8 = 0x03;
const S3_MS: u64 = 5_000;

struct Handler;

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
    5,
    1,
    2,
    S3_MS,
    50,
    5_000,
    10_000,
    3,
    4,
    1,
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

fn server(default_session: Option<u8>) -> TestServer {
    const SESSIONS: &[u8] = &[0x01, EXTENDED, CUSTOM_DEFAULT];
    let config = ServerConfig::new(PHYSICAL, FUNCTIONAL)
        .with_session(session(0x01))
        .with_session(session(EXTENDED))
        .with_session(session(CUSTOM_DEFAULT))
        .with_service(ServiceConfig::new(0x10, SESSIONS))
        .with_service(ServiceConfig::new(0x11, SESSIONS))
        .with_service(ServiceConfig::new(0x85, SESSIONS));
    let config = match default_session {
        Some(d) => config.with_default_session(d),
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

// endregion: Fixture

// region: Default session

/// Without the setting the server keeps ISO 14229-1's defaultSession.
#[test]
fn the_default_session_is_0x01_unless_configured() {
    let s = server(None);
    assert_eq!(s.session_type(), 0x01);
}

/// The server starts in the configured session, and S3 does not run there.
#[test]
fn the_server_starts_in_the_configured_default_session() {
    let mut s = server(Some(CUSTOM_DEFAULT));
    assert_eq!(s.session_type(), CUSTOM_DEFAULT);

    s.tick(ms(S3_MS * 10)).expect("tick");
    assert_eq!(
        s.session_type(),
        CUSTOM_DEFAULT,
        "no S3 in the default session"
    );
}

/// S3 does not run in ISO defaultSession 0x01 either, even with another configured default.
#[test]
fn s3_does_not_run_in_0x01_with_a_configured_default() {
    let mut s = server(Some(CUSTOM_DEFAULT));
    send(&mut s, PHYSICAL, &[0x10, 0x01], ms(0));
    assert_eq!(s.session_type(), 0x01);

    s.tick(ms(S3_MS * 10)).expect("tick");
    assert_eq!(s.session_type(), 0x01, "no S3 in 0x01");
}

/// An S3 timeout returns to the configured default session, not to 0x01.
#[test]
fn s3_returns_to_the_configured_default_session() {
    let mut s = server(Some(CUSTOM_DEFAULT));
    send(&mut s, PHYSICAL, &[0x10, EXTENDED], ms(0));
    assert_eq!(s.session_type(), EXTENDED);

    s.tick(ms(S3_MS)).expect("tick");
    assert_eq!(s.session_type(), EXTENDED, "S3 has not been exceeded");

    s.tick(ms(S3_MS + 1)).expect("tick");
    assert_eq!(s.session_type(), CUSTOM_DEFAULT);
}

/// An ECU reset returns to the configured default session.
#[test]
fn an_ecu_reset_returns_to_the_configured_default_session() {
    let mut s = server(Some(CUSTOM_DEFAULT));
    send(&mut s, PHYSICAL, &[0x10, EXTENDED], ms(0));
    send(&mut s, PHYSICAL, &[0x11, 0x01], ms(1));

    assert_eq!(s.take_pending_reset(), Some(0x01));
    assert_eq!(s.session_type(), CUSTOM_DEFAULT);
}

/// Entering the configured default session switches DTC setting back on, as entering 0x01
/// does without the setting.
#[test]
fn entering_the_configured_default_session_switches_dtc_setting_on() {
    let mut s = server(Some(CUSTOM_DEFAULT));
    send(&mut s, PHYSICAL, &[0x10, EXTENDED], ms(0));
    send(&mut s, PHYSICAL, &[0x85, 0x02], ms(1));
    assert!(!s.dtc_setting_enabled(), "DTC setting off");

    send(&mut s, PHYSICAL, &[0x10, EXTENDED], ms(2));
    assert!(
        !s.dtc_setting_enabled(),
        "a non-default session leaves it off"
    );

    send(&mut s, PHYSICAL, &[0x10, CUSTOM_DEFAULT], ms(3));
    assert_eq!(s.session_type(), CUSTOM_DEFAULT);
    assert!(s.dtc_setting_enabled());
}

// endregion: Default session
