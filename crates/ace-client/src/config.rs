// region: Imports

use ace_core::clock::Duration;

// endregion: Imports

// region: Client Config

/// Configuration for a UDS tester client.
///
/// Controls timing behaviour only - the client tracks no session or security state. All session
/// and security management is the responsibility of the caller.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct ClientConfig {
    /// How long to wait for a response before declaring a timeout (ISO 14229-1 P2Client). Should
    /// match or slightly exceed the server's P2Server_max.
    pub response_timeout: Duration,

    /// How long to wait for the final response after a 0x78 Response Pending (ISO 14229-1
    /// P2*Client). Should match or slightly exceed the server's P2*Server_max.
    pub response_pending_timeout: Duration,

    /// Physical address of this client node.
    pub physical_address: u16,

    /// Physical address of the target server.
    pub target_address: u16,
}

impl ClientConfig {
    pub fn new(physical_address: u16, target_address: u16) -> Self {
        Self {
            response_timeout: Duration::from_millis(150),
            response_pending_timeout: Duration::from_millis(5_000),
            physical_address,
            target_address,
        }
    }

    pub fn with_response_timeout(mut self, timeout: Duration) -> Self {
        self.response_timeout = timeout;
        self
    }

    pub fn with_response_pending_timeout(mut self, timeout: Duration) -> Self {
        self.response_pending_timeout = timeout;
        self
    }
}

// endregion: Client Config
