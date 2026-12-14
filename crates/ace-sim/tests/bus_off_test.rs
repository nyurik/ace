//! CAN bus-off: a bus in bus-off rejects sends and delivers nothing until
//! `reset_bus_off` restores it. Nothing in the repo calls the reset, so a run that
//! triggers bus-off has no recovery path unless the caller adds one.

use ace_core::clock::Duration;
use ace_core::io::NodeAddress;
use ace_sim::can_bus::{CanBusState, CanEvent, CanFaultConfig, CanSimBus};

const A: NodeAddress = NodeAddress(1);
const B: NodeAddress = NodeAddress(2);

#[test]
fn bus_off_rejects_sends_and_delivers_nothing_until_reset() {
    let mut bus: CanSimBus<8, 4> = CanSimBus::new(1, CanFaultConfig::none());

    bus.trigger_bus_off();
    assert!(
        !bus.send(A, B, &[1, 2, 3]),
        "a bus-off bus must reject sends"
    );
    assert!(bus.tick(Duration::from_millis(10)).is_empty());
    assert!(matches!(bus.bus_state(), CanBusState::BusOff { .. }));
}

#[test]
fn reset_bus_off_restores_delivery() {
    let mut bus: CanSimBus<8, 4> = CanSimBus::new(1, CanFaultConfig::none());

    bus.trigger_bus_off();
    bus.reset_bus_off();

    assert!(matches!(bus.bus_state(), CanBusState::Active));
    assert!(bus.send(A, B, &[1, 2, 3]), "a reset bus must accept sends");
    assert_eq!(bus.tick(Duration::from_millis(10)).len(), 1);
    assert!(
        bus.drain_events()
            .any(|e| matches!(e, CanEvent::BusRecovered)),
        "the reset must report BusRecovered"
    );
}
