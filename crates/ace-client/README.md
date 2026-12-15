# `ace-client`

[![GitHub repo](https://img.shields.io/badge/github-oxibus/ace-8da0cb?logo=github)](https://github.com/oxibus/ace)
[![crates.io version](https://img.shields.io/crates/v/ace-client)](https://crates.io/crates/ace-client)
[![crate usage](https://img.shields.io/crates/d/ace-client)](https://crates.io/crates/ace-client)
[![docs.rs status](https://img.shields.io/docsrs/ace-client)](https://docs.rs/ace-client)
[![crates.io license](https://img.shields.io/crates/l/ace-client)](https://github.com/oxibus/ace/blob/main/LICENSE-APACHE)
[![CI build status](https://github.com/oxibus/ace/actions/workflows/ci.yml/badge.svg)](https://github.com/oxibus/ace/actions)
[![Codecov](https://codecov.io/gh/oxibus/ace/graph/badge.svg?component=ace-client)](https://app.codecov.io/gh/oxibus/ace/components)

UDS tester client state machine (ISO 14229-1 tester side).

A dumb request/response pipe. Sends raw UDS frames, emits `ClientEvent`s as responses arrive. Tracks P2/P2* timeouts per pending request. Session state, security state, and retry logic are the caller's responsibility.

```rust
let mut client = UdsClient::<1>::new(config, address);

// Send a request
client.request(&[0x10, 0x03], now)?;

// After ticking, drain events
for event in client.drain_events() {
    match event {
        ClientEvent::PositiveResponse { sid, data } => { /* ... */ }
        ClientEvent::NegativeResponse { sid, nrc }  => { /* ... */ }
        ClientEvent::ResponsePending  { sid }        => { /* extended timeout active */ }
        ClientEvent::Timeout          { sid }        => { /* no response in time */ }
        ClientEvent::PeriodicData     { did, data }  => { /* periodic DID data */ }
        ClientEvent::Unsolicited      { data }        => { /* unmatched frame */ }
    }
}
```

Periodic DID subscriptions control classification of `0xF2xx` response frames:

```rust
client.subscribe_periodic(0x90);   // DID 0xF290 low byte
client.unsubscribe_periodic(0x90);
```
