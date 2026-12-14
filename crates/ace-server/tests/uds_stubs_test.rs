//! Stub services: ReadMemoryByAddress (0x23), ReadScalingDataByIdentifier (0x24), Authentication
//! (0x29), DynamicallyDefineDataIdentifier (0x2C), RequestUpload (0x35), WriteMemoryByAddress
//! (0x3D), SecuredDataTransmission (0x84), ResponseOnEvent (0x86) and LinkControl (0x87).
//!
//! The server owns the protocol: registration, reserved sub-functions, lengths, the suppress bit
//! and the DID checks of 0x24. The handler owns the behaviour. The probe handler records the
//! arguments each hook receives and returns a value the response must carry, so a test shows both
//! that the hook ran with the decoded request and that its output was sent. A handler that leaves
//! the hooks at their defaults answers NRC 0x11.

use std::cell::RefCell;
use std::rc::Rc;

use ace_core::Vec;
use ace_core::clock::Instant;
use ace_core::io::{InboundFrame, NodeAddress};
use ace_server::BuiltinNrc;
use ace_server::config::{DidConfig, ServerConfig, ServiceConfig, SessionConfig};
use ace_server::handler::ServerHandler;
use ace_server::security_provider::{SecurityError, SecurityProvider};
use ace_server::server::UdsServer;

// region: Fixture

const MAX_FRAME: usize = 32;
const MAX_OUTBOX: usize = 4;

const PHYSICAL: u16 = 0x1000;
const FUNCTIONAL: u16 = 0x7DF;
const TESTER: u32 = 0x0E80;

/// Readable in every session.
const OPEN_DID: u16 = 0xF190;

/// Readable in every session, but it needs security level 1, which no test unlocks.
const SECURED_DID: u16 = 0xF1A0;

const ALL_SERVICES: [u8; 9] = [0x23, 0x24, 0x29, 0x2C, 0x35, 0x3D, 0x84, 0x86, 0x87];

/// A byte string the tests compare. The `Vec` in scope is the fixed-capacity one from ace_core.
type Bytes = std::vec::Vec<u8>;

/// One hook call, with the arguments the server passed it.
#[derive(Debug, PartialEq, Eq)]
enum Call {
    ReadMemory(Bytes, Bytes),
    ReadScaling(u16),
    Authentication(u8, Bytes),
    DefineDid(u8, u16, Bytes),
    RequestUpload(u8, Bytes, Bytes),
    WriteMemory(Bytes, Bytes, Bytes),
    SecuredData(Bytes),
    ResponseOnEvent(u8, Bytes),
    LinkControl(u8, Bytes),
}

type Log = Rc<RefCell<std::vec::Vec<Call>>>;

/// Overrides every stub hook. Each one records its arguments and returns a value the response
/// must carry.
struct Probe {
    seen: Log,
    /// When set, the flashing hook refuses the data with NRC 0x33, as a locked ECU would.
    refuse_writes: bool,
}

impl ServerHandler for Probe {
    type Error = BuiltinNrc;

    fn read_did(&self, _did: u16, _buf: &mut [u8]) -> Result<usize, Self::Error> {
        Err(BuiltinNrc::RequestOutOfRange)
    }

    fn write_did(&mut self, _did: u16, _data: &[u8]) -> Result<(), Self::Error> {
        Err(BuiltinNrc::RequestOutOfRange)
    }

    fn ecu_reset(&mut self, _reset_type: u8) -> Result<(), Self::Error> {
        Ok(())
    }

    fn read_memory_by_address(
        &self,
        memory_address: &[u8],
        memory_size: &[u8],
        buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        self.seen.borrow_mut().push(Call::ReadMemory(
            memory_address.to_vec(),
            memory_size.to_vec(),
        ));
        buf[..2].copy_from_slice(&[0xD1, 0xD2]);
        Ok(2)
    }

    fn read_scaling_data(&self, did: u16, buf: &mut [u8]) -> Result<usize, Self::Error> {
        self.seen.borrow_mut().push(Call::ReadScaling(did));
        buf[0] = 0x5C;
        Ok(1)
    }

    fn authentication(
        &mut self,
        sub_function: u8,
        data: &[u8],
        buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        self.seen
            .borrow_mut()
            .push(Call::Authentication(sub_function, data.to_vec()));
        buf[0] = 0xA7;
        Ok(1)
    }

    fn dynamically_define_data_identifier(
        &mut self,
        sub_function: u8,
        data_identifier: u16,
        data: &[u8],
    ) -> Result<(), Self::Error> {
        self.seen.borrow_mut().push(Call::DefineDid(
            sub_function,
            data_identifier,
            data.to_vec(),
        ));
        Ok(())
    }

    fn request_upload(
        &mut self,
        data_format_identifier: u8,
        memory_address: &[u8],
        memory_size: &[u8],
        buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        self.seen.borrow_mut().push(Call::RequestUpload(
            data_format_identifier,
            memory_address.to_vec(),
            memory_size.to_vec(),
        ));
        buf[..3].copy_from_slice(&[0x20, 0x04, 0x00]);
        Ok(3)
    }

    fn transfer_data(
        &mut self,
        _block_sequence_counter: u8,
        _data: &[u8],
        buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        buf[0] = 0xAA;
        Ok(1)
    }

    fn request_transfer_exit(
        &mut self,
        _parameter_record: &[u8],
        _buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Ok(0)
    }

    fn write_memory_by_address(
        &mut self,
        memory_address: &[u8],
        memory_size: &[u8],
        data_record: &[u8],
    ) -> Result<(), Self::Error> {
        self.seen.borrow_mut().push(Call::WriteMemory(
            memory_address.to_vec(),
            memory_size.to_vec(),
            data_record.to_vec(),
        ));
        if self.refuse_writes {
            return Err(BuiltinNrc::SecurityAccessDenied);
        }
        Ok(())
    }

    fn secured_data_transmission(
        &mut self,
        request: &[u8],
        buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        self.seen
            .borrow_mut()
            .push(Call::SecuredData(request.to_vec()));
        buf[..2].copy_from_slice(&[0x5E, 0xC0]);
        Ok(2)
    }

    fn response_on_event(
        &mut self,
        sub_function: u8,
        data: &[u8],
        buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        self.seen
            .borrow_mut()
            .push(Call::ResponseOnEvent(sub_function, data.to_vec()));
        buf[0] = 0x77;
        Ok(1)
    }

    fn link_control(
        &mut self,
        link_control_type: u8,
        data: &[u8],
        buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        self.seen
            .borrow_mut()
            .push(Call::LinkControl(link_control_type, data.to_vec()));
        buf[0] = 0x66;
        Ok(1)
    }
}

fn probe(seen: &Log) -> Probe {
    Probe {
        seen: Rc::clone(seen),
        refuse_writes: false,
    }
}

/// Leaves every stub hook at its default.
struct Defaults;

impl ServerHandler for Defaults {
    type Error = BuiltinNrc;

    fn read_did(&self, _did: u16, _buf: &mut [u8]) -> Result<usize, Self::Error> {
        Err(BuiltinNrc::RequestOutOfRange)
    }

    fn write_did(&mut self, _did: u16, _data: &[u8]) -> Result<(), Self::Error> {
        Err(BuiltinNrc::RequestOutOfRange)
    }

    fn ecu_reset(&mut self, _reset_type: u8) -> Result<(), Self::Error> {
        Ok(())
    }
}

struct Provider;

impl SecurityProvider for Provider {
    fn generate_seed(&mut self, _level: u8, _buf: &mut [u8]) -> Result<usize, SecurityError> {
        Err(SecurityError::InvalidKey)
    }

    fn validate_key(&self, _level: u8, _seed: &[u8], _key: &[u8]) -> Result<(), SecurityError> {
        Err(SecurityError::InvalidKey)
    }
}

type Server<H> =
    UdsServer<MAX_FRAME, MAX_OUTBOX, 3, 16, 2, 2, 5_000, 50, 2_000, 10_000, 3, 4, 2, H, Provider>;

/// Default and extended sessions, both DIDs, and each service in `services` registered in both.
fn server<H: ServerHandler>(handler: H, services: &[u8]) -> Server<H> {
    let both: &[u8] = &[0x01, 0x03];
    let mut config = ServerConfig::new(PHYSICAL, FUNCTIONAL)
        .with_session(SessionConfig::default_session())
        .with_session(SessionConfig::extended_session())
        .with_did(DidConfig::read_only(OPEN_DID, both))
        .with_did(DidConfig::read_only(SECURED_DID, both).secured(1));
    for &sid in services {
        config = config.with_service(ServiceConfig::new(sid, both));
    }

    UdsServer::new(config, handler, Provider, NodeAddress(u32::from(PHYSICAL)))
}

/// Sends `request` to `dst` and returns the single response, if any.
fn exchange_to<H: ServerHandler>(
    s: &mut Server<H>,
    dst: u16,
    request: &[u8],
) -> Option<Vec<u8, MAX_FRAME>> {
    let frame = InboundFrame::new(NodeAddress(TESTER), NodeAddress(u32::from(dst)), request);
    s.handle(&frame, Instant::ZERO).expect("handled");

    let mut sent: Vec<(NodeAddress, Vec<u8, MAX_FRAME>), MAX_OUTBOX> = Vec::new();
    s.drain_outbox(&mut sent).expect("outbox fits");
    assert!(sent.len() <= 1, "at most one response per request");
    sent.into_iter().next().map(|(_, bytes)| bytes)
}

fn exchange<H: ServerHandler>(s: &mut Server<H>, request: &[u8]) -> Option<Vec<u8, MAX_FRAME>> {
    exchange_to(s, PHYSICAL, request)
}

fn expect_nrc(response: Option<Vec<u8, MAX_FRAME>>, sid: u8, nrc: u8) {
    let r = response.expect("a negative response");
    assert_eq!(r.as_slice(), &[0x7F, sid, nrc]);
}

// endregion: Fixture

// region: Probe hooks receive the decoded request, and their output is sent

#[test]
fn read_memory_by_address_hands_the_split_address_and_size_to_the_hook() {
    let seen = Log::default();
    let mut s = server(probe(&seen), &[0x23]);

    // 0x24: the low nibble is the address length (4), the high nibble the size length (2).
    let r = exchange(&mut s, &[0x23, 0x24, 0x00, 0x00, 0x12, 0x34, 0x00, 0x10]).expect("response");

    assert_eq!(
        r.as_slice(),
        &[0x63, 0xD1, 0xD2],
        "0x23 + 0x40, then the data record the hook wrote"
    );
    assert_eq!(
        *seen.borrow(),
        vec![Call::ReadMemory(
            vec![0x00, 0x00, 0x12, 0x34],
            vec![0x00, 0x10]
        )]
    );
}

#[test]
fn read_scaling_data_hands_the_did_to_the_hook_and_echoes_it() {
    let seen = Log::default();
    let mut s = server(probe(&seen), &[0x24]);

    let r = exchange(&mut s, &[0x24, 0xF1, 0x90]).expect("response");

    assert_eq!(
        r.as_slice(),
        &[0x64, 0xF1, 0x90, 0x5C],
        "0x24 + 0x40, the DID, then the scaling byte"
    );
    assert_eq!(*seen.borrow(), vec![Call::ReadScaling(OPEN_DID)]);
}

#[test]
fn authentication_hands_the_sub_function_and_raw_bytes_to_the_hook() {
    let seen = Log::default();
    let mut s = server(probe(&seen), &[0x29]);

    let r = exchange(&mut s, &[0x29, 0x05, 0x01, 0x02]).expect("response");

    assert_eq!(
        r.as_slice(),
        &[0x69, 0x05, 0xA7],
        "0x29 + 0x40, the sub-function echo, then the hook's byte"
    );
    assert_eq!(
        *seen.borrow(),
        vec![Call::Authentication(0x05, vec![0x01, 0x02])]
    );
}

#[test]
fn define_by_identifier_hands_the_ddid_and_source_data_to_the_hook() {
    let seen = Log::default();
    let mut s = server(probe(&seen), &[0x2C]);

    // Define DDID 0xF300 from DID 0xF190, starting at byte 1, two bytes.
    let r = exchange(&mut s, &[0x2C, 0x01, 0xF3, 0x00, 0xF1, 0x90, 0x01, 0x02]).expect("response");

    assert_eq!(
        r.as_slice(),
        &[0x6C, 0x01, 0xF3, 0x00],
        "0x2C + 0x40, the sub-function and the DDID"
    );
    assert_eq!(
        *seen.borrow(),
        vec![Call::DefineDid(0x01, 0xF300, vec![0xF1, 0x90, 0x01, 0x02])]
    );
}

#[test]
fn request_upload_hands_the_format_address_and_size_to_the_hook_and_sends_its_reply() {
    let seen = Log::default();
    let mut s = server(probe(&seen), &[0x35]);

    let r = exchange(
        &mut s,
        &[0x35, 0x00, 0x24, 0x00, 0x00, 0x12, 0x34, 0x00, 0x10],
    )
    .expect("response");

    assert_eq!(
        r.as_slice(),
        &[0x75, 0x20, 0x04, 0x00],
        "0x35 + 0x40, then the reply the hook wrote"
    );
    assert_eq!(
        *seen.borrow(),
        vec![Call::RequestUpload(
            0x00,
            vec![0x00, 0x00, 0x12, 0x34],
            vec![0x00, 0x10]
        )]
    );
}

#[test]
fn request_upload_opens_the_transfer_so_blocks_and_exit_follow() {
    let seen = Log::default();
    let mut s = server(probe(&seen), &[0x35, 0x36, 0x37]);

    // Without an upload, a block is a sequence error.
    expect_nrc(exchange(&mut s, &[0x36, 0x01]), 0x36, 0x24);

    exchange(
        &mut s,
        &[0x35, 0x00, 0x24, 0x00, 0x00, 0x12, 0x34, 0x00, 0x10],
    )
    .expect("upload accepted");

    let block = exchange(&mut s, &[0x36, 0x01]).expect("block response");
    assert_eq!(block.as_slice(), &[0x76, 0x01, 0xAA]);

    let exit = exchange(&mut s, &[0x37]).expect("exit response");
    assert_eq!(exit.as_slice(), &[0x77]);

    // The exit closes the transfer.
    expect_nrc(exchange(&mut s, &[0x37]), 0x37, 0x24);
}

#[test]
fn write_memory_by_address_hands_the_data_to_the_hook_and_echoes_the_address() {
    let seen = Log::default();
    let mut s = server(probe(&seen), &[0x3D]);

    let r = exchange(
        &mut s,
        &[0x3D, 0x24, 0x00, 0x00, 0x12, 0x34, 0x00, 0x10, 0xDE, 0xAD],
    )
    .expect("response");

    assert_eq!(
        r.as_slice(),
        &[0x7D, 0x24, 0x00, 0x00, 0x12, 0x34, 0x00, 0x10],
        "0x3D + 0x40, the address-and-length byte, the address and the size"
    );
    assert_eq!(
        *seen.borrow(),
        vec![Call::WriteMemory(
            vec![0x00, 0x00, 0x12, 0x34],
            vec![0x00, 0x10],
            vec![0xDE, 0xAD]
        )]
    );
}

#[test]
fn a_refused_write_is_sent_as_the_hooks_nrc_without_an_echo() {
    let seen = Log::default();
    let refusing = Probe {
        seen: Rc::clone(&seen),
        refuse_writes: true,
    };
    let mut s = server(refusing, &[0x3D]);

    expect_nrc(
        exchange(
            &mut s,
            &[0x3D, 0x24, 0x00, 0x00, 0x12, 0x34, 0x00, 0x10, 0xDE],
        ),
        0x3D,
        0x33,
    );
    assert_eq!(seen.borrow().len(), 1, "the hook was asked, and refused");
}

#[test]
fn secured_data_transmission_hands_the_raw_request_to_the_hook_and_sends_its_reply() {
    let seen = Log::default();
    let mut s = server(probe(&seen), &[0x84]);

    // Administrative parameter, signature calculation, signature length 2, anti-replay counter,
    // internal SID 0x31, one parameter byte, then the two signature bytes.
    let request = [
        0x84, 0x00, 0x01, 0x00, 0x00, 0x02, 0x00, 0x07, 0x31, 0xAA, 0xBB, 0xCC,
    ];

    let r = exchange(&mut s, &request).expect("response");

    assert_eq!(
        r.as_slice(),
        &[0xC4, 0x5E, 0xC0],
        "0x84 + 0x40, then the bytes the hook wrote"
    );
    assert_eq!(
        *seen.borrow(),
        vec![Call::SecuredData(request[1..].to_vec())]
    );
}

#[test]
fn response_on_event_hands_the_sub_function_to_the_hook_and_echoes_the_event_type() {
    let seen = Log::default();
    let mut s = server(probe(&seen), &[0x86]);

    // Sub-function 0x44: storeEvent (bit 6) is set and the event type is 0x04.
    let r = exchange(&mut s, &[0x86, 0x44, 0x02]).expect("response");

    assert_eq!(
        r.as_slice(),
        &[0xC6, 0x04, 0x77],
        "0x86 + 0x40, the event type without bit 6, then the hook's byte"
    );
    assert_eq!(
        *seen.borrow(),
        vec![Call::ResponseOnEvent(0x44, vec![0x02])]
    );
}

#[test]
fn link_control_hands_the_type_and_mode_to_the_hook() {
    let seen = Log::default();
    let mut s = server(probe(&seen), &[0x87]);

    let r = exchange(&mut s, &[0x87, 0x01, 0x12]).expect("response");

    assert_eq!(
        r.as_slice(),
        &[0xC7, 0x01, 0x66],
        "0x87 + 0x40, the link control type, then the hook's byte"
    );
    assert_eq!(*seen.borrow(), vec![Call::LinkControl(0x01, vec![0x12])]);
}

// endregion: Probe hooks receive the decoded request, and their output is sent

// region: Default hooks answer NRC 0x11

#[test]
fn every_default_hook_answers_service_not_supported() {
    for (request, sid) in [
        (&[0x23, 0x24, 0x00, 0x00, 0x12, 0x34, 0x00, 0x10][..], 0x23),
        (&[0x24, 0xF1, 0x90][..], 0x24),
        (&[0x29, 0x05, 0x01, 0x02][..], 0x29),
        (&[0x2C, 0x01, 0xF3, 0x00, 0xF1, 0x90, 0x01, 0x02][..], 0x2C),
        (
            &[0x35, 0x00, 0x24, 0x00, 0x00, 0x12, 0x34, 0x00, 0x10][..],
            0x35,
        ),
        (
            &[0x3D, 0x24, 0x00, 0x00, 0x12, 0x34, 0x00, 0x10, 0xDE, 0xAD][..],
            0x3D,
        ),
        (
            &[
                0x84, 0x00, 0x01, 0x00, 0x00, 0x02, 0x00, 0x07, 0x31, 0xAA, 0xBB, 0xCC,
            ][..],
            0x84,
        ),
        (&[0x86, 0x44, 0x02][..], 0x86),
        (&[0x87, 0x01, 0x12][..], 0x87),
    ] {
        let mut s = server(Defaults, &ALL_SERVICES);
        expect_nrc(exchange(&mut s, request), sid, 0x11);
    }
}

#[test]
fn a_default_refusal_is_withheld_on_a_functional_request() {
    // ISO 14229-1: serviceNotSupported is not sent back for a functionally addressed request.
    let mut s = server(Defaults, &ALL_SERVICES);

    let r = exchange_to(
        &mut s,
        FUNCTIONAL,
        &[0x23, 0x24, 0x00, 0x00, 0x12, 0x34, 0x00, 0x10],
    );

    assert!(r.is_none());
}

// endregion: Default hooks answer NRC 0x11

// region: Registration and the DID checks run before the hook

#[test]
fn a_service_nobody_registered_is_refused_before_its_hook() {
    let seen = Log::default();
    let mut s = server(probe(&seen), &[0x10]);

    expect_nrc(
        exchange(
            &mut s,
            &[0x3D, 0x24, 0x00, 0x00, 0x12, 0x34, 0x00, 0x10, 0xDE],
        ),
        0x3D,
        0x11,
    );
    assert!(seen.borrow().is_empty(), "the hook is not reached");
}

#[test]
fn an_undefined_did_is_refused_with_0x31_before_the_hook() {
    let seen = Log::default();
    let mut s = server(probe(&seen), &[0x24]);

    expect_nrc(exchange(&mut s, &[0x24, 0xF1, 0x91]), 0x24, 0x31);
    assert!(seen.borrow().is_empty(), "the hook is not reached");
}

#[test]
fn a_secured_did_is_refused_with_0x33_before_the_hook() {
    let seen = Log::default();
    let mut s = server(probe(&seen), &[0x24]);

    expect_nrc(exchange(&mut s, &[0x24, 0xF1, 0xA0]), 0x24, 0x33);
    assert!(seen.borrow().is_empty(), "the hook is not reached");
}

// endregion: Registration and the DID checks run before the hook

// region: Reserved sub-functions and bad lengths are answered by the server

#[test]
fn reserved_sub_functions_are_refused_with_0x12_before_the_hook() {
    for (request, sid) in [
        (&[0x29, 0x09][..], 0x29),
        (&[0x29, 0x7F][..], 0x29),
        (&[0x2C, 0x00, 0xF3, 0x00][..], 0x2C),
        (&[0x2C, 0x04, 0xF3, 0x00][..], 0x2C),
        (&[0x86, 0x02][..], 0x86),
        (&[0x86, 0x0A][..], 0x86),
        (&[0x87, 0x00][..], 0x87),
        (&[0x87, 0x04][..], 0x87),
        (&[0x87, 0x7F][..], 0x87),
    ] {
        let seen = Log::default();
        let mut s = server(probe(&seen), &ALL_SERVICES);

        expect_nrc(exchange(&mut s, request), sid, 0x12);
        assert!(
            seen.borrow().is_empty(),
            "sub-function {:#04x} must not reach the hook",
            request[1]
        );
    }
}

#[test]
fn a_truncated_or_trailing_request_is_refused_with_0x13_before_the_hook() {
    for (request, sid) in [
        (&[0x23][..], 0x23),
        (&[0x23, 0x24, 0x00][..], 0x23),
        (
            &[0x23, 0x24, 0x00, 0x00, 0x12, 0x34, 0x00, 0x10, 0xFF][..],
            0x23,
        ),
        (&[0x24, 0xF1][..], 0x24),
        (&[0x2C][..], 0x2C),
        (&[0x2C, 0x01, 0xF3][..], 0x2C),
        (&[0x29][..], 0x29),
        (&[0x35, 0x00, 0x24, 0x00][..], 0x35),
        (&[0x3D, 0x24, 0x00, 0x00][..], 0x3D),
        (&[0x86][..], 0x86),
        (&[0x87][..], 0x87),
    ] {
        let seen = Log::default();
        let mut s = server(probe(&seen), &ALL_SERVICES);

        expect_nrc(exchange(&mut s, request), sid, 0x13);
        assert!(
            seen.borrow().is_empty(),
            "a malformed request {request:02x?} must not reach the hook"
        );
    }
}

// endregion: Reserved sub-functions and bad lengths are answered by the server

// region: The suppress bit

#[test]
fn a_zero_address_or_size_length_is_refused_with_0x31_before_the_hook() {
    for request in [
        // 0x35 RequestUpload: address length 0, then size length 0.
        &[0x35, 0x00, 0x20, 0x00, 0x10][..],
        &[0x35, 0x00, 0x02, 0x12, 0x34][..],
        // 0x23 ReadMemoryByAddress.
        &[0x23, 0x20, 0x00, 0x10][..],
        &[0x23, 0x02, 0x12, 0x34][..],
        // 0x3D WriteMemoryByAddress, with a data record.
        &[0x3D, 0x20, 0x00, 0x10, 0xAA][..],
        &[0x3D, 0x02, 0x12, 0x34, 0xAA][..],
    ] {
        let seen = Log::default();
        let mut s = server(probe(&seen), &ALL_SERVICES);

        expect_nrc(exchange(&mut s, request), request[0], 0x31);
        assert!(
            seen.borrow().is_empty(),
            "{request:02x?} must not reach the hook"
        );
    }
}

#[test]
fn response_on_event_and_link_control_need_their_exact_parameter_record() {
    for (request, sid) in [
        // 0x86 00 needs eventWindowTime, and nothing after it.
        (&[0x86, 0x00][..], 0x86),
        (&[0x86, 0x00, 0x02, 0xFF][..], 0x86),
        (&[0x86, 0x04][..], 0x86),
        // 0x86 08 needs eventWindowTime and a DTC status mask.
        (&[0x86, 0x08, 0x02][..], 0x86),
        (&[0x86, 0x08, 0x02, 0xFF, 0x00][..], 0x86),
        // 0x87 01 needs a one-byte mode identifier, 0x87 02 a three-byte linkRecord.
        (&[0x87, 0x01][..], 0x87),
        (&[0x87, 0x01, 0x12, 0xFF][..], 0x87),
        (&[0x87, 0x02, 0x01, 0x02][..], 0x87),
        (&[0x87, 0x02, 0x01, 0x02, 0x03, 0x04][..], 0x87),
    ] {
        let seen = Log::default();
        let mut s = server(probe(&seen), &ALL_SERVICES);

        expect_nrc(exchange(&mut s, request), sid, 0x13);
        assert!(
            seen.borrow().is_empty(),
            "{request:02x?} must not reach the hook"
        );
    }

    let seen = Log::default();
    let mut s = server(probe(&seen), &ALL_SERVICES);
    assert!(exchange(&mut s, &[0x86, 0x00, 0x02]).is_some());
    assert!(exchange(&mut s, &[0x87, 0x02, 0x01, 0x02, 0x03]).is_some());
    assert_eq!(
        *seen.borrow(),
        vec![
            Call::ResponseOnEvent(0x00, vec![0x02]),
            Call::LinkControl(0x02, vec![0x01, 0x02, 0x03]),
        ]
    );
}

#[test]
fn a_suppressed_authentication_reaches_the_hook_and_sends_nothing() {
    let seen = Log::default();
    let mut s = server(probe(&seen), &ALL_SERVICES);

    // Sub-function 0x05 with the suppress bit (0x80) set.
    assert!(exchange(&mut s, &[0x29, 0x85, 0x01]).is_none());
    assert_eq!(*seen.borrow(), vec![Call::Authentication(0x05, vec![0x01])]);
}

#[test]
fn a_suppressed_define_request_reaches_the_hook_and_sends_nothing() {
    // 0x2C is listed in has_sub_function, so the suppress bit comes from the frame.
    let seen = Log::default();
    let mut s = server(probe(&seen), &ALL_SERVICES);

    assert!(exchange(&mut s, &[0x2C, 0x81, 0xF3, 0x00, 0xF1, 0x90, 0x01, 0x02]).is_none());
    assert_eq!(
        *seen.borrow(),
        vec![Call::DefineDid(0x01, 0xF300, vec![0xF1, 0x90, 0x01, 0x02])]
    );
}

// endregion: The suppress bit

// region: A hook that reports more bytes than its buffer holds

/// Every hook returns a length one past its buffer, as a broken application would.
struct Oversize;

impl ServerHandler for Oversize {
    type Error = BuiltinNrc;

    fn read_did(&self, _did: u16, buf: &mut [u8]) -> Result<usize, Self::Error> {
        Ok(buf.len() + 1)
    }

    fn write_did(&mut self, _did: u16, _data: &[u8]) -> Result<(), Self::Error> {
        Ok(())
    }

    fn ecu_reset(&mut self, _reset_type: u8) -> Result<(), Self::Error> {
        Ok(())
    }

    fn request_download(
        &mut self,
        _memory_address: &[u8],
        _memory_size: &[u8],
        _compression_method: u8,
        _encrypting_method: u8,
        buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Ok(buf.len() + 1)
    }

    fn transfer_data(
        &mut self,
        _block_sequence_counter: u8,
        _data: &[u8],
        buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Ok(buf.len() + 1)
    }

    fn request_transfer_exit(
        &mut self,
        _parameter_record: &[u8],
        buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Ok(buf.len() + 1)
    }

    fn request_file_transfer(
        &mut self,
        _operation: u8,
        _path: &[u8],
        buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Ok(buf.len() + 1)
    }

    fn read_memory_by_address(
        &self,
        _memory_address: &[u8],
        _memory_size: &[u8],
        buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Ok(buf.len() + 1)
    }

    fn read_scaling_data(&self, _did: u16, buf: &mut [u8]) -> Result<usize, Self::Error> {
        Ok(buf.len() + 1)
    }

    fn authentication(
        &mut self,
        _sub_function: u8,
        _data: &[u8],
        buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Ok(buf.len() + 1)
    }

    fn request_upload(
        &mut self,
        _data_format_identifier: u8,
        _memory_address: &[u8],
        _memory_size: &[u8],
        buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Ok(buf.len() + 1)
    }

    fn secured_data_transmission(
        &mut self,
        _request: &[u8],
        buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Ok(buf.len() + 1)
    }

    fn response_on_event(
        &mut self,
        _sub_function: u8,
        _data: &[u8],
        buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Ok(buf.len() + 1)
    }

    fn link_control(
        &mut self,
        _link_control_type: u8,
        _data: &[u8],
        buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Ok(buf.len() + 1)
    }
}

#[test]
fn a_hook_length_past_its_buffer_is_answered_with_0x14_and_does_not_panic() {
    let services = [
        0x22, 0x23, 0x24, 0x29, 0x34, 0x35, 0x36, 0x37, 0x38, 0x84, 0x86, 0x87,
    ];
    for request in [
        &[0x22, 0xF1, 0x90][..],
        &[0x23, 0x24, 0x00, 0x00, 0x12, 0x34, 0x00, 0x10][..],
        &[0x24, 0xF1, 0x90][..],
        &[0x29, 0x01][..],
        &[0x34, 0x00, 0x24, 0x00, 0x00, 0x12, 0x34, 0x00, 0x10][..],
        &[0x35, 0x00, 0x24, 0x00, 0x00, 0x12, 0x34, 0x00, 0x10][..],
        &[0x38, 0x01, 0x00, 0x01, b'a'][..],
        &[
            0x84, 0x00, 0x01, 0x00, 0x00, 0x02, 0x00, 0x07, 0x31, 0xAA, 0xBB, 0xCC,
        ][..],
        &[0x86, 0x44, 0x02][..],
        &[0x87, 0x01, 0x12][..],
    ] {
        let mut s = server(Oversize, &services);
        let response = exchange(&mut s, request);
        expect_nrc(response, request[0], 0x14);
    }

    // 0x36 and 0x37 need an open transfer, which 0x35 opens before its own reply fails.
    let mut s = server(Oversize, &services);
    exchange(
        &mut s,
        &[0x35, 0x00, 0x24, 0x00, 0x00, 0x12, 0x34, 0x00, 0x10],
    );
    expect_nrc(exchange(&mut s, &[0x36, 0x01, 0xAA]), 0x36, 0x14);
    expect_nrc(exchange(&mut s, &[0x37]), 0x37, 0x14);
}

// endregion: A hook that reports more bytes than its buffer holds

// region: Two-phase ECU reset

/// Accepts or refuses resets, and counts how often the hook ran.
struct ResetHook {
    refuse: bool,
}

impl ServerHandler for ResetHook {
    type Error = BuiltinNrc;

    fn read_did(&self, _did: u16, _buf: &mut [u8]) -> Result<usize, Self::Error> {
        Err(BuiltinNrc::RequestOutOfRange)
    }

    fn write_did(&mut self, _did: u16, _data: &[u8]) -> Result<(), Self::Error> {
        Err(BuiltinNrc::RequestOutOfRange)
    }

    fn ecu_reset(&mut self, _reset_type: u8) -> Result<(), Self::Error> {
        if self.refuse {
            Err(BuiltinNrc::ConditionsNotCorrect)
        } else {
            Ok(())
        }
    }
}

#[test]
fn an_accepted_reset_is_queued_and_handed_to_the_app_after_the_reply() {
    let mut s = server(ResetHook { refuse: false }, &[0x11]);
    assert_eq!(s.take_pending_reset(), None, "nothing before a request");

    let r = exchange(&mut s, &[0x11, 0x03]).expect("positive response");
    assert_eq!(r.as_slice(), &[0x51, 0x03]);

    assert_eq!(s.take_pending_reset(), Some(0x03));
    assert_eq!(s.take_pending_reset(), None, "taken once");
}

#[test]
fn a_suppressed_reset_sends_nothing_but_is_still_recorded() {
    let mut s = server(ResetHook { refuse: false }, &[0x11]);

    assert!(exchange(&mut s, &[0x11, 0x81]).is_none());
    assert_eq!(s.take_pending_reset(), Some(0x01), "suppress bit removed");
}

#[test]
fn a_refused_reset_records_nothing() {
    let mut s = server(ResetHook { refuse: true }, &[0x11]);

    expect_nrc(exchange(&mut s, &[0x11, 0x01]), 0x11, 0x22);
    assert_eq!(s.take_pending_reset(), None);
}

// endregion: Two-phase ECU reset

// region: A deferred transfer step commits its counter only when it succeeds

/// Answers the first TransferData with `0x78` while `defer` is set.
struct Deferring {
    defer: Rc<std::cell::Cell<bool>>,
}

impl ServerHandler for Deferring {
    type Error = BuiltinNrc;

    fn read_did(&self, _did: u16, _buf: &mut [u8]) -> Result<usize, Self::Error> {
        Err(BuiltinNrc::RequestOutOfRange)
    }

    fn write_did(&mut self, _did: u16, _data: &[u8]) -> Result<(), Self::Error> {
        Err(BuiltinNrc::RequestOutOfRange)
    }

    fn ecu_reset(&mut self, _reset_type: u8) -> Result<(), Self::Error> {
        Ok(())
    }

    fn request_download(
        &mut self,
        _memory_address: &[u8],
        _memory_size: &[u8],
        _compression_method: u8,
        _encrypting_method: u8,
        _buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Ok(0)
    }

    fn transfer_data(
        &mut self,
        _block_sequence_counter: u8,
        _data: &[u8],
        _buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        if self.defer.replace(false) {
            Err(BuiltinNrc::ResponsePending)
        } else {
            Ok(0)
        }
    }
}

fn deferring_server() -> (Server<Deferring>, Rc<std::cell::Cell<bool>>) {
    let defer = Rc::new(std::cell::Cell::new(true));
    let mut s = server(
        Deferring {
            defer: Rc::clone(&defer),
        },
        &[0x34, 0x36, 0x37],
    );
    exchange(&mut s, &[0x34, 0x00, 0x11, 0x10, 0x10]).expect("download accepted");
    (s, defer)
}

#[test]
fn a_deferred_block_that_fails_leaves_the_counter_unchanged() {
    let (mut s, _) = deferring_server();

    expect_nrc(exchange(&mut s, &[0x36, 0x01, 0xAA]), 0x36, 0x78);
    assert!(s.has_pending_request());
    s.fail_pending(BuiltinNrc::GeneralProgrammingFailure, Instant::ZERO)
        .expect("failure sent");
    let mut sent: Vec<(NodeAddress, Vec<u8, MAX_FRAME>), MAX_OUTBOX> = Vec::new();
    s.drain_outbox(&mut sent).expect("drained");
    assert_eq!(sent[0].1.as_slice(), &[0x7F, 0x36, 0x72]);

    // Block 1 was never accepted, so block 1 is still the next one.
    let again = exchange(&mut s, &[0x36, 0x01, 0xAA]).expect("block accepted");
    assert_eq!(again.as_slice(), &[0x76, 0x01]);
}

#[test]
fn a_deferred_block_that_completes_advances_the_counter() {
    let (mut s, _) = deferring_server();

    expect_nrc(exchange(&mut s, &[0x36, 0x01, 0xAA]), 0x36, 0x78);
    s.complete_pending(&[0x01], Instant::ZERO)
        .expect("completed");
    let mut sent: Vec<(NodeAddress, Vec<u8, MAX_FRAME>), MAX_OUTBOX> = Vec::new();
    s.drain_outbox(&mut sent).expect("drained");
    assert_eq!(sent[0].1.as_slice(), &[0x76, 0x01]);

    let next = exchange(&mut s, &[0x36, 0x02, 0xAA]).expect("block accepted");
    assert_eq!(next.as_slice(), &[0x76, 0x02]);
}

// endregion: A deferred transfer step commits its counter only when it succeeds

// region: ClearDiagnosticInformation may answer response-pending

struct SlowClear;

impl ServerHandler for SlowClear {
    type Error = BuiltinNrc;

    fn read_did(&self, _did: u16, _buf: &mut [u8]) -> Result<usize, Self::Error> {
        Err(BuiltinNrc::RequestOutOfRange)
    }

    fn write_did(&mut self, _did: u16, _data: &[u8]) -> Result<(), Self::Error> {
        Err(BuiltinNrc::RequestOutOfRange)
    }

    fn ecu_reset(&mut self, _reset_type: u8) -> Result<(), Self::Error> {
        Ok(())
    }

    fn clear_dtc(
        &mut self,
        _group_of_dtc: [u8; 3],
        _memory_selection: Option<u8>,
    ) -> Result<(), Self::Error> {
        Err(BuiltinNrc::ResponsePending)
    }
}

#[test]
fn clear_dtc_can_answer_response_pending_and_finish_later() {
    let mut s = server(SlowClear, &[0x14]);

    expect_nrc(exchange(&mut s, &[0x14, 0xFF, 0xFF, 0xFF]), 0x14, 0x78);
    assert!(s.has_pending_request());

    s.complete_pending(&[], Instant::ZERO).expect("completed");
    let mut sent: Vec<(NodeAddress, Vec<u8, MAX_FRAME>), MAX_OUTBOX> = Vec::new();
    s.drain_outbox(&mut sent).expect("drained");
    assert_eq!(sent[0].1.as_slice(), &[0x54]);
    assert!(!s.has_pending_request());
}

// endregion: ClearDiagnosticInformation may answer response-pending
