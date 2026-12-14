//! Negative path: a routing activation from a tester the gateway does not register is
//! answered with a denial, not an activation.

use ace_core::Vec;
use ace_core::clock::Instant;
use ace_core::io::{InboundFrame, NodeAddress};
use ace_doip::session::{ActivationAuthProvider, ActivationDenialReason};
use ace_gateway::config::GatewayConfig;
use ace_gateway::gateway::DoipGateway;

#[derive(Clone, Debug)]
struct AllowAll;

impl ActivationAuthProvider for AllowAll {
    fn authenticate(
        &mut self,
        _source_address: u16,
        _oem_data: &[u8],
    ) -> Result<(), ActivationDenialReason> {
        Ok(())
    }
}

const GATEWAY: u16 = 0x1000;
const REGISTERED_TESTER: u16 = 0x0E80;
const UNREGISTERED_TESTER: u16 = 0x0E99;

type Gateway = DoipGateway<8, 1, 64, 8, 4, 4, 64, 64, 8, 4, 4, AllowAll>;

fn gateway() -> Gateway {
    let config = GatewayConfig::new(GATEWAY).with_tester(REGISTERED_TESTER);
    DoipGateway::new(config, AllowAll, NodeAddress(u32::from(GATEWAY)))
}

fn activate(gw: &mut Gateway, tester: u16) {
    let [hi, lo] = tester.to_be_bytes();
    // Routing activation request: version, inverse, type 0x0005, length 11,
    // source address, activation type 0x00, 4 reserved bytes, 4 OEM bytes.
    let req = [
        0x02, 0xFD, 0x00, 0x05, 0x00, 0x00, 0x00, 0x0B, hi, lo, 0x00, 0, 0, 0, 0, 0, 0, 0, 0,
    ];
    let frame = InboundFrame::new(
        NodeAddress(u32::from(tester)),
        NodeAddress(u32::from(GATEWAY)),
        &req,
    );
    gw.handle_tcp(&frame, Instant::ZERO)
        .expect("request handled");
}

#[test]
fn activation_from_an_unregistered_tester_is_denied_unknown_source() {
    let mut gw = gateway();
    activate(&mut gw, UNREGISTERED_TESTER);

    let mut out: Vec<(NodeAddress, Vec<u8, 64>), 8> = Vec::new();
    gw.drain_tcp_outbox(&mut out).expect("outbox drained");

    let (_, reply) = out
        .iter()
        .find(|(dst, _)| dst.0 == u32::from(UNREGISTERED_TESTER))
        .expect("the tester gets a reply");

    // Payload type 0x0006 is RoutingActivationResponse. The activation code is the
    // byte after the 2-byte tester address, the 2-byte gateway address, and the 8-byte header.
    assert_eq!(&reply[2..4], &[0x00, 0x06], "routing activation response");
    assert_eq!(reply[12], 0x00, "DeniedUnknownSourceAddress");
}
