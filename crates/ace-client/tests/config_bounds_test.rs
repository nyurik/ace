//! Configured timing and address values must not panic the client (panic audit F7, F9).
//!
//! Timing values come from configuration, so an absurdly large value must saturate rather
//! than overflow. A constructor whose address disagrees with the configuration must not trip
//! a debug assertion. In both cases the client keeps the configured address.

use ace_client::client::UdsClient;
use ace_client::config::ClientConfig;
use ace_core::clock::{Duration, Instant};
use ace_core::io::NodeAddress;

const CLIENT: u16 = 0x0E80;
const SERVER: u16 = 0x1726;
const OTHER_CLIENT: u16 = 0x0E81;

type Client = UdsClient<4, 64, 4, 8, 4, 64>;

#[test]
fn set_timing_with_huge_values_saturates_and_never_expires() {
    let mut client = Client::new(
        ClientConfig::new(CLIENT, SERVER),
        NodeAddress(u32::from(CLIENT)),
    );
    let huge = Duration::from_micros(u64::MAX);

    client.set_timing(huge, huge, Duration::from_micros(1));
    client.request(&[0x22, 0xF1, 0x90], Instant::ZERO).unwrap();
    client.tick(Instant::from_micros(u64::MAX - 1)).unwrap();

    assert!(
        !client.has_events(),
        "a deadline beyond the clock range must not fire"
    );
    assert_eq!(client.pending_count(), 1);
}

#[test]
fn constructor_with_a_different_address_keeps_the_configured_one() {
    let client = Client::new(
        ClientConfig::new(CLIENT, SERVER),
        NodeAddress(u32::from(OTHER_CLIENT)),
    );

    assert_eq!(client.address(), &NodeAddress(u32::from(CLIENT)));
}
