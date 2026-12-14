//! ReadDTCInformation (0x19) report types 0x0F to 0x13, 0x42, 0x55 and 0x56.
//!
//! The server validates the length of each request with the typed codec and passes the report
//! type and its parameters to the handler. The handler builds the report.
//!
//! The layouts of 0x0F to 0x13 are modelled on the report types they resemble and are NOT
//! VERIFIED against ISO 14229-1.

use std::cell::RefCell;
use std::rc::Rc;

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
const TESTER: u32 = 0x0E80;

type Calls = Rc<RefCell<std::vec::Vec<(u8, std::vec::Vec<u8>)>>>;

struct Handler {
    calls: Calls,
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

    fn read_dtc_information(
        &mut self,
        sub_function: u8,
        parameters: &[u8],
        buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        self.calls
            .borrow_mut()
            .push((sub_function, parameters.to_vec()));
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

fn server() -> (Server, Calls) {
    let calls = Calls::default();
    let config = ServerConfig::new(PHYSICAL, 0x7DF)
        .with_session(SessionConfig::default_session())
        .with_service(ServiceConfig::new(0x19, &[0x01]));
    let s = UdsServer::new(
        config,
        Handler {
            calls: Rc::clone(&calls),
        },
        Provider,
        NodeAddress(u32::from(PHYSICAL)),
    );
    (s, calls)
}

fn exchange(s: &mut Server, request: &[u8]) -> Option<std::vec::Vec<u8>> {
    let frame = InboundFrame::new(
        NodeAddress(TESTER),
        NodeAddress(u32::from(PHYSICAL)),
        request,
    );
    s.handle(&frame, Instant::ZERO).expect("handled");
    let mut sent: Vec<(NodeAddress, Vec<u8, MAX_FRAME>), MAX_OUTBOX> = Vec::new();
    s.drain_outbox(&mut sent).expect("drained");
    sent.into_iter().next().map(|(_, bytes)| bytes.to_vec())
}

/// A valid request for each report type, with the parameters after the report type.
const VALID: [&[u8]; 9] = [
    &[0x19, 0x0F, 0x08],
    &[0x19, 0x10, 0x12, 0x34, 0x56, 0x01],
    &[0x19, 0x11, 0x08],
    &[0x19, 0x12, 0x08],
    &[0x19, 0x13, 0x08],
    // 0x42: functional group (0x33 emissions), then the severity mask and status mask.
    &[0x19, 0x42, 0x33, 0x01, 0x08],
    // 0x55: functional group.
    &[0x19, 0x55, 0x33],
    // 0x56: functional group, then the DTC readiness group identifier.
    &[0x19, 0x56, 0x33, 0x01],
    // The suppress bit is not part of the report type.
    &[0x19, 0x8F, 0x08],
];

#[test]
fn each_report_type_reaches_the_hook_with_its_parameters() {
    for request in VALID {
        let (mut s, calls) = server();
        let response = exchange(&mut s, request);

        let sub_function = request[1] & 0x7F;
        if request[1] & 0x80 == 0 {
            assert_eq!(
                response.as_deref(),
                Some(&[0x59, sub_function, 0xFF][..]),
                "{request:02x?}"
            );
        } else {
            assert!(response.is_none(), "suppressed: {request:02x?}");
        }
        assert_eq!(
            *calls.borrow(),
            vec![(sub_function, request[2..].to_vec())],
            "{request:02x?}"
        );
    }
}

#[test]
fn a_wrong_length_is_refused_with_0x13_before_the_hook() {
    for request in [
        &[0x19, 0x0F][..],
        &[0x19, 0x0F, 0x08, 0x00],
        &[0x19, 0x10, 0x12, 0x34, 0x56],
        &[0x19, 0x11],
        &[0x19, 0x12, 0x08, 0x00],
        &[0x19, 0x13],
        &[0x19, 0x42, 0x33, 0x01],
        &[0x19, 0x42, 0x33, 0x01, 0x08, 0x00],
        &[0x19, 0x55],
        &[0x19, 0x55, 0x33, 0x00],
        &[0x19, 0x56, 0x33],
        &[0x19, 0x56, 0x33, 0x01, 0x00],
    ] {
        let (mut s, calls) = server();
        assert_eq!(
            exchange(&mut s, request).as_deref(),
            Some(&[0x7F, 0x19, 0x13][..]),
            "{request:02x?}"
        );
        assert!(calls.borrow().is_empty(), "{request:02x?}");
    }
}
