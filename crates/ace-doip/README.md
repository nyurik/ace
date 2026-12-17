# `ace-doip`

[![GitHub repo](https://img.shields.io/badge/github-oxibus/ace-8da0cb?logo=github)](https://github.com/oxibus/ace)
[![crates.io version](https://img.shields.io/crates/v/ace-doip)](https://crates.io/crates/ace-doip)
[![crate usage](https://img.shields.io/crates/d/ace-doip)](https://crates.io/crates/ace-doip)
[![docs.rs status](https://img.shields.io/docsrs/ace-doip)](https://docs.rs/ace-doip)
[![crates.io license](https://img.shields.io/crates/l/ace-doip)](https://github.com/oxibus/ace/blob/main/LICENSE-APACHE)
[![CI build status](https://github.com/oxibus/ace/actions/workflows/ci.yml/badge.svg)](https://github.com/oxibus/ace/actions)
[![Codecov](https://codecov.io/gh/oxibus/ace/graph/badge.svg?component=ace-doip)](https://app.codecov.io/gh/oxibus/ace/components)

DoIP typed message and session layer implementing ISO 13400-2.

**Message layer** — all payload types as structs deriving `FrameCodec`: `RoutingActivationRequest`, `RoutingActivationResponse`, `DiagnosticMessage`, `DiagnosticMessageAck`, `DiagnosticMessageNack`, `VehicleAnnouncementMessage`, `EntityStatusResponse`, `AliveCheckRequest`, `AliveCheckResponse`, and more.

**Session layer** — `ActivationStateMachine` and `ConnectionState` model the per-TCP-connection routing activation lifecycle:

```text
Idle → ActivationPending → Active → Deactivated
```

`ActivationAuthProvider` is a hook trait for OEM-specific authentication on `CentralSecurity` (0xFF) activation:

```rust
use ace_doip::session::ActivationDenialReason;

pub trait ActivationAuthProvider {
    fn authenticate(
        &mut self,
        source_address: u16,
        oem_data: &[u8],
    ) -> Result<(), ActivationDenialReason>;
}
```

`DoipFrameExt` provides semantic accessors on `DoipFrame`:

```rust
use ace_doip::ext::DoipFrameExt;
use ace_proto::DoipFrame;

fn main() -> Result<(), ace_doip::error::DoipValidationError> {
    let bytes = [0x02, 0xFD, 0x80, 0x01, 0x00, 0x00, 0x00, 0x04, 0x0E, 0x00, 0x00, 0x01];
    let frame = DoipFrame::from_slice(&bytes);
    frame.validate_header()?;          // checks version, inverse, type, length
    frame.payload_type();              // Option<Result<PayloadType, _>>
    frame.payload_bytes();             // Option<&[u8]> — bytes after 8-byte header
    frame.payload_length_declared();   // length from header bytes 4-7
    Ok(())
}
```
