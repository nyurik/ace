//! A small reference firmware: a UDS server with a stub handler behind an ISO-TP channel, on a
//! bare-metal target.
//!
//! `just test-no-panic` builds it in release mode and looks in the linked ELF for calls into
//! the panic machinery. Input comes from volatile reads, so the optimiser cannot fold the
//! requests away and prove the code paths unreachable for the wrong reason.
//!
//! It is not runnable firmware: there is no vector table or startup code.
#![no_std]
#![no_main]

use core::panic::PanicInfo;
use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};

use ace_can::{IsoTpChannel, IsoTpChannelConfig, IsoTpFrameFormat};
use ace_core::Vec;
use ace_core::clock::Instant;
use ace_core::io::{InboundFrame, NodeAddress};
use ace_server::BuiltinNrc;
use ace_server::config::{DidConfig, ServerConfig, ServiceConfig, SessionConfig};
use ace_server::handler::ServerHandler;
use ace_server::security_provider::{SecurityError, SecurityProvider};
use ace_server::server::UdsServer;

const MAX_FRAME: usize = 64;
const MAX_OUTBOX: usize = 4;

struct Stub;

impl ServerHandler for Stub {
    type Error = BuiltinNrc;

    fn read_did(&self, _did: u16, buf: &mut [u8]) -> Result<usize, Self::Error> {
        let Some(first) = buf.first_mut() else {
            return Err(BuiltinNrc::ResponseTooLong);
        };
        *first = 0xAA;
        Ok(1)
    }

    fn write_did(&mut self, _did: u16, _data: &[u8]) -> Result<(), Self::Error> {
        Ok(())
    }

    fn ecu_reset(&mut self, _reset_type: u8) -> Result<(), Self::Error> {
        Ok(())
    }
}

struct Provider;

impl SecurityProvider for Provider {
    fn generate_seed(&mut self, _level: u8, buf: &mut [u8]) -> Result<usize, SecurityError> {
        let Some(first) = buf.first_mut() else {
            return Err(SecurityError::InvalidKey);
        };
        *first = 0x5A;
        Ok(1)
    }

    fn validate_key(&self, _level: u8, _seed: &[u8], _key: &[u8]) -> Result<(), SecurityError> {
        Err(SecurityError::InvalidKey)
    }
}

type Server = UdsServer<
    MAX_FRAME,
    MAX_OUTBOX,
    3,
    16,
    4,
    2,
    5_000,
    50,
    5_000,
    10_000,
    3,
    4,
    2,
    Stub,
    Provider,
>;

/// Data field of the CAN frame the "bus" delivers. Written by hardware in real firmware, so it is read volatile.
static mut RX: [u8; MAX_FRAME] = [0; MAX_FRAME];
static mut RX_LEN: usize = 0;
static mut NOW_US: u64 = 0;
/// Data field of the CAN frame to send.
static mut TX: [u8; MAX_FRAME] = [0; MAX_FRAME];

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let both: &[u8] = &[0x01, 0x03];
    let mut config = ServerConfig::new(0x1000, 0x7DF)
        .with_session(SessionConfig::default_session())
        .with_session(SessionConfig::extended_session())
        .with_did(DidConfig::read_write(0xF190, both, both).io_controllable(both));
    for sid in [
        0x10, 0x11, 0x22, 0x27, 0x2E, 0x2F, 0x31, 0x34, 0x36, 0x37, 0x3E,
    ] {
        config = config.with_service(ServiceConfig::new(sid, both));
    }
    let mut server = Server::new(config, Stub, Provider, NodeAddress(0x1000));

    let mut channel: IsoTpChannel<MAX_FRAME, MAX_FRAME> =
        IsoTpChannel::new(IsoTpChannelConfig::new(IsoTpFrameFormat::Fd));

    loop {
        let mut frame = [0u8; MAX_FRAME];
        // SAFETY: single-threaded, and RX is only touched here.
        let len = unsafe { read_volatile(addr_of!(RX_LEN)) }.min(MAX_FRAME);
        for (i, byte) in frame.iter_mut().enumerate().take(len) {
            *byte = unsafe { read_volatile(addr_of!(RX[i])) };
        }
        let now = Instant::from_micros(unsafe { read_volatile(addr_of!(NOW_US)) });

        if let Ok(Some(request)) = channel.handle(frame.get(..len).unwrap_or(&[]), now) {
            let request = InboundFrame::new(NodeAddress(0x0E80), NodeAddress(0x1000), request);
            let _ = server.handle(&request, now);
        }
        let _ = server.tick(now);

        let mut out: Vec<(NodeAddress, Vec<u8, MAX_FRAME>), MAX_OUTBOX> = Vec::new();
        let _ = server.drain_outbox(&mut out);
        for (_, response) in &out {
            let _ = channel.send(response);
            while let Ok(Some(data)) = channel.poll(&mut frame, now) {
                for (i, byte) in data.iter().enumerate().take(MAX_FRAME) {
                    // SAFETY: single-threaded, and TX is only touched here.
                    unsafe { write_volatile(addr_of_mut!(TX[i]), *byte) };
                }
            }
        }
        let _ = channel.next_poll_at();
        let _ = server.take_pending_reset();
    }
}
