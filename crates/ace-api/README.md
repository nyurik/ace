# ace-api

[![GitHub repo](https://img.shields.io/badge/github-oxibus/ace-8da0cb?logo=github)](https://github.com/oxibus/ace)
[![crates.io version](https://img.shields.io/crates/v/ace-api)](https://crates.io/crates/ace-api)
[![crate usage](https://img.shields.io/crates/d/ace-api)](https://crates.io/crates/ace-api)
[![docs.rs status](https://img.shields.io/docsrs/ace-api)](https://docs.rs/ace-api)
[![crates.io license](https://img.shields.io/crates/l/ace-api)](https://github.com/oxibus/ace/blob/main/LICENSE-APACHE)
[![CI build status](https://github.com/oxibus/ace/actions/workflows/ci.yml/badge.svg)](https://github.com/oxibus/ace/actions)
[![Codecov](https://codecov.io/gh/oxibus/ace/graph/badge.svg?component=ace-api)](https://app.codecov.io/gh/oxibus/ace/components)

**Batteries-included entry point for the ACE diagnostics stack.**

> Published on crates.io as **`ace-api`**; imported in code as **`aced`** (the
> library name). Depend on `ace-api` in `Cargo.toml`, then `use aced::…`.

`aced` re-exports the full `ace-*` crate family - core codec traits, UDS, DoIP,
CAN/ISO-TP, simulation, client, server, and gateway - behind a single
dependency, with heap-backed (`alloc`) storage enabled **by default**.

If you're building a normal `std` application - a gateway server, a tester
client, a test harness - this is almost certainly the crate you want. If
you're targeting `no_std` or a memory-constrained embedded target, skip this
crate and depend on the individual `ace-*` crates directly instead (see
[No\_std / embedded use](#no_std--embedded-use) below).

## Quick start

```toml
[dependencies]
ace-api = "0.6.1"
```

That's it - no `[features]` section required. `alloc` is on by default, so
bounded collections throughout the stack (event queues, frame buffers,
outboxes) are backed by the heap instead of large inline arrays, avoiding the
stack-overflow issues that come from oversized `const` capacity generics on
inline storage.

```rust
use aced::client::client::UdsClient;
use aced::gateway::gateway::DoipGateway;

// aced::core, aced::macros, aced::proto, aced::can, aced::sim, aced::uds,
// aced::doip, and aced::server are all available the same way.
```

## Why alloc-by-default here, but not in the underlying crates

The individual `ace-*` crates default to `alloc` **off**, because they're
designed to also serve genuinely `no_std`, no-allocator embedded targets -
that guarantee only holds if nothing forces allocation on them. `aced` exists
specifically to be the opposite: a single, opinionated dependency for
`std` consumers who don't want to think about feature forwarding across ten
crates just to get sensible defaults. The decision to default to `alloc`
is made once, here, and nowhere else in the workspace.

## Feature flags

| Feature | Default | Effect |
|---|---|---|
| `alloc` | ✅ on | Enables heap-backed storage (`alloc::vec::Vec`-based) across every re-exported crate, instead of inline `heapless::Vec` storage. |

To opt out and fall back to heapless/no_std-style storage while still using
this crate (e.g. to keep your own binary's dependency list short while still
targeting a constrained environment):

```toml
[dependencies]
ace-api = { version = "0.6.1", default-features = false }
```

## Crates in this workspace

`aced` re-exports each of the following under a matching module name
(`aced::core`, `aced::uds`, etc.):

| Module | Crate | Description |
|---|---|---|
| `aced::core` | [`ace-core`](https://crates.io/crates/ace-core) | Foundation layer - `FrameRead`, `FrameWrite`, `Writer` codec traits everything else builds on. |
| `aced::macros` | [`ace-macros`](https://crates.io/crates/ace-macros) | Proc-macro crate providing `FrameCodec`, which derives `FrameRead`/`FrameWrite` for structs and enums. |
| `aced::proto` | [`ace-proto`](https://crates.io/crates/ace-proto) | Raw, protocol-agnostic frame wrappers - UDS, DoIP, and CAN frames, with mutable variants. |
| `aced::can` | [`ace-can`](https://crates.io/crates/ace-can) | ISO-TP implementation - reassembler and segmenter bridging DoIP UDS payloads to CAN frames. |
| `aced::sim` | [`ace-sim`](https://crates.io/crates/ace-sim) | Deterministic simulation infrastructure for reproducibly testing protocol state machines. |
| `aced::uds` | [`ace-uds`](https://crates.io/crates/ace-uds) | UDS typed message layer implementing ISO 14229-1. |
| `aced::doip` | [`ace-doip`](https://crates.io/crates/ace-doip) | DoIP typed message and session layer implementing ISO 13400-2. |
| `aced::client` | [`ace-client`](https://crates.io/crates/ace-client) | UDS tester client state machine. |
| `aced::server` | [`ace-server`](https://crates.io/crates/ace-server) | UDS ECU server state machine - session management, security access, timing, periodic DIDs, NRCs. |
| `aced::gateway` | [`ace-gateway`](https://crates.io/crates/ace-gateway) | DoIP gateway, ISO-TP bridge node, and DoIP tester. |

Each of these crates is also independently published and can be depended on
directly.

## No\_std / embedded use

`aced` is not the right dependency for `no_std` or allocator-free targets.
Depend on the individual crates you need instead, with `default-features =
false`:

```toml
[dependencies]
ace-core = { version = "0.6.1", default-features = false }
ace-uds  = { version = "0.6.1", default-features = false }
```

In this mode, bounded collections are backed by `heapless::Vec`, with
capacity fixed at compile time via `const` generics - no heap allocator
required, at the cost of each type reserving its full worst-case capacity
inline. See each crate's own README for its `no_std` support details.

## License

Licensed under either of

- MIT license ([LICENSE-MIT](https://github.com/oxibus/ace/blob/main/LICENSE-MIT))
- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/oxibus/ace/blob/main/LICENSE-APACHE))

at your option.
