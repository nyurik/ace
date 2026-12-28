# `ace-can`

[![GitHub repo](https://img.shields.io/badge/github-oxibus/ace-8da0cb?logo=github)](https://github.com/oxibus/ace)
[![crates.io version](https://img.shields.io/crates/v/ace-can)](https://crates.io/crates/ace-can)
[![crate usage](https://img.shields.io/crates/d/ace-can)](https://crates.io/crates/ace-can)
[![docs.rs status](https://img.shields.io/docsrs/ace-can)](https://docs.rs/ace-can)
[![crates.io license](https://img.shields.io/crates/l/ace-can)](https://github.com/oxibus/ace/blob/main/LICENSE-APACHE)
[![CI build status](https://github.com/oxibus/ace/actions/workflows/ci.yml/badge.svg)](https://github.com/oxibus/ace/actions)
[![Codecov](https://codecov.io/gh/oxibus/ace/graph/badge.svg?component=ace-can)](https://app.codecov.io/gh/oxibus/ace/components)

ISO-TP implementation (ISO 15765-2) for classic CAN and CAN FD, without I/O, clock or allocation.

`IsoTpChannel` is a complete endpoint: it segments and reassembles in both directions at once, and handles flow control, STmin, timeouts, padding and address bytes. Pass it received frames, and send the frames it returns:

```rust
use ace_can::{IsoTpChannel, IsoTpChannelConfig, IsoTpChannelError, IsoTpFrameFormat};
use ace_core::clock::Instant;

fn main() -> Result<(), IsoTpChannelError> {
    // Receives messages of up to 4095 bytes, sends up to 256
    let mut channel: IsoTpChannel<4095, 256> =
        IsoTpChannel::new(IsoTpChannelConfig::new(IsoTpFrameFormat::Classic));
    let now = Instant::ZERO; // your clock

    // For the data field of every CAN frame with the peer's ID:
    if let Some(request) = channel.handle(&[0x02, 0x3E, 0x00], now)? {
        assert_eq!(request, [0x3E, 0x00]);
        channel.send(&[0x7E, 0x00])?;
    }

    // Afterwards, and when `channel.next_poll_at()` is reached:
    let mut buf = [0; 64];
    while let Some(frame) = channel.poll(&mut buf, now)? {
        assert_eq!(frame, [0x02, 0x7E, 0x00]); // put it on the bus
    }
    Ok(())
}
```

## Building blocks

`Segmenter` and `Reassembler` each handle one direction, for callers that need their own flow control or timing. They operate on pure PCI bytes: callers strip/prepend the address byte.

```rust
use ace_can::{IsoTpAddressingMode::Normal, SegmentResult, Segmenter, SegmenterConfig};

fn main() -> Result<(), ace_can::IsoTpError> {
    let uds_payload = [0x22, 0xF1, 0x90];
    // Segmenter — owns its payload buffer, no lifetime, no unsafe
    let mut seg = Segmenter::<4096>::new(SegmenterConfig::classic(Normal));
    seg.start(&uds_payload)?;

    let mut out = [0u8; 8];
    loop {
        match seg.next_frame(&mut out)? {
            SegmentResult::Frame { len } => { /* put out[..len] on CAN bus */ }
            SegmentResult::Complete      => break,
            SegmentResult::WaitForFlowControl => {
                // wait for FC from receiver then call seg.handle_flow_control(fc)
            }
            // Only returned by `next_frame_at`, which honours the receiver's STmin
            SegmentResult::WaitForSeparation { .. } => {}
        }
    }
    Ok(())
}
```

```rust
use ace_can::{IsoTpAddressingMode::Normal, ReassembleResult, Reassembler, ReassemblerConfig};

fn main() -> Result<(), ace_can::IsoTpError> {
    let can_frame_bytes = [0x03, 0x22, 0xF1, 0x90];
    // Reassembler
    let mut rsm = Reassembler::<4096>::new(ReassemblerConfig::new(Normal));
    match rsm.feed(&can_frame_bytes)? {
        ReassembleResult::Complete { len }     => { /* rsm.message(len) */ }
        ReassembleResult::FlowControl { .. }   => { /* send FC back */ }
        ReassembleResult::InProgress           => {}
        ReassembleResult::SessionAborted { .. } => {}
    }
    Ok(())
}
```
