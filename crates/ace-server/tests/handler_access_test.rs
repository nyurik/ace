//! `UdsServer::handler` and `handler_mut` give the application access to the state in its handler.

use ace_core::Vec;
use ace_core::clock::Instant;
use ace_core::io::{InboundFrame, NodeAddress};
use ace_server::BuiltinNrc;
use ace_server::config::{DidConfig, ServerConfig, ServiceConfig, SessionConfig};
use ace_server::handler::ServerHandler;
use ace_server::security_provider::{SecurityError, SecurityProvider};
use ace_server::server::UdsServer;

const MAX_FRAME: usize = 32;
const MAX_OUTBOX: usize = 4;
const PHYSICAL: u16 = 0x1000;

struct Handler {
    value: u8,
}

impl ServerHandler for Handler {
    type Error = BuiltinNrc;

    fn read_did(&self, _did: u16, buf: &mut [u8]) -> Result<usize, Self::Error> {
        buf[0] = self.value;
        Ok(1)
    }

    fn write_did(&mut self, _did: u16, _data: &[u8]) -> Result<(), Self::Error> {
        Err(BuiltinNrc::RequestOutOfRange)
    }

    fn ecu_reset(&mut self, _reset_type: u8) -> Result<(), Self::Error> {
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

#[test]
fn the_application_reaches_its_handler() {
    let config = ServerConfig::new(PHYSICAL, 0x7DF)
        .with_session(SessionConfig::default_session())
        .with_service(ServiceConfig::new(0x22, &[0x01]))
        .with_did(DidConfig::read_only(0xF100, &[0x01]));
    let mut server: Server = UdsServer::new(
        config,
        Handler { value: 1 },
        Provider,
        NodeAddress(u32::from(PHYSICAL)),
    );
    assert_eq!(server.handler().value, 1);
    server.handler_mut().value = 7;

    let request = [0x22, 0xF1, 0x00];
    let frame = InboundFrame::new(
        NodeAddress(0x0E80),
        NodeAddress(u32::from(PHYSICAL)),
        &request,
    );
    server.handle(&frame, Instant::ZERO).expect("handled");
    let mut sent: Vec<(NodeAddress, Vec<u8, MAX_FRAME>), MAX_OUTBOX> = Vec::new();
    server.drain_outbox(&mut sent).expect("drained");
    let response = sent.first().map(|(_, bytes)| bytes.to_vec());
    assert_eq!(response, Some(vec![0x62, 0xF1, 0x00, 7]));
}
