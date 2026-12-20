// region: Imports

use ace_client::client::UdsClient;
use ace_client::config::ClientConfig;
use ace_sim::clock::Duration;
use ace_sim::io::NodeAddress;

use crate::harness::DstScenarioUdsClient;

// endregion: Imports

/// Builds a default test client with timings that comfortably exceed the default server P2 timing.
pub fn default_client(address: NodeAddress, target: NodeAddress) -> DstScenarioUdsClient {
    let config = ClientConfig::new(address.0 as u16, target.0 as u16)
        .with_response_timeout(Duration::from_millis(200))
        .with_response_pending_timeout(Duration::from_millis(6_000));

    UdsClient::new(config, address)
}
