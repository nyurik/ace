//! Regression test: `tick` returned at the first connection whose action failed, so every
//! connection after it was never ticked, and its timers and actions were starved.
//!
//! The TCP outbox here holds one frame. It is full when the first tick starts, so the first
//! connection's alive check cannot be queued. The second connection must still be ticked.

use ace_core::Vec;
use ace_core::clock::Instant;
use ace_core::io::{InboundFrame, NodeAddress};
use ace_doip::session::{ActivationAuthProvider, ActivationDenialReason};
use ace_gateway::config::GatewayConfig;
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
const FIRST_TESTER: u16 = 0x0E80;
const SECOND_TESTER: u16 = 0x0E81;

type Gateway = DoipGateway<8, 1, 64, 1, 4, 4, 64, 64, 8, 4, 4, AllowAll>;

fn deliver(gw: &mut Gateway, from: u16, data: &[u8], now: Instant) {
    let frame = InboundFrame::new(
        NodeAddress(u32::from(from)),
        NodeAddress(u32::from(GATEWAY)),
        data,
    );
    gw.handle_tcp(&frame, now).expect("frame handled");
}

fn activate(gw: &mut Gateway, tester: u16) {
    let [hi, lo] = tester.to_be_bytes();
    let req = [
        0x02, 0xFD, 0x00, 0x05, 0x00, 0x00, 0x00, 0x0B, hi, lo, 0x00, 0, 0, 0, 0, 0, 0, 0, 0,
    ];
    deliver(gw, tester, &req, Instant::ZERO);
}

fn drain(gw: &mut Gateway) -> Vec<(NodeAddress, Vec<u8, 64>), 1> {
    let mut out: Vec<(NodeAddress, Vec<u8, 64>), 1> = Vec::new();
    gw.drain_tcp_outbox(&mut out).expect("outbox drained");
    out
}

#[test]
fn a_failing_connection_does_not_stop_the_ones_after_it() {
    let config = GatewayConfig::new(GATEWAY)
        .with_tester(FIRST_TESTER)
        .with_tester(SECOND_TESTER);
    let mut gw: Gateway = DoipGateway::new(config, AllowAll, NodeAddress(u32::from(GATEWAY)));

    activate(&mut gw, FIRST_TESTER);
    drain(&mut gw);
    activate(&mut gw, SECOND_TESTER);
    drain(&mut gw);

    // A diagnostic request to an unknown ECU queues a reply, which fills the one-frame outbox.
    let [hi, lo] = FIRST_TESTER.to_be_bytes();
    deliver(
        &mut gw,
        FIRST_TESTER,
        &[
            0x02, 0xFD, 0x80, 0x01, 0x00, 0x00, 0x00, 0x06, hi, lo, 0x1E, 0xF1, 0x3E, 0x00,
        ],
        Instant::ZERO,
    );

    // Both connections are idle past 5 s, so both start an alive check. The first cannot queue
    // its request, and the tick reports that after it has ticked the second one too.
    let result = gw.tick(Instant::from_micros(10_000_000));
    assert!(
        matches!(result, Err(GatewayError::TcpOutboxFull)),
        "{result:?}"
    );
    drain(&mut gw);

    // 600 ms later neither alive check was answered. If the second connection was ticked at
    // 10 s, its check has timed out and the connection closes without sending anything. If it
    // was skipped, it starts its check only now and sends an alive check request.
    gw.tick(Instant::from_micros(10_600_000))
        .expect("second tick");
    let frames = drain(&mut gw);
    assert!(
        !frames
            .iter()
            .any(|(dst, _)| dst.0 == u32::from(SECOND_TESTER)),
        "the second connection must have been ticked during the failing tick: {frames:02x?}"
    );
}
