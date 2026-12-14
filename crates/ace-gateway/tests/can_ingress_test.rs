//! CAN ingress negative path: a truncated ISO-TP response from an ECU is reported to the
//! caller, not accepted as a complete message.

use ace_can::IsoTpError;
use ace_core::clock::Instant;
use ace_core::io::{InboundFrame, NodeAddress};
use ace_doip::session::{ActivationAuthProvider, ActivationDenialReason};
use ace_gateway::config::{CanNodeEntry, GatewayConfig};
use ace_gateway::gateway::{DoipGateway, GatewayError};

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
const ECU: u16 = 0x1EF1;
const ECU_REQUEST_ID: u32 = 0x7E0;
const ECU_RESPONSE_ID: u32 = 0x7E8;

type Gateway = DoipGateway<8, 1, 64, 8, 4, 4, 64, 64, 8, 4, 4, AllowAll>;

fn gateway() -> Gateway {
    let node = CanNodeEntry {
        logical_address: ECU,
        request_can_id: ECU_REQUEST_ID,
        response_can_id: ECU_RESPONSE_ID,
        functional_can_id: 0x7DF,
    };
    let config = GatewayConfig::new(GATEWAY).with_node(node);
    DoipGateway::new(config, AllowAll, NodeAddress(u32::from(GATEWAY)))
}

#[test]
fn single_frame_shorter_than_its_pci_is_an_error() {
    let mut gw = gateway();

    // The PCI says 5 bytes, and only 2 follow it on the CAN frame.
    let frame = [0x05, 0x62, 0x01];
    let inbound = InboundFrame::new(
        NodeAddress(u32::from(ECU)),
        NodeAddress(ECU_RESPONSE_ID),
        &frame,
    );

    let result = gw.handle_can_frame(&inbound, Instant::ZERO);
    assert!(
        matches!(
            result,
            Err(GatewayError::IsoTpError(IsoTpError::FrameTooShort {
                actual: 2
            }))
        ),
        "a truncated response must be reported, got {result:?}"
    );
}
