# `ace-uds`

[![GitHub repo](https://img.shields.io/badge/github-oxibus/ace-8da0cb?logo=github)](https://github.com/oxibus/ace)
[![crates.io version](https://img.shields.io/crates/v/ace-uds)](https://crates.io/crates/ace-uds)
[![crate usage](https://img.shields.io/crates/d/ace-uds)](https://crates.io/crates/ace-uds)
[![docs.rs status](https://img.shields.io/docsrs/ace-uds)](https://docs.rs/ace-uds)
[![crates.io license](https://img.shields.io/crates/l/ace-uds)](https://github.com/oxibus/ace/blob/main/LICENSE-APACHE)
[![CI build status](https://github.com/oxibus/ace/actions/workflows/ci.yml/badge.svg)](https://github.com/oxibus/ace/actions)
[![Codecov](https://codecov.io/gh/oxibus/ace/graph/badge.svg?component=ace-uds)](https://app.codecov.io/gh/oxibus/ace/components)

UDS typed message layer implementing ISO 14229-1.

Provides all service request and response types as structs and enums deriving `FrameCodec`. Also provides:

- `UdsFrameExt` — semantic accessors on `UdsFrame`: `service_identifier()`, `sub_function_value()`, `is_suppressed()`, `payload()`, `is_negative_response()`, `negative_response_code()`
- `ServiceIdentifier` enum — all ISO 14229-1 SIDs with `has_sub_function()` helper
- Standard UDS enums (`UdsServiceRequest`, NRCs as `NegativeResponseCode`, `UdsSessionTypeByte`, `ResetTypeByte`, ...) come from the [`automotive_diag`](https://crates.io/crates/automotive_diag) crate, re-exported as `ace_uds::automotive_diag`. `*Byte` types keep reserved and vendor-specific values as `Extended(u8)`

```rust
use ace_uds::ext::UdsFrameExt;
use ace_proto::uds::UdsFrame;

let data = [0x22, 0xF1, 0x90];
let frame = UdsFrame::from_slice(&data);
let sid = frame.service_identifier();          // Option<ServiceIdentifier>
let suppressed = frame.is_suppressed();        // bool
let payload = frame.payload();                 // &[u8] after SID byte
```
