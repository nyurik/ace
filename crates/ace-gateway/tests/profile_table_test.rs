//! Regression test: when the tester's gateway-profile table was full, a new gateway's
//! announcement was written into the last existing profile. That overwrote another
//! gateway's data. The announcement is now not recorded.

use ace_core::clock::Instant;
use ace_core::io::{InboundFrame, NodeAddress};
use ace_gateway::tester::DoipTester;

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

/// One profile slot: the table holds a single gateway.
type Tester = DoipTester<
    1,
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

const TESTER_ADDRESS: u16 = 0x0E80;
const GATEWAY_A: u16 = 0x1000;
const GATEWAY_B: u16 = 0x2000;

/// Vehicle announcement as an ISO 13400-2 2012 frame: 8-byte header, then VIN (17),
/// logical address (2), EID (6), GID (6), further action (1) and VIN/GID sync status (1).
fn announcement(logical_address: u16) -> [u8; 41] {
    let mut frame = [0u8; 41];
    frame[..8].copy_from_slice(&[0x02, 0xFD, 0x00, 0x04, 0x00, 0x00, 0x00, 0x21]);
    frame[8..25].copy_from_slice(b"WVWZZZ1KZAW000001");
    frame[25..27].copy_from_slice(&logical_address.to_be_bytes());
    frame[27..33].copy_from_slice(&[0xAA; 6]);
    frame[33..39].copy_from_slice(&[0xBB; 6]);
    frame
}

fn announce(tester: &mut Tester, gateway: u16, logical_address: u16) {
    let frame = announcement(logical_address);
    let inbound = InboundFrame::new(
        NodeAddress(u32::from(gateway)),
        NodeAddress(u32::from(TESTER_ADDRESS)),
        &frame,
    );
    tester
        .handle(&inbound, Instant::ZERO)
        .expect("announcement handled");
}

#[test]
fn announcement_beyond_the_profile_table_does_not_overwrite_another_gateway() {
    let mut tester: Tester =
        DoipTester::new(TESTER_ADDRESS, NodeAddress(u32::from(TESTER_ADDRESS)));

    announce(&mut tester, GATEWAY_A, 0x1001);
    announce(&mut tester, GATEWAY_B, 0x1002);

    assert_eq!(
        tester.profile(GATEWAY_A).and_then(|p| p.logical_address),
        Some(0x1001),
        "gateway A's profile must keep its own data"
    );
    assert!(
        tester.profile(GATEWAY_B).is_none(),
        "gateway B has no slot, so nothing is recorded for it"
    );
}
