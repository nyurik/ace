//! Regression tests for the NRC and sub-function depth audit (nrc-depth-audit.md, Table 3) and
//! panic-audit F2. Each test names the audit rank it covers. Each one fails on the code before its
//! fix and passes after it.
//!
//! Negative responses are asserted as whole frames (`7F <SID> <NRC>`), so a test cannot pass on a
//! wrong NRC that happens to share a byte with the right one.

use std::cell::RefCell;
use std::rc::Rc;

use ace_core::Vec;
use ace_core::clock::{Duration, Instant};
use ace_core::io::{InboundFrame, NodeAddress};
use ace_server::BuiltinNrc;
use ace_server::config::{
    DidConfig, SecurityLevelConfig, ServerConfig, ServiceConfig, SessionConfig,
};
use ace_server::handler::ServerHandler;
use ace_server::security_provider::{SecurityError, SecurityProvider};
use ace_server::server::UdsServer;

// region: Fixture

const MAX_FRAME: usize = 32;
const MAX_OUTBOX: usize = 8;
const PHYSICAL: u16 = 0x1000;
const FUNCTIONAL: u16 = 0x7DF;
const TESTER: u32 = 0x0E80;
const LEVEL: u8 = 0x01;

type Bytes = std::vec::Vec<u8>;

/// What the handler was called with.
#[derive(Default)]
struct Log {
    /// (compression, encryption, address, size) per accepted RequestDownload.
    downloads: std::vec::Vec<(u8, u8, Bytes, Bytes)>,
    /// The block sequence counter of each accepted TransferData.
    blocks: std::vec::Vec<u8>,
    exits: u32,
    /// The DID of each InputOutputControl that reached the handler.
    io_controls: std::vec::Vec<u16>,
}

struct Handler {
    log: Rc<RefCell<Log>>,
}

impl ServerHandler for Handler {
    type Error = BuiltinNrc;

    fn read_did(&self, _did: u16, buf: &mut [u8]) -> Result<usize, Self::Error> {
        buf[..2].copy_from_slice(&[0xAA, 0xBB]);
        Ok(2)
    }

    fn write_did(&mut self, _did: u16, _data: &[u8]) -> Result<(), Self::Error> {
        Ok(())
    }

    fn ecu_reset(&mut self, _reset_type: u8) -> Result<(), Self::Error> {
        Ok(())
    }

    fn routine_control(
        &mut self,
        _routine_id: u16,
        _sub_function: u8,
        _data: &[u8],
        buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        buf[0] = 0x55;
        Ok(1)
    }

    fn io_control(
        &mut self,
        did: u16,
        _parameter: u8,
        _control_state: &[u8],
        buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        self.log.borrow_mut().io_controls.push(did);
        buf[0] = 0xCC;
        Ok(1)
    }

    fn request_download(
        &mut self,
        address: &[u8],
        size: &[u8],
        compression: u8,
        encryption: u8,
        buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        self.log.borrow_mut().downloads.push((
            compression,
            encryption,
            address.to_vec(),
            size.to_vec(),
        ));
        buf[..2].copy_from_slice(&[0x20, 0x08]);
        Ok(2)
    }

    fn transfer_data(
        &mut self,
        block_sequence_counter: u8,
        _data: &[u8],
        _buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        self.log.borrow_mut().blocks.push(block_sequence_counter);
        Ok(0)
    }

    fn request_transfer_exit(
        &mut self,
        _parameter_record: &[u8],
        _buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        self.log.borrow_mut().exits += 1;
        Ok(0)
    }
}

/// Every seed is one byte, 0xA0. Every key is accepted.
struct Provider;

impl SecurityProvider for Provider {
    fn generate_seed(&mut self, _level: u8, buf: &mut [u8]) -> Result<usize, SecurityError> {
        buf[0] = 0xA0;
        Ok(1)
    }

    fn validate_key(&self, _level: u8, _seed: &[u8], _key: &[u8]) -> Result<(), SecurityError> {
        Ok(())
    }
}

type TestServer = UdsServer<
    MAX_FRAME,
    MAX_OUTBOX,
    2,
    16,
    8,
    2,
    5_000,
    50,
    5_000,
    10_000,
    3,
    4,
    2,
    Handler,
    Provider,
>;

/// `secure_tester_present` puts service 0x3E behind security level 1 in the configuration.
fn server(secure_tester_present: bool) -> (TestServer, Rc<RefCell<Log>>) {
    let log = Rc::new(RefCell::new(Log::default()));
    let tester_present = if secure_tester_present {
        ServiceConfig::secured(0x3E, &[0x01, 0x02], LEVEL)
    } else {
        ServiceConfig::new(0x3E, &[0x01, 0x02])
    };

    let config = ServerConfig::new(PHYSICAL, FUNCTIONAL)
        .with_session(SessionConfig::default_session())
        .with_session(SessionConfig::programming_session())
        .with_service(ServiceConfig::new(0x10, &[0x01, 0x02]))
        .with_service(ServiceConfig::new(0x11, &[0x01, 0x02]))
        .with_service(ServiceConfig::new(0x19, &[0x01, 0x02]))
        .with_service(ServiceConfig::new(0x27, &[0x01, 0x02]))
        .with_service(ServiceConfig::new(0x28, &[0x01, 0x02]))
        .with_service(ServiceConfig::new(0x2A, &[0x01, 0x02]))
        .with_service(ServiceConfig::new(0x2F, &[0x01, 0x02]))
        .with_service(ServiceConfig::new(0x31, &[0x01, 0x02]))
        .with_service(ServiceConfig::new(0x34, &[0x01, 0x02]))
        .with_service(ServiceConfig::new(0x36, &[0x01, 0x02]))
        .with_service(ServiceConfig::new(0x37, &[0x01, 0x02]))
        .with_service(ServiceConfig::new(0x38, &[0x01, 0x02]))
        .with_service(tester_present)
        .with_did(
            DidConfig::read_write(0xF190, &[0x01, 0x02], &[0x01, 0x02])
                .io_controllable(&[0x01, 0x02]),
        )
        .with_did(
            DidConfig::read_write(0xF191, &[0x01, 0x02], &[0x01, 0x02])
                .io_controllable(&[0x01, 0x02])
                .secured(LEVEL),
        )
        .with_did(DidConfig::read_write(0xF192, &[0x01], &[0x02]).io_controllable(&[0x02]))
        // Writable in the default session, but not IO-controllable.
        .with_did(DidConfig::read_write(0xF193, &[0x01], &[0x01]))
        // IO-controllable in the default session, but not writable.
        .with_did(DidConfig::read_only(0xF194, &[0x01]).io_controllable(&[0x01]))
        .with_did(DidConfig::read_only(0xF290, &[0x01]).periodic(Duration::from_millis(50)))
        .with_did(DidConfig::read_only(0xF292, &[0x01]))
        .with_did(
            DidConfig::read_only(0xF293, &[0x01])
                .periodic(Duration::from_millis(50))
                .secured(LEVEL),
        )
        .with_security_level(SecurityLevelConfig {
            level: LEVEL,
            max_attempts: 3,
            lockout_duration: Duration::from_millis(10_000),
            seed_length: 1,
            key_length: 1,
        });

    let server = UdsServer::new(
        config,
        Handler {
            log: Rc::clone(&log),
        },
        Provider,
        NodeAddress(u32::from(PHYSICAL)),
    );
    (server, log)
}

/// Sends one request and returns every response frame it produced.
fn send(s: &mut TestServer, data: &[u8]) -> std::vec::Vec<Bytes> {
    let frame = InboundFrame::new(NodeAddress(TESTER), NodeAddress(u32::from(PHYSICAL)), data);
    s.handle(&frame, Instant::ZERO).expect("handled");
    drain(s)
}

fn drain(s: &mut TestServer) -> std::vec::Vec<Bytes> {
    let mut out: Vec<(NodeAddress, Vec<u8, MAX_FRAME>), MAX_OUTBOX> = Vec::new();
    s.drain_outbox(&mut out).expect("outbox fits");
    out.into_iter().map(|(_, frame)| frame.to_vec()).collect()
}

/// Sends one request that must produce exactly one response, and returns it.
fn one(s: &mut TestServer, data: &[u8]) -> Bytes {
    let mut responses = send(s, data);
    assert_eq!(responses.len(), 1, "one response expected to {data:02X?}");
    responses.remove(0)
}

fn assert_nrc(response: &[u8], sid: u8, nrc: u8) {
    assert_eq!(response, [0x7F, sid, nrc], "negative response");
}

/// A RequestDownload whose address is 2 bytes and size is 1 byte.
const DOWNLOAD: [u8; 6] = [0x34, 0x00, 0x12, 0x10, 0x00, 0x01];

// endregion: Fixture

// region: 0x27 SecurityAccess

/// Rank 1, panic-audit F2. Sub-function 0x00 is reserved. It must not reach the sendKey arithmetic,
/// where `0 - 1` panics in debug and test builds.
#[test]
fn security_access_sub_function_zero_is_refused_without_panic() {
    let (mut s, _) = server(false);
    assert_nrc(&one(&mut s, &[0x27, 0x00]), 0x27, 0x12);
    assert_nrc(&one(&mut s, &[0x27, 0x80]), 0x27, 0x12);
}

/// Rank 8 [mem]. A sendKey for a level the server does not configure is a sub-function the server
/// does not support, not a sequence error.
#[test]
fn send_key_for_an_unconfigured_level_is_sub_function_not_supported() {
    let (mut s, _) = server(false);
    assert_nrc(&one(&mut s, &[0x27, 0x04, 0x00]), 0x27, 0x12);
}

/// Rank 8 [mem]. A requestSeed for a level that is already unlocked gets an all-zero seed, not a
/// new one.
#[test]
fn request_seed_for_an_unlocked_level_gets_a_zero_seed() {
    let (mut s, _) = server(false);
    assert_eq!(one(&mut s, &[0x27, 0x01]), [0x67, 0x01, 0xA0]);
    assert_eq!(one(&mut s, &[0x27, 0x02, 0x00]), [0x67, 0x02]);
    assert_eq!(one(&mut s, &[0x27, 0x01]), [0x67, 0x01, 0x00]);
}

/// Rank 2. A service secured in the configuration is refused until its security level is unlocked.
#[test]
fn a_service_secured_in_config_needs_its_security_level() {
    let (mut s, _) = server(true);
    assert_nrc(&one(&mut s, &[0x3E, 0x00]), 0x3E, 0x33);

    one(&mut s, &[0x27, 0x01]);
    assert_eq!(one(&mut s, &[0x27, 0x02, 0x00]), [0x67, 0x02]);
    assert_eq!(one(&mut s, &[0x3E, 0x00]), [0x7E, 0x00]);
}

// endregion: 0x27 SecurityAccess

// region: Exact lengths and sub-functions

/// Rank 6. TesterPresent has one valid sub-function, 0x00. Any other value is refused.
#[test]
fn tester_present_accepts_only_sub_function_zero() {
    let (mut s, _) = server(false);
    assert_nrc(&one(&mut s, &[0x3E, 0x01]), 0x3E, 0x12);
    assert_eq!(one(&mut s, &[0x3E, 0x00]), [0x7E, 0x00]);
}

/// Rank 6, rank 16. The suppress bit on TesterPresent gives no response.
#[test]
fn tester_present_with_suppress_bit_gives_no_response() {
    let (mut s, _) = server(false);
    assert!(send(&mut s, &[0x3E, 0x80]).is_empty());
}

/// Rank 13. These requests carry no data record, so trailing bytes are an incorrect length.
#[test]
fn session_control_reset_and_tester_present_refuse_trailing_bytes() {
    let (mut s, _) = server(false);
    assert_nrc(&one(&mut s, &[0x10, 0x01, 0x00]), 0x10, 0x13);
    assert_nrc(&one(&mut s, &[0x11, 0x01, 0x00]), 0x11, 0x13);
    assert_nrc(&one(&mut s, &[0x3E, 0x00, 0x00]), 0x3E, 0x13);
}

/// Rank 12. A reserved communication control type is refused as subFunctionNotSupported.
#[test]
fn communication_control_refuses_reserved_types() {
    let (mut s, _) = server(false);
    assert_nrc(&one(&mut s, &[0x28, 0x06, 0x01]), 0x28, 0x12);
}

/// Rank 12. Types 0x04 and 0x05 carry a two-byte node identification number.
#[test]
fn communication_control_node_id_types_need_their_two_bytes() {
    let (mut s, _) = server(false);
    assert_nrc(&one(&mut s, &[0x28, 0x04, 0x01]), 0x28, 0x13);
}

/// Rank 11. Routine control sub-functions are 0x01 to 0x03. Others are refused before the handler.
#[test]
fn routine_control_refuses_reserved_sub_functions() {
    let (mut s, _) = server(false);
    assert_nrc(&one(&mut s, &[0x31, 0x04, 0x12, 0x34]), 0x31, 0x12);
    assert_eq!(
        one(&mut s, &[0x31, 0x01, 0x12, 0x34]),
        [0x71, 0x01, 0x12, 0x34, 0x55]
    );
}

/// Rank 10. The positive response echoes inputOutputControlParameter before the status record.
#[test]
fn io_control_echoes_the_control_parameter() {
    let (mut s, _) = server(false);
    assert_eq!(
        one(&mut s, &[0x2F, 0xF1, 0x90, 0x03, 0x01]),
        [0x6F, 0xF1, 0x90, 0x03, 0xCC]
    );
}

/// Issue #12. An IO control on a DID that is not configured is requestOutOfRange, and the handler is
/// not called.
#[test]
fn io_control_refuses_an_unknown_did() {
    let (mut s, log) = server(false);
    assert_nrc(&one(&mut s, &[0x2F, 0xF1, 0xFF, 0x03, 0x01]), 0x2F, 0x31);
    assert!(log.borrow().io_controls.is_empty());
}

/// An IO control on a DID that is not IO-controllable in the active session is
/// requestOutOfRange. The DID's `io_control_in` decides, not `writable_in`.
#[test]
fn io_control_refuses_a_did_not_io_controllable_in_the_session() {
    let (mut s, log) = server(false);
    // 0xF192 is IO-controllable only in session 0x02, and this is session 0x01.
    assert_nrc(&one(&mut s, &[0x2F, 0xF1, 0x92, 0x03, 0x01]), 0x2F, 0x31);
    // 0xF193 is writable in this session, but has no IO-control entry.
    assert_nrc(&one(&mut s, &[0x2F, 0xF1, 0x93, 0x03, 0x01]), 0x2F, 0x31);
    assert!(log.borrow().io_controls.is_empty());
}

/// IO control does not need the DID to be writable.
#[test]
fn io_control_does_not_need_a_writable_did() {
    let (mut s, log) = server(false);
    assert_eq!(
        one(&mut s, &[0x2F, 0xF1, 0x94, 0x03, 0x01]),
        [0x6F, 0xF1, 0x94, 0x03, 0xCC]
    );
    assert_eq!(log.borrow().io_controls, vec![0xF194]);
}

/// Issue #12. An IO control on a secured DID is securityAccessDenied until the level is unlocked.
#[test]
fn io_control_refuses_a_secured_did_until_unlocked() {
    let (mut s, log) = server(false);
    assert_nrc(&one(&mut s, &[0x2F, 0xF1, 0x91, 0x03, 0x01]), 0x2F, 0x33);
    assert!(log.borrow().io_controls.is_empty());

    one(&mut s, &[0x27, 0x01]);
    assert_eq!(one(&mut s, &[0x27, 0x02, 0x00]), [0x67, 0x02]);
    assert_eq!(
        one(&mut s, &[0x2F, 0xF1, 0x91, 0x03, 0x01]),
        [0x6F, 0xF1, 0x91, 0x03, 0xCC]
    );
    assert_eq!(log.borrow().io_controls, vec![0xF191]);
}

/// Rank 9. A reserved report type is refused as subFunctionNotSupported, not as an incorrect
/// length. A known report type with its parameter missing is still a length error.
#[test]
fn unsupported_dtc_report_type_is_sub_function_not_supported() {
    let (mut s, _) = server(false);
    // 0x1B is reserved. 0x0F is a known report type and is missing its status mask.
    assert_nrc(&one(&mut s, &[0x19, 0x1B]), 0x19, 0x12);
    assert_nrc(&one(&mut s, &[0x19, 0x0F]), 0x19, 0x13);
    assert_nrc(&one(&mut s, &[0x19, 0x02]), 0x19, 0x13);
}

/// Rank 7. A declared path length longer than the request is an incorrect length, not an empty path.
#[test]
fn file_transfer_path_longer_than_the_request_is_a_length_error() {
    let (mut s, _) = server(false);
    assert_nrc(&one(&mut s, &[0x38, 0x01, 0x00, 0x05, 0xAB]), 0x38, 0x13);
}

// endregion: Exact lengths and sub-functions

// region: 0x2A ReadDataByPeriodicIdentifier

/// Rank 3. The suppress bit on the transmission mode is honoured, and the mode is masked, so 0x81
/// is mode 0x01 with no response.
#[test]
fn periodic_mode_suppress_bit_is_masked_and_honoured() {
    let (mut s, _) = server(false);
    assert!(send(&mut s, &[0x2A, 0x81, 0x90]).is_empty());
}

/// Rank 3. A subscribe with no identifiers is an incorrect length, not a positive response.
#[test]
fn periodic_subscribe_without_identifiers_is_a_length_error() {
    let (mut s, _) = server(false);
    assert_nrc(&one(&mut s, &[0x2A, 0x01]), 0x2A, 0x13);
}

/// Rank 3. A request with one unsupported identifier subscribes to none of its identifiers.
#[test]
fn a_refused_periodic_request_subscribes_to_nothing() {
    let (mut s, _) = server(false);
    assert_nrc(&one(&mut s, &[0x2A, 0x01, 0x90, 0x91]), 0x2A, 0x31);

    let later = Instant::ZERO + Duration::from_millis(10_000);
    s.tick(later).expect("tick");
    assert!(
        drain(&mut s).is_empty(),
        "no periodic data for the refused request"
    );
}

/// Issue #12. A DID that is not configured as periodic cannot be scheduled, even when the session
/// can read it. The request is refused with requestOutOfRange.
#[test]
fn periodic_refuses_a_did_not_configured_as_periodic() {
    let (mut s, _) = server(false);
    assert_nrc(&one(&mut s, &[0x2A, 0x01, 0x92]), 0x2A, 0x31);
}

/// Issue #12. A periodic DID with a security level is securityAccessDenied until the level is
/// unlocked. Once unlocked, the same request is accepted.
#[test]
fn periodic_refuses_a_secured_did_until_unlocked() {
    let (mut s, _) = server(false);
    assert_nrc(&one(&mut s, &[0x2A, 0x01, 0x93]), 0x2A, 0x33);

    one(&mut s, &[0x27, 0x01]);
    assert_eq!(one(&mut s, &[0x27, 0x02, 0x00]), [0x67, 0x02]);
    assert_eq!(one(&mut s, &[0x2A, 0x01, 0x93]), [0x6A, 0x01]);
}

// endregion: 0x2A ReadDataByPeriodicIdentifier

// region: 0x34, 0x36, 0x37 transfer state

/// Rank 5. The address length is the low nibble and the size length the high nibble, as the typed
/// codec reads them.
#[test]
fn request_download_reads_the_length_nibbles_as_the_codec_does() {
    let (mut s, log) = server(false);
    assert_eq!(one(&mut s, &DOWNLOAD), [0x74, 0x20, 0x08]);
    assert_eq!(
        log.borrow().downloads,
        vec![(0x00, 0x00, vec![0x10, 0x00], vec![0x01])]
    );
}

/// Rank 5. The dataFormatIdentifier splits into compression (high nibble) and encryption (low
/// nibble).
#[test]
fn request_download_splits_the_data_format_nibbles() {
    let (mut s, log) = server(false);
    one(&mut s, &[0x34, 0x52, 0x12, 0x10, 0x00, 0x01]);
    let (compression, encryption, _, _) = log.borrow().downloads[0].clone();
    assert_eq!((compression, encryption), (0x05, 0x02));
}

/// Rank 5. Trailing bytes after the size are an incorrect length, and the handler is not called.
#[test]
fn request_download_refuses_trailing_bytes() {
    let (mut s, log) = server(false);
    assert_nrc(
        &one(&mut s, &[0x34, 0x00, 0x12, 0x10, 0x00, 0x01, 0xFF]),
        0x34,
        0x13,
    );
    assert!(log.borrow().downloads.is_empty());
}

/// Issue #13. A zero length nibble leaves the address or the size empty. ISO 14229-1 refuses that
/// as requestOutOfRange, and the handler is not called.
#[test]
fn request_download_refuses_a_zero_length_nibble() {
    let (mut s, log) = server(false);
    // 0x40: address length 0, size length 4.
    assert_nrc(
        &one(&mut s, &[0x34, 0x00, 0x40, 0x00, 0x00, 0x10, 0x00]),
        0x34,
        0x31,
    );
    // 0x04: address length 4, size length 0.
    assert_nrc(
        &one(&mut s, &[0x34, 0x00, 0x04, 0x12, 0x34, 0x56, 0x78]),
        0x34,
        0x31,
    );
    assert!(log.borrow().downloads.is_empty());
}

/// Rank 4. TransferData with no download in progress is requestSequenceError, and the handler is
/// not called.
#[test]
fn transfer_data_without_a_download_is_a_sequence_error() {
    let (mut s, log) = server(false);
    assert_nrc(&one(&mut s, &[0x36, 0x01, 0xAA]), 0x36, 0x24);
    assert!(log.borrow().blocks.is_empty());
}

/// Rank 4. RequestTransferExit with no download in progress is requestSequenceError.
#[test]
fn transfer_exit_without_a_download_is_a_sequence_error() {
    let (mut s, log) = server(false);
    assert_nrc(&one(&mut s, &[0x37]), 0x37, 0x24);
    assert_eq!(log.borrow().exits, 0);
}

/// Rank 4. Blocks must carry the next counter, starting at 0x01. A repeated or skipped counter is
/// wrongBlockSequenceCounter, and the handler is not called for it. After the exit, a block is a
/// sequence error again.
#[test]
fn transfer_blocks_must_carry_the_next_counter() {
    let (mut s, log) = server(false);
    one(&mut s, &DOWNLOAD);

    assert_eq!(one(&mut s, &[0x36, 0x01, 0xAA]), [0x76, 0x01]);
    assert_nrc(&one(&mut s, &[0x36, 0x01, 0xAA]), 0x36, 0x73);
    assert_nrc(&one(&mut s, &[0x36, 0x03, 0xAA]), 0x36, 0x73);
    assert_eq!(one(&mut s, &[0x36, 0x02, 0xAA]), [0x76, 0x02]);
    assert_eq!(one(&mut s, &[0x37]), [0x77]);
    assert_nrc(&one(&mut s, &[0x36, 0x03, 0xAA]), 0x36, 0x24);

    assert_eq!(log.borrow().blocks, vec![0x01, 0x02]);
    assert_eq!(log.borrow().exits, 1);
}

/// Rank 4. The block counter rolls over from 0xFF to 0x00.
#[test]
fn block_counter_rolls_over_from_ff_to_00() {
    let (mut s, _) = server(false);
    one(&mut s, &DOWNLOAD);
    for counter in 0x01..=0xFFu8 {
        assert_eq!(one(&mut s, &[0x36, counter, 0xAA]), [0x76, counter]);
    }
    assert_eq!(one(&mut s, &[0x36, 0x00, 0xAA]), [0x76, 0x00]);
}

/// Rank 4. A session change ends the download, so a block after it is a sequence error.
#[test]
fn a_session_change_ends_the_download() {
    let (mut s, _) = server(false);
    one(&mut s, &DOWNLOAD);
    assert_eq!(one(&mut s, &[0x10, 0x02])[0], 0x50);
    assert_nrc(&one(&mut s, &[0x36, 0x01, 0xAA]), 0x36, 0x24);
}

// endregion: 0x34, 0x36, 0x37 transfer state
