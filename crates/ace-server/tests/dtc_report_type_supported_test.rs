//! ReadDTCInformation (0x19): the handler's `supports_dtc_report_type` is asked after the minimum
//! length check and before the report type's length check.

use ace_core::Vec;
use ace_core::clock::Instant;
use ace_core::io::{InboundFrame, NodeAddress};
use ace_server::BuiltinNrc;
use ace_server::config::{ServerConfig, ServiceConfig, SessionConfig};
use ace_server::handler::ServerHandler;
use ace_server::security_provider::{SecurityError, SecurityProvider};
use ace_server::server::UdsServer;

const MAX_FRAME: usize = 32;
const MAX_OUTBOX: usize = 4;
const PHYSICAL: u16 = 0x1000;

/// Supports only report types 0x01 and 0x0A.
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

    fn supports_dtc_report_type(&self, sub_function: u8) -> bool {
        matches!(sub_function, 0x01 | 0x0A)
    }

    fn read_dtc_information(
        &mut self,
        _sub_function: u8,
        _parameters: &[u8],
        buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        buf[0] = 0xFF;
        Ok(1)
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

type Server = UdsServer<
    MAX_FRAME,
    MAX_OUTBOX,
    2,
    4,
    2,
    2,
    5_000,
    50,
    5_000,
    10_000,
    3,
    4,
    2,
    Handler,
    Provider,
>;

fn exchange(request: &[u8]) -> Option<std::vec::Vec<u8>> {
    let config = ServerConfig::new(PHYSICAL, 0x7DF)
        .with_session(SessionConfig::default_session())
        .with_service(ServiceConfig::new(0x19, &[0x01]));
    let mut s: Server = UdsServer::new(config, Handler, Provider, NodeAddress(u32::from(PHYSICAL)));
    let frame = InboundFrame::new(
        NodeAddress(0x0E80),
        NodeAddress(u32::from(PHYSICAL)),
        request,
    );
    s.handle(&frame, Instant::ZERO).expect("handled");
    let mut sent: Vec<(NodeAddress, Vec<u8, MAX_FRAME>), MAX_OUTBOX> = Vec::new();
    s.drain_outbox(&mut sent).expect("drained");
    sent.into_iter().next().map(|(_, bytes)| bytes.to_vec())
}

#[test]
fn a_missing_sub_function_is_0x13() {
    assert_eq!(exchange(&[0x19]).as_deref(), Some(&[0x7F, 0x19, 0x13][..]));
}

#[test]
fn an_unsupported_report_type_is_0x12_whatever_its_length() {
    for request in [
        &[0x19, 0x0B][..],
        &[0x19, 0x0B, 0x00],
        &[0x19, 0x0B, 0x00, 0x00, 0x00],
        &[0x19, 0x05, 0xFF],
        &[0x19, 0x7F, 0xFF],
        &[0x19, 0x00],
        &[0x19, 0x42, 0x33],
    ] {
        assert_eq!(
            exchange(request).as_deref(),
            Some(&[0x7F, 0x19, 0x12][..]),
            "{request:02x?}"
        );
    }
}

#[test]
fn a_supported_report_type_still_gets_the_length_check() {
    for request in [
        &[0x19, 0x01][..],
        &[0x19, 0x0A, 0x00],
        &[0x19, 0x01, 0xFF, 0xFF],
    ] {
        assert_eq!(
            exchange(request).as_deref(),
            Some(&[0x7F, 0x19, 0x13][..]),
            "{request:02x?}"
        );
    }
    assert_eq!(
        exchange(&[0x19, 0x01, 0xFF]).as_deref(),
        Some(&[0x59, 0x01, 0xFF][..])
    );
    assert_eq!(
        exchange(&[0x19, 0x0A]).as_deref(),
        Some(&[0x59, 0x0A, 0xFF][..])
    );
}
