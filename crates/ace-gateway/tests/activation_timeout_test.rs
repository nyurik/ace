//! Regression test: a tester waiting for a RoutingActivationResponse had no timer.
//! On a link that never answered, the connection stayed in ActivationPending
//! forever. It now fails with a ConnectionTimeout event.

use ace_core::clock::Instant;
use ace_core::codec::FrameWrite;
use ace_doip::automotive_diag::doip::{ActivationCode, PayloadType, ProtocolVersion};
use ace_doip::header::DoipHeader;
use ace_doip::payload::RoutingActivationResponse;
use ace_gateway::tester::{
    DoipConnection, DoipConnectionConfig, DoipConnectionPhase, DoipTesterEvent,
};

const MAX_TARGETS: usize = 4;
const TCP_MAX_FRAME: usize = 256;
const TCP_MAX_OUTBOX: usize = 8;
const MAX_CONNECTION_ACTIONS: usize = 16;
const PENDING: usize = 4;
const SIM_MAX_FRAME: usize = 256;
const SIM_MAX_OUTBOX: usize = 8;
const MAX_TARGET_EVENTS: usize = 8;
const PERIODIC_DIDS: usize = 4;
const MAX_DATA: usize = 64;

type Connection = DoipConnection<
    MAX_TARGETS,
    TCP_MAX_FRAME,
    TCP_MAX_OUTBOX,
    MAX_CONNECTION_ACTIONS,
    PENDING,
    SIM_MAX_FRAME,
    SIM_MAX_OUTBOX,
    MAX_TARGET_EVENTS,
    PERIODIC_DIDS,
    MAX_DATA,
>;

const GATEWAY_ADDRESS: u16 = 0x1000;
const TESTER_ADDRESS: u16 = 0x0E80;

fn new_connection() -> Connection {
    DoipConnection::new(TESTER_ADDRESS, DoipConnectionConfig::new(GATEWAY_ADDRESS))
}

fn activation_success_frame() -> heapless::Vec<u8, 64> {
    let response = RoutingActivationResponse {
        logical_address: TESTER_ADDRESS.to_be_bytes(),
        source_address: GATEWAY_ADDRESS.to_be_bytes(),
        activation_code: ActivationCode::SuccessfullyActivated.into(),
        reserved: [0u8; 4],
        reserved_for_oem: None,
    };

    let mut payload_buf = [0u8; 32];
    let mut cursor: &mut [u8] = &mut payload_buf;
    response.encode(&mut cursor).expect("payload encodes");
    let payload_len = 32 - cursor.len();

    let version = ProtocolVersion::V2012;
    let header = DoipHeader {
        protocol_version: version.into(),
        inverse_protocol_version: !u8::from(version),
        payload_type: PayloadType::RoutingActivationResponse,
        payload_length: payload_len as u32,
    };
    let mut header_buf = [0u8; 8];
    let mut cursor: &mut [u8] = &mut header_buf;
    header.encode(&mut cursor).expect("header encodes");
    let header_len = 8 - cursor.len();

    let mut frame: heapless::Vec<u8, 64> = heapless::Vec::new();
    frame.extend_from_slice(&header_buf[..header_len]).unwrap();
    frame
        .extend_from_slice(&payload_buf[..payload_len])
        .unwrap();
    frame
}

fn event_kinds(conn: &mut Connection) -> std::vec::Vec<DoipTesterEvent<MAX_DATA>> {
    conn.drain_events().map(|(_, _, event)| event).collect()
}

#[test]
fn silent_activation_ends_with_a_connection_timeout() {
    let mut conn = new_connection();
    conn.on_connected(Instant::ZERO).expect("connect");

    // Inside the activation window the connection keeps waiting.
    conn.tick(Instant::from_micros(1_000_000)).expect("tick");
    assert_eq!(*conn.phase(), DoipConnectionPhase::ActivationPending);
    assert!(event_kinds(&mut conn).is_empty());

    // Past the window, with still no answer, the connection fails.
    conn.tick(Instant::from_micros(3_000_000)).expect("tick");
    assert_eq!(*conn.phase(), DoipConnectionPhase::Failed);
    assert!(
        event_kinds(&mut conn).contains(&DoipTesterEvent::ConnectionTimeout),
        "a silent activation must end with a ConnectionTimeout event"
    );
}

#[test]
fn answered_activation_is_not_timed_out() {
    let mut conn = new_connection();
    conn.on_connected(Instant::ZERO).expect("connect");
    conn.handle(&activation_success_frame(), Instant::from_micros(100_000))
        .expect("response handled");

    conn.tick(Instant::from_micros(3_000_000)).expect("tick");
    assert_eq!(*conn.phase(), DoipConnectionPhase::Active);
    assert!(
        !event_kinds(&mut conn).contains(&DoipTesterEvent::ConnectionTimeout),
        "an activated connection must not time out"
    );
}

#[test]
fn the_activation_window_follows_the_config() {
    use ace_core::clock::Duration;

    let config = DoipConnectionConfig::new(GATEWAY_ADDRESS)
        .with_activation_timeout(Duration::from_millis(10_000));
    let mut conn: Connection = DoipConnection::new(TESTER_ADDRESS, config);
    conn.on_connected(Instant::ZERO).expect("connect");

    // Past the 2 s default, inside the configured 10 s.
    conn.tick(Instant::from_micros(5_000_000)).expect("tick");
    assert_eq!(*conn.phase(), DoipConnectionPhase::ActivationPending);

    conn.tick(Instant::from_micros(11_000_000)).expect("tick");
    assert_eq!(*conn.phase(), DoipConnectionPhase::Failed);
}
