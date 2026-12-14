//! Regression test: when `tick` closed a tester's connection, the loop kept its
//! old slot count and indexed past the end of the connection list, panicking
//! with "index out of bounds" while another tester was still connected.
//!
//! The silent tester sits in the lower slot, so its close shifts the live
//! tester into the slot the loop reaches next.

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
const SILENT_TESTER: u16 = 0x0E80;
const LIVE_TESTER: u16 = 0x0E81;

type Gateway = DoipGateway<8, 1, 64, 8, 4, 4, 64, 64, 8, 4, 4, AllowAll>;

fn gateway() -> Gateway {
    let config = GatewayConfig::new(GATEWAY)
        .with_tester(SILENT_TESTER)
        .with_tester(LIVE_TESTER);
    DoipGateway::new(config, AllowAll, NodeAddress(u32::from(GATEWAY)))
}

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
    // Routing activation request: version, inverse, type 0x0005, length 11,
    // source address, activation type 0x00, 4 reserved bytes, 4 OEM bytes.
    let req = [
        0x02, 0xFD, 0x00, 0x05, 0x00, 0x00, 0x00, 0x0B, hi, lo, 0x00, 0, 0, 0, 0, 0, 0, 0, 0,
    ];
    deliver(gw, tester, &req, Instant::ZERO);
}

fn alive_check_response(tester: u16) -> [u8; 10] {
    let [hi, lo] = tester.to_be_bytes();
    [0x02, 0xFD, 0x00, 0x08, 0x00, 0x00, 0x00, 0x02, hi, lo]
}

/// Tester present (`3E 00`) from `tester` to ECU `target`.
fn diagnostic_request(tester: u16, target: u16) -> [u8; 14] {
    let [t_hi, t_lo] = tester.to_be_bytes();
    let [g_hi, g_lo] = target.to_be_bytes();
    [
        0x02, 0xFD, 0x80, 0x01, 0x00, 0x00, 0x00, 0x06, t_hi, t_lo, g_hi, g_lo, 0x3E, 0x00,
    ]
}

fn drain(gw: &mut Gateway) -> Vec<(NodeAddress, Vec<u8, 64>), 8> {
    let mut out: Vec<(NodeAddress, Vec<u8, 64>), 8> = Vec::new();
    gw.drain_tcp_outbox(&mut out).expect("outbox drained");
    out
}

fn sent_to(frames: &Vec<(NodeAddress, Vec<u8, 64>), 8>, tester: u16) -> bool {
    frames.iter().any(|(dst, _)| dst.0 == u32::from(tester))
}

#[test]
fn tick_closing_lower_slot_keeps_upper_slot_working() {
    let mut gw = gateway();
    activate(&mut gw, SILENT_TESTER);
    activate(&mut gw, LIVE_TESTER);
    drain(&mut gw);

    // Both connections are idle past idle_timeout (5 s): both get an alive check.
    gw.tick(Instant::from_micros(10_000_000))
        .expect("first tick");
    let alive_checks = drain(&mut gw);
    assert!(sent_to(&alive_checks, SILENT_TESTER));
    assert!(sent_to(&alive_checks, LIVE_TESTER));

    // Only the live tester answers. Its alive check is then complete.
    deliver(
        &mut gw,
        LIVE_TESTER,
        &alive_check_response(LIVE_TESTER),
        Instant::from_micros(10_100_000),
    );

    // The silent tester's alive check times out (500 ms). The gateway closes its
    // slot. Before the fix this call panicked.
    gw.tick(Instant::from_micros(10_600_000))
        .expect("tick closing the silent tester");

    // The live tester is still connected and its requests are still answered.
    deliver(
        &mut gw,
        LIVE_TESTER,
        &diagnostic_request(LIVE_TESTER, 0x1EF1),
        Instant::from_micros(10_700_000),
    );
    let answers = drain(&mut gw);
    assert!(
        sent_to(&answers, LIVE_TESTER),
        "live tester must still get an answer"
    );
}
