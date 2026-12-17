# `ace-server`

[![GitHub repo](https://img.shields.io/badge/github-oxibus/ace-8da0cb?logo=github)](https://github.com/oxibus/ace)
[![crates.io version](https://img.shields.io/crates/v/ace-server)](https://crates.io/crates/ace-server)
[![crate usage](https://img.shields.io/crates/d/ace-server)](https://crates.io/crates/ace-server)
[![docs.rs status](https://img.shields.io/docsrs/ace-server)](https://docs.rs/ace-server)
[![crates.io license](https://img.shields.io/crates/l/ace-server)](https://github.com/oxibus/ace/blob/main/LICENSE-APACHE)
[![CI build status](https://github.com/oxibus/ace/actions/workflows/ci.yml/badge.svg)](https://github.com/oxibus/ace/actions)
[![Codecov](https://codecov.io/gh/oxibus/ace/graph/badge.svg?component=ace-server)](https://app.codecov.io/gh/oxibus/ace/components)

UDS ECU server state machine (ISO 14229-1 ECU side).

Handles all session management, security access state, P2/S3 timing, periodic DID scheduling, and NRC construction internally. The application provides data and actions via two traits:

**`ServerHandler`** — required hooks for service handling:

```rust,ignore
// Abridged: the `...` parameter lists stand in for each hook's real arguments, so this
// block cannot compile. See `ace_server::handler::ServerHandler` for the exact signatures.
pub trait ServerHandler {
    type Error: NrcError;

    // Required
    fn read_did(&self, did: u16, buf: &mut [u8]) -> Result<usize, Self::Error>;
    fn write_did(&mut self, did: u16, data: &[u8]) -> Result<(), Self::Error>;
    fn ecu_reset(&mut self, reset_type: u8) -> Result<(), Self::Error>;

    // Optional — default returns NRC 0x11 serviceNotSupported
    fn routine_control(&mut self, ...) -> Result<usize, Self::Error> { Err(...) }
    fn communication_control(&mut self, ...) -> Result<(), Self::Error> { Err(...) }
    fn io_control(&mut self, ...) -> Result<usize, Self::Error> { Err(...) }
    fn request_download(&mut self, ...) -> Result<usize, Self::Error> { Err(...) }
    fn transfer_data(&mut self, ...) -> Result<usize, Self::Error> { Err(...) }
    fn request_transfer_exit(&mut self, ...) -> Result<usize, Self::Error> { Err(...) }
    fn request_file_transfer(&mut self, ...) -> Result<usize, Self::Error> { Err(...) }
}
```

**`SecurityProvider`** — seed generation and key validation:

```rust
use ace_server::security_provider::SecurityError;

pub trait SecurityProvider {
    fn generate_seed(&mut self, level: u8, buf: &mut [u8]) -> Result<usize, SecurityError>;
    fn validate_key(&self, level: u8, seed: &[u8], key: &[u8]) -> Result<(), SecurityError>;
}
```

**`ServerConfig`** — ODX-style ECU description built with a fluent builder:

```rust
use ace_core::clock::Duration;
use ace_server::config::{
    DidConfig, SecurityLevelConfig, ServerConfig, ServiceConfig, SessionConfig,
};
let config: ServerConfig<4, 8, 8, 2> = ServerConfig::new(0x0001, 0x7DF)
    .with_session(SessionConfig::default_session())
    .with_session(SessionConfig::extended_session())
    .with_service(ServiceConfig::new(0x22, &[0x01, 0x02, 0x03]))
    .with_service(ServiceConfig::secured(0x2E, &[0x03], 1))
    .with_did(DidConfig::read_only(0xF190, &[0x01, 0x02, 0x03]))
    .with_did(DidConfig::read_write(0xF120, &[0x03], &[0x03]).secured(1))
    .with_security_level(SecurityLevelConfig {
        level: 0x01,
        max_attempts: 3,
        lockout_duration: Duration::from_millis(10_000),
        seed_length: 4,
        key_length: 4,
    });
```

The server is driven by three methods — identical in simulation and production:

```rust,ignore
use ace_core::Vec;
use ace_core::clock::Instant;
use ace_core::io::{InboundFrame, NodeAddress};
use ace_server::server::UdsServer;

// `config` is the `ServerConfig` built above; `Handler` implements
// `ServerHandler` and `NoSecurity` implements `SecurityProvider`.
let mut server: UdsServer<32, 4, 4, 8, 8, 2, 5_000, 50, 5_000, 10_000, 3, 4, 4, Handler, NoSecurity> =
    UdsServer::new(config, Handler, NoSecurity, NodeAddress(0x0001));
let now = Instant::ZERO;
let raw_uds_bytes = [0x22, 0xF1, 0x90];
let src_addr = NodeAddress(0x0E00);
let mut out: Vec<(NodeAddress, Vec<u8, 32>), 4> = Vec::new();
let request = InboundFrame::new(src_addr, NodeAddress(0x0001), &raw_uds_bytes);
server.handle(&request, now).unwrap();  // process inbound frame
server.tick(now).unwrap();              // drive timers
server.drain_outbox(&mut out).unwrap(); // collect responses
```
