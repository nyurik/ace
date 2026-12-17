# `ace-macros`

[![GitHub repo](https://img.shields.io/badge/github-oxibus/ace-8da0cb?logo=github)](https://github.com/oxibus/ace)
[![crates.io version](https://img.shields.io/crates/v/ace-macros)](https://crates.io/crates/ace-macros)
[![crate usage](https://img.shields.io/crates/d/ace-macros)](https://crates.io/crates/ace-macros)
[![docs.rs status](https://img.shields.io/docsrs/ace-macros)](https://docs.rs/ace-macros)
[![crates.io license](https://img.shields.io/crates/l/ace-macros)](https://github.com/oxibus/ace/blob/main/LICENSE-APACHE)
[![CI build status](https://github.com/oxibus/ace/actions/workflows/ci.yml/badge.svg)](https://github.com/oxibus/ace/actions)
[![Codecov](https://codecov.io/gh/oxibus/ace/graph/badge.svg?component=ace-macros)](https://app.codecov.io/gh/oxibus/ace/components)

Proc-macro crate. Provides `#[derive(FrameCodec)]` which generates `FrameRead` and `FrameWrite` impls for structs and enums.

```rust,ignore
use ace_macros::FrameCodec;

// `UdsError` must convert to and from `ace_core::CodecError`.
#[derive(Clone, Debug, PartialEq, Eq, FrameCodec)]
#[frame(error = UdsError)]
pub struct DiagnosticSessionControlRequest {
    pub session_type: DiagnosticSessionType,
}

#[repr(u8)]
#[derive(Clone, Debug, PartialEq, Eq, FrameCodec)]
#[frame(error = UdsError)]
pub enum DiagnosticSessionType {
    #[frame(id = 0x01)]
    DefaultSession,
    #[frame(id = 0x02)]
    ProgrammingSession,
    #[frame(id_pat = "0x05..=0x3F")]
    ISOSAEReserved(u8),
}
```

Field attributes:
- `#[frame(id = 0xNN)]` — discriminant for unit and newtype enum variants
- `#[frame(id_pat = "...")]` — pattern for catchall variants carrying a raw `u8`
- `#[frame(length = expr)]` — fixed byte count for slice fields
- `#[frame(read_all)]` — consume all remaining bytes (trailing `&[u8]` fields)
- `#[frame(skip)]` — exclude from encode/decode, initialise with `Default`
