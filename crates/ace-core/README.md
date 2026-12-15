# `ace-core`

[![GitHub repo](https://img.shields.io/badge/github-oxibus/ace-8da0cb?logo=github)](https://github.com/oxibus/ace)
[![crates.io version](https://img.shields.io/crates/v/ace-core)](https://crates.io/crates/ace-core)
[![crate usage](https://img.shields.io/crates/d/ace-core)](https://crates.io/crates/ace-core)
[![docs.rs status](https://img.shields.io/docsrs/ace-core)](https://docs.rs/ace-core)
[![crates.io license](https://img.shields.io/crates/l/ace-core)](https://github.com/oxibus/ace/blob/main/LICENSE-APACHE)
[![CI build status](https://github.com/oxibus/ace/actions/workflows/ci.yml/badge.svg)](https://github.com/oxibus/ace/actions)
[![Codecov](https://codecov.io/gh/oxibus/ace/graph/badge.svg?component=ace-core)](https://app.codecov.io/gh/oxibus/ace/components)

Foundation layer. Defines the three codec traits that everything else builds on:

- `FrameRead<'a>` — zero-copy decode from a `&mut &'a [u8]` cursor
- `FrameWrite` — encode into a `Writer` (either `&mut [u8]` or `BytesMut`)
- `Writer` — sealed trait abstracting alloc and no-alloc write targets

Also provides `CodecError`, `AddressMode`, `DiagnosticAddress`, and the `FrameIter<'a, T>` lazy iterator for variable-length repeated fields.

```toml
[dependencies]
ace-core = { path = "../ace-core", default-features = false }
```
