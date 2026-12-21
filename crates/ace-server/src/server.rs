// region: Imports

use ace_core::clock::{Duration, Instant};
use ace_core::io::{InboundFrame, NodeAddress};
use ace_core::storage::CapacityError;
use ace_core::{AddressMode, FrameRead, Vec};
use ace_proto::uds::UdsFrame;
use ace_uds::automotive_diag::uds::{
    AuthenticationSubFunction, CommunicationLevel, DataDefinitionType, DtcSettingType,
    LinkControlType, NEGATIVE_RESPONSE_SID, POSITIVE_RESPONSE_SID_OFFSET, RoutineControlType,
    TransmissionMode, UdsSessionType,
};
use ace_uds::automotive_diag::uds2020::{
    NegativeResponseCode as Nrc, ResponseOnEventType, UdsServiceRequest,
};
use ace_uds::constants::{SUB_FUNCTION_VALUE_MASK, SUPPRESS_POSITIVE_RESPONSE_MASK};
use ace_uds::ext::UdsFrameExt;
use ace_uds::message::{
    ReadDtcInformationRequest, ReadMemoryByAddressRequest, RequestDownloadRequest,
    RequestUploadRequest, ResponseOnEventRequest, SecuredDataTransmissionRequest,
    ServiceIdentifier, VerifyModeTransitionWithFixedParameterRequest,
    VerifyModeTransitionWithSpecificParameterRequest, WriteMemoryByAddressRequest,
};
use ace_uds::{UdsError, ValidationError};

use crate::config::{ServerConfig, SessionConfig, periodic};
use crate::handler::ServerHandler;
use crate::nrc::NrcError;
use crate::security_provider::SecurityProvider;

// endregion: Imports

/// The default diagnostic session (`defaultSession`), ISO 14229-1 Table 25.
const DEFAULT_SESSION: u8 = UdsSessionType::Default.to_repr();

// region: ServerError

#[derive(Debug)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ServerError<E: NrcError> {
    Handler(E),

    /// A pending request was completed when none was outstanding.
    ///
    /// Reported rather than ignored: a caller answering a request the server is not waiting
    /// on has lost track of its own work, and silently dropping the response would leave the
    /// real request to expire instead.
    NoPendingRequest,

    Codec(ace_uds::error::UdsError),
    OutboxFull,

    /// A response did not fit its frame buffer on a path with no request to answer.
    ///
    /// Request/response paths report this condition to the tester as NRC 0x14
    /// instead. This variant is for unsolicited transmissions - periodic data -
    /// where there is no NRC channel, so the only honest option is to tell the
    /// caller rather than send a malformed frame.
    ResponseTooLong,
}

// endregion: ServerError

// region: PendingRequest

/// A request answered with `0x78` and awaiting its final response.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
struct PendingRequest {
    /// Who to answer. Kept because the final response must reach the original requester
    /// even though no frame is in hand when it is produced.
    dst: NodeAddress,

    /// The SID being answered, so the final response carries the right one.
    sid: u8,

    /// When another `0x78` is due if the work has still not finished.
    deadline: Instant,

    /// The state change to commit if this request completes successfully, set by a step the
    /// handler answered with `0x78`. `None` for requests that change no state. A failure leaves
    /// the state as it was.
    on_success: Option<PendingEffect>,
}

/// A state change that waits for a deferred request to finish.
#[derive(Debug, Clone, Copy)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
enum PendingEffect {
    /// The transfer block counter to move to (`None` closes the transfer).
    Transfer(Option<u8>),
    /// The DTC setting state to move to.
    DtcSetting(bool),
}

// endregion: PendingRequest

// region: SessionState

#[derive(Debug, Clone)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
struct SessionState {
    session_type: u8,
    last_rx: Instant,
    security_level: u8,
    /// ControlDTCSetting (0x85) state. `true` means DTC setting is on, which is the power-on
    /// state and the state the server returns to whenever the session returns to default.
    dtc_setting_on: bool,
}

impl SessionState {
    fn new() -> Self {
        Self {
            session_type: DEFAULT_SESSION,
            last_rx: Instant::ZERO,
            security_level: 0,
            dtc_setting_on: true,
        }
    }
}

// endregion: SessionState

// region: SecurityState

/// Per-level security bookkeeping.
///
/// Both tables are sized by `MAX_SECURITY_LEVELS`, the same bound the consumer
/// already gives `ServerConfig`. They were previously fixed at 8 regardless, so a
/// consumer who correctly declared more levels than that got a server whose runtime
/// state could not track them all - ISO 14229-1 permits far more than 8. Because
/// `ServerConfig::security_levels` is itself bounded by `MAX_SECURITY_LEVELS`, these
/// can now always hold an entry for every level the consumer configured.
#[derive(Clone)]
struct SecurityState<const MAX_SEED: usize, const MAX_SECURITY_LEVELS: usize> {
    pending_seed: Vec<u8, MAX_SEED>,
    pending_level: u8,
    failed_attempts: Vec<(u8, u8), MAX_SECURITY_LEVELS>,
    lockout_until: Vec<(u8, Instant), MAX_SECURITY_LEVELS>,
}

// Written by hand, not derived, so a log line never carries the seed. A seed in a log lets
// anyone who reads the log answer the challenge.
impl<const MAX_SEED: usize, const MAX_SECURITY_LEVELS: usize> core::fmt::Debug
    for SecurityState<MAX_SEED, MAX_SECURITY_LEVELS>
{
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SecurityState")
            .field("pending_seed", &format_args!("<redacted>"))
            .field("pending_level", &self.pending_level)
            .field("failed_attempts", &self.failed_attempts)
            .field("lockout_until", &self.lockout_until)
            .finish()
    }
}

#[cfg(feature = "defmt")]
impl<const MAX_SEED: usize, const MAX_SECURITY_LEVELS: usize> defmt::Format
    for SecurityState<MAX_SEED, MAX_SECURITY_LEVELS>
{
    fn format(&self, f: defmt::Formatter) {
        defmt::write!(
            f,
            "SecurityState {{ pending_seed: <redacted>, pending_level: {}, locked_levels: {} }}",
            self.pending_level,
            self.lockout_until.len()
        );
    }
}

impl<const MAX_SEED: usize, const MAX_SECURITY_LEVELS: usize>
    SecurityState<MAX_SEED, MAX_SECURITY_LEVELS>
{
    fn new() -> Self {
        Self {
            pending_seed: Vec::new(),
            pending_level: 0,
            failed_attempts: Vec::new(),
            lockout_until: Vec::new(),
        }
    }

    fn is_locked(&self, level: u8, now: Instant) -> bool {
        self.lockout_until
            .iter()
            .find(|(l, _)| *l == level)
            .map(|(_, until)| now < *until)
            .unwrap_or(false)
    }

    fn failed_count(&self, level: u8) -> u8 {
        self.failed_attempts
            .iter()
            .find(|(l, _)| *l == level)
            .map(|(_, c)| *c)
            .unwrap_or(0)
    }

    /// Records a failed attempt for `level`.
    ///
    /// Fallible on purpose. `failed_count` returns 0 for a level it is not tracking,
    /// so an unrecorded failure means the attempt limit never trips and the level
    /// accepts unlimited key guesses. The caller must treat `Err` as a denial.
    fn increment_failed(&mut self, level: u8) -> Result<(), CapacityError> {
        if let Some(e) = self.failed_attempts.iter_mut().find(|(l, _)| *l == level) {
            e.1 = e.1.saturating_add(1);
            Ok(())
        } else {
            self.failed_attempts
                .push((level, 1))
                .map_err(|_| CapacityError)
        }
    }

    fn reset_failed(&mut self, level: u8) {
        if let Some(e) = self.failed_attempts.iter_mut().find(|(l, _)| *l == level) {
            e.1 = 0;
        }
    }

    /// Records a lockout for `level` until `until`.
    ///
    /// Fallible on purpose. `is_locked` returns false for a level it is not tracking,
    /// so an unrecorded lockout is never enforced. The caller must treat `Err` as a
    /// denial rather than proceeding as though the lockout were in place.
    fn set_lockout(&mut self, level: u8, until: Instant) -> Result<(), CapacityError> {
        if let Some(e) = self.lockout_until.iter_mut().find(|(l, _)| *l == level) {
            e.1 = until;
            Ok(())
        } else {
            self.lockout_until
                .push((level, until))
                .map_err(|_| CapacityError)
        }
    }

    fn clear_pending(&mut self) {
        self.pending_seed.clear();
        self.pending_level = 0;
    }
}

// endregion: SecurityState

// region: PeriodicEntry / PeriodicState

#[derive(Debug, Clone)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
struct PeriodicEntry {
    did: u16,
    interval: Duration,
    next_tx: Instant,
    client: NodeAddress,
}

#[derive(Debug)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
struct PeriodicState<const MAX_PERIODIC: usize> {
    entries: Vec<PeriodicEntry, MAX_PERIODIC>,
}

impl<const MAX_PERIODIC: usize> PeriodicState<MAX_PERIODIC> {
    fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    fn register(
        &mut self,
        did: u16,
        interval: Duration,
        client: NodeAddress,
        now: Instant,
    ) -> Result<(), CapacityError> {
        if let Some(e) = self
            .entries
            .iter_mut()
            .find(|e| e.did == did && e.client == client)
        {
            e.interval = interval;
            e.next_tx = now + interval;
            return Ok(());
        }

        // Reported rather than dropped: silently failing to register leaves the client
        // with a positive response and no periodic data ever arriving. ISO 14229-1
        // expects a negative response when the server cannot accept the subscription.
        self.entries
            .push(PeriodicEntry {
                did,
                interval,
                next_tx: now + interval,
                client,
            })
            .map_err(|_| CapacityError)
    }

    fn cancel(&mut self, did: u16, client: &NodeAddress) {
        self.entries
            .retain(|e| !(e.did == did && &e.client == client));
    }

    /// Collects entries whose next transmission is due into `out`.
    ///
    /// Infallible by construction: `out` and `self.entries` share the `MAX_PERIODIC`
    /// bound and the result is a subset of `entries`, so a caller passing an empty
    /// `out` cannot overflow it. The pushes below rely on that.
    fn collect_due(&self, now: Instant, out: &mut Vec<(u16, NodeAddress), MAX_PERIODIC>) {
        debug_assert!(out.is_empty(), "collect_due expects an empty output buffer");
        for e in self.entries.iter().filter(|e| now >= e.next_tx) {
            let _ = out.push((e.did, e.client.clone()));
        }
    }

    fn advance(&mut self, did: u16, client: &NodeAddress, now: Instant) {
        if let Some(e) = self
            .entries
            .iter_mut()
            .find(|e| e.did == did && &e.client == client)
        {
            e.next_tx = now + e.interval;
        }
    }
}

// endregion: PeriodicEntry / PeriodicState

// region: UdsServer

/// Stateful UDS ECU server state machine.
///
/// Receives raw UDS frames via `handle`, uses [`UdsFrameExt`] for
/// protocol-level decisions (SID dispatch, suppress bit, sub-function),
/// and decodes typed messages only where structured field access is needed.
///
/// All timing is driven by `tick` - no blocking, no hardware timers,
/// no OS calls. Suitable for direct use as a `SimNode` in `ace-sim`.
#[derive(Debug)]
pub struct UdsServer<
    const MAX_FRAME: usize,
    const MAX_OUTBOX: usize,
    const MAX_SESSIONS: usize,
    const MAX_SERVICES: usize,
    const MAX_DIDS: usize,
    const MAX_SECURITY_LEVELS: usize,
    const DEFAULT_S3: u64,
    const DEFAULT_RESPONSE_TIMEOUT: u64,
    const DEFAULT_RESPONSE_PENDING_TIMEOUT: u64,
    const DEFAULT_LOCKOUT: u64,
    const DEFAULT_MAX_SECURITY_ATTEMPTS: u8,
    const MAX_SEED: usize,
    const MAX_PERIODIC: usize,
    H,
    S,
> where
    H: ServerHandler,
    S: SecurityProvider,
{
    config: ServerConfig<MAX_SESSIONS, MAX_SERVICES, MAX_DIDS, MAX_SECURITY_LEVELS>,
    handler: H,
    security_provider: S,
    address: NodeAddress,
    session: SessionState,
    security: SecurityState<MAX_SEED, MAX_SECURITY_LEVELS>,
    periodic: PeriodicState<MAX_PERIODIC>,

    /// The block sequence counter the next TransferData must carry, while a download is open.
    ///
    /// `None` when no RequestDownload is in progress. An accepted RequestDownload sets it to 0x01,
    /// each accepted TransferData advances it (0xFF rolls over to 0x00), and RequestTransferExit,
    /// a session change, an ECU reset or an S3 timeout clears it.
    transfer: Option<u8>,

    /// The reset type of an accepted EcuReset (0x11) that the application has not yet performed.
    ///
    /// Set after the hook accepts and the positive response is queued. Read with
    /// [`Self::take_pending_reset`], which the application calls after it drains the outbox.
    pending_reset: Option<u8>,

    /// The request this server has answered with `0x78` and not yet finished.
    ///
    /// ISO 14229-1 makes the final response mandatory once `0x78` has been sent, so this is
    /// state rather than a predicate: the obligation outlives the request that created it and
    /// cannot be recomputed from a later frame.
    pending: Option<PendingRequest>,

    /// How the request currently being handled was addressed.
    ///
    /// Per-request and transient: set at the top of [`Self::handle`] and read by
    /// [`Self::nrc_raw`] to decide whether ISO 14229-1's functional suppression
    /// applies. Defaults to `Physical` so any path that emits an NRC outside a
    /// `handle` call answers rather than falling silent.
    inbound: AddressMode,
    outbox: Vec<(NodeAddress, Vec<u8, MAX_FRAME>), MAX_OUTBOX>,

    /// How long before the response-pending timeout runs out a repeated `0x78` is sent. `None`
    /// uses the default (a tenth of the timeout, at most 500 ms). See
    /// [`Self::with_response_pending_margin`].
    pending_margin: Option<Duration>,
}

// Written by hand, not derived. The derive would need `H: Format` and `S: Format`, which every
// application would then have to implement, and it would print the security state. This prints
// the session and the transfer state only, and SecurityState redacts the seed.
#[cfg(feature = "defmt")]
impl<
    const MAX_FRAME: usize,
    const MAX_OUTBOX: usize,
    const MAX_SESSIONS: usize,
    const MAX_SERVICES: usize,
    const MAX_DIDS: usize,
    const MAX_SECURITY_LEVELS: usize,
    const DEFAULT_S3: u64,
    const DEFAULT_RESPONSE_TIMEOUT: u64,
    const DEFAULT_RESPONSE_PENDING_TIMEOUT: u64,
    const DEFAULT_LOCKOUT: u64,
    const DEFAULT_MAX_SECURITY_ATTEMPTS: u8,
    const MAX_SEED: usize,
    const MAX_PERIODIC: usize,
    H,
    S,
> defmt::Format
    for UdsServer<
        MAX_FRAME,
        MAX_OUTBOX,
        MAX_SESSIONS,
        MAX_SERVICES,
        MAX_DIDS,
        MAX_SECURITY_LEVELS,
        DEFAULT_S3,
        DEFAULT_RESPONSE_TIMEOUT,
        DEFAULT_RESPONSE_PENDING_TIMEOUT,
        DEFAULT_LOCKOUT,
        DEFAULT_MAX_SECURITY_ATTEMPTS,
        MAX_SEED,
        MAX_PERIODIC,
        H,
        S,
    >
where
    H: ServerHandler,
    S: SecurityProvider,
{
    fn format(&self, f: defmt::Formatter) {
        defmt::write!(
            f,
            "UdsServer {{ address: {}, session: {}, security: {}, transfer: {}, pending: {} }}",
            self.address,
            self.session,
            self.security,
            self.transfer,
            self.pending.is_some()
        );
    }
}

impl<
    const MAX_FRAME: usize,
    const MAX_OUTBOX: usize,
    const MAX_SESSIONS: usize,
    const MAX_SERVICES: usize,
    const MAX_DIDS: usize,
    const MAX_SECURITY_LEVELS: usize,
    const DEFAULT_S3: u64,
    const DEFAULT_RESPONSE_TIMEOUT: u64,
    const DEFAULT_RESPONSE_PENDING_TIMEOUT: u64,
    const DEFAULT_LOCKOUT: u64,
    const DEFAULT_MAX_SECURITY_ATTEMPTS: u8,
    const MAX_SEED: usize,
    const MAX_PERIODIC: usize,
    H,
    S,
>
    UdsServer<
        MAX_FRAME,
        MAX_OUTBOX,
        MAX_SESSIONS,
        MAX_SERVICES,
        MAX_DIDS,
        MAX_SECURITY_LEVELS,
        DEFAULT_S3,
        DEFAULT_RESPONSE_TIMEOUT,
        DEFAULT_RESPONSE_PENDING_TIMEOUT,
        DEFAULT_LOCKOUT,
        DEFAULT_MAX_SECURITY_ATTEMPTS,
        MAX_SEED,
        MAX_PERIODIC,
        H,
        S,
    >
where
    H: ServerHandler,
    S: SecurityProvider,
{
    pub fn new(
        config: ServerConfig<MAX_SESSIONS, MAX_SERVICES, MAX_DIDS, MAX_SECURITY_LEVELS>,
        handler: H,
        security_provider: S,
        address: NodeAddress,
    ) -> Self {
        // A default session missing from the configuration would refuse every service.
        debug_assert!(
            config.default_session == 0x01 || config.find_session(config.default_session).is_some(),
            "the default session must be configured"
        );
        let mut session = SessionState::new();
        session.session_type = config.default_session;
        Self {
            config,
            handler,
            security_provider,
            address,
            session,
            security: SecurityState::new(),
            periodic: PeriodicState::new(),
            transfer: None,
            pending_reset: None,
            pending: None,
            inbound: AddressMode::Physical,
            outbox: Vec::new(),
            pending_margin: None,
        }
    }

    /// Sets how long before the response-pending timeout runs out the server repeats `0x78` for
    /// a request still in progress.
    ///
    /// The response-pending timeout (ISO 14229-1 P2*Server_max) is how long the client waits
    /// for the final response after a `0x78`; the client restarts it when a `0x78` *arrives*. A
    /// repeat sent at the moment the timeout expires on the server reaches the client after
    /// transport latency and the application's tick period, i.e. after the client may already
    /// have given up. The repeat is therefore sent `margin` early.
    ///
    /// The margin is limited to half of the active session's response-pending timeout, so the
    /// server never sends more than about two `0x78` per timeout period. The default, used when
    /// this is not called, is a tenth of the timeout, at most 500 ms. `Duration::ZERO` repeats
    /// exactly when the timeout expires, which was the behaviour before this setting existed.
    pub fn with_response_pending_margin(mut self, margin: Duration) -> Self {
        self.pending_margin = Some(margin);
        self
    }

    // region: SimNode surface

    pub fn address(&self) -> &NodeAddress {
        &self.address
    }
    /// The UDS logical address this server answers on.
    pub fn physical_address(&self) -> u16 {
        self.config.physical_address
    }

    /// The UDS functional (broadcast) address this server listens on.
    ///
    /// A transport uses this to translate its own broadcast identifier - CAN ID 0x7DF
    /// conventionally - into the UDS address space before delivery, so this server
    /// never has to know what a CAN ID is.
    pub fn functional_address(&self) -> u16 {
        self.config.functional_address
    }

    /// The application handler.
    ///
    /// For state the application keeps in its handler and also needs outside a request, for
    /// example to finish a pending request.
    pub fn handler(&self) -> &H {
        &self.handler
    }

    /// The application handler, mutably (see [`Self::handler`]).
    pub fn handler_mut(&mut self) -> &mut H {
        &mut self.handler
    }

    pub fn session_type(&self) -> u8 {
        self.session.session_type
    }
    pub fn security_level(&self) -> u8 {
        self.session.security_level
    }

    /// Whether DTC setting is on (`ControlDTCSetting` 0x85).
    ///
    /// On at power-on, and switched back on when the session returns to default, on an
    /// S3 timeout and on an ECU reset. The application should stop recording new DTCs while
    /// this is `false`.
    pub fn dtc_setting_enabled(&self) -> bool {
        self.session.dtc_setting_on
    }

    /// Receives a raw UDS frame from `src`.
    ///
    /// Wraps the bytes in a [`UdsFrame`] and uses [`UdsFrameExt`] for
    /// protocol-level decisions before dispatching to service handlers.
    /// Typed message decode via `to_message()` is deferred to individual
    /// handlers that need structured field access.
    pub fn handle(
        &mut self,
        frame: &InboundFrame<'_>,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        match self.dispatch_inbound(frame, now) {
            Err(ServerError::Handler(error)) => {
                // A handler's error *is* a negative response code - that is what the
                // `NrcError` bound on `ServerHandler::Error` means. Every one of them used
                // to escape to the caller instead, so a handler refusing a request produced
                // no answer at all: the client waited out P2 for a response the server had
                // already decided not to send, and whatever drove the server saw a Rust
                // error it could do nothing useful with.
                //
                // Routing them through `nrc` is also what makes `response_pending`
                // reachable, since that is where `0x78` is recognised.
                let request_sid = frame.data.first().copied().unwrap_or(0);
                let requester = frame.src.clone();

                self.nrc(&requester, request_sid, error, now)
            }
            other => other,
        }
    }

    fn dispatch_inbound(
        &mut self,
        frame: &InboundFrame<'_>,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let src = &frame.src;
        let data = frame.data;

        // Ownership filter. `dst` is a UDS logical address: the transport has already
        // mapped its own addressing onto this space, so a CAN node compares logical
        // addresses here and never sees a CAN ID.
        //
        // A frame addressed to neither of this server's addresses is not ours. Staying
        // silent is the whole point - before this existed the filtering lived in
        // whatever drove the node, so a real ECU inherited none of it.
        self.inbound = if frame.dst.0 == u32::from(self.config.physical_address) {
            AddressMode::Physical
        } else if frame.dst.0 == u32::from(self.config.functional_address) {
            AddressMode::Functional
        } else {
            return Ok(());
        };

        self.session.last_rx = now;

        // UDS allows one request at a time on a physical connection. Accepting a second
        // while a response is still pending would leave two requests competing for one
        // pending slot, and the first - already promised an answer - would never get one.
        //
        // The refusal goes to the requester (`src`). It used to go to `frame.dst`, the server's
        // own physical or functional address, so the tester never saw it. `nrc_raw` applies the
        // functional suppression rule like every other refusal; busyRepeatRequest is not one of
        // the suppressed codes, so a functional request is answered too.
        //
        // A TesterPresent with the suppress bit (`3E 80`) is the exception: testers keep sending it,
        // usually functionally, to hold the session while a long request runs. It only refreshes
        // the session timer (done above) and gets no answer, as it would without a pending request.
        if self.pending.is_some() {
            if data == [0x3E, 0x80] {
                return Ok(());
            }
            let sid = data.first().copied().unwrap_or(0);
            return self.nrc_raw(src, sid, H::Error::busy_repeat_request().into(), now);
        }

        let frame = UdsFrame::from_slice(data);

        // Validate frame has at minimum a SID byte
        if let Err(e) = frame.validate() {
            // A request too short to hold its sub-function byte is a length error, and the
            // tester has to be told: returning the codec error to the caller left it waiting
            // out P2 for an answer that was never going to come. A SID the server does not
            // offer is still `serviceNotSupported`, ahead of any length complaint.
            if let UdsError::Validation(ValidationError::InvalidLength { actual, .. }) = &e
                && *actual > 0
            {
                let sid_byte = data[0];
                let nrc = match self.guard_service(sid_byte) {
                    Err(nrc) => nrc,
                    Ok(()) => H::Error::incorrect_message_length_or_invalid_format().into(),
                };
                return self.nrc_raw(src, sid_byte, nrc, now);
            }
            return Err(ServerError::Codec(e));
        }

        let sid = match frame.service_identifier() {
            Some(s) => s,
            None => return self.nrc_raw(src, 0x00, H::Error::service_not_supported().into(), now),
        };

        // Guard: service must be supported in the active session
        let sid_byte = sid.discriminant();
        if let Err(nrc) = self.guard_service(sid_byte) {
            return self.nrc_raw(src, sid_byte, nrc, now);
        }

        // Suppress bit - extracted here at the frame level before any
        // typed decode. Each handler receives this as a plain bool.
        let suppressed = frame.is_suppressed();

        match sid {
            ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::TesterPresent) => {
                self.on_tester_present(src, &frame, suppressed, now)
            }

            ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::DiagnosticSessionControl) => {
                self.on_session_control(src, &frame, suppressed, now)
            }

            ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::EcuReset) => {
                self.on_ecu_reset(src, &frame, suppressed, now)
            }

            ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::SecurityAccess) => {
                self.on_security_access(src, &frame, suppressed, now)
            }

            ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::ReadDataByIdentifier) => {
                self.on_read_did(src, &frame, suppressed, now)
            }

            ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::WriteDataByIdentifier) => {
                self.on_write_did(src, &frame, suppressed, now)
            }

            ServiceIdentifier::UdsServiceRequest(
                UdsServiceRequest::ReadDataByPeriodicIdentifier,
            ) => self.on_periodic_did(src, &frame, suppressed, now),

            ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::RoutineControl) => {
                self.on_routine_control(src, &frame, suppressed, now)
            }

            ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::CommunicationControl) => {
                self.on_communication_control(src, &frame, suppressed, now)
            }

            ServiceIdentifier::UdsServiceRequest(
                UdsServiceRequest::InputOutputControlByIdentifier,
            ) => self.on_io_control(src, &frame, suppressed, now),

            ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::RequestDownload) => {
                self.on_request_download(src, &frame, suppressed, now)
            }

            ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::TransferData) => {
                self.on_transfer_data(src, &frame, suppressed, now)
            }

            ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::RequestTransferExit) => {
                self.on_transfer_exit(src, &frame, suppressed, now)
            }

            ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::RequestFileTransfer) => {
                self.on_file_transfer(src, &frame, suppressed, now)
            }

            ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::ClearDiagnosticInformation) => {
                self.on_clear_dtc(src, &frame, now)
            }

            ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::ReadDtcInformation) => {
                self.on_read_dtc_information(src, &frame, suppressed, now)
            }

            ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::ControlDtcSetting) => {
                self.on_control_dtc_setting(src, &frame, suppressed, now)
            }

            ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::ReadMemoryByAddress) => {
                self.on_read_memory_by_address(src, &frame, now)
            }

            ServiceIdentifier::UdsServiceRequest(
                UdsServiceRequest::ReadScalingDataByIdentifier,
            ) => self.on_read_scaling_data(src, &frame, now),

            ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::Authentication) => {
                self.on_authentication(src, &frame, suppressed, now)
            }

            ServiceIdentifier::UdsServiceRequest(
                UdsServiceRequest::DynamicallyDefineDataIdentifier,
            ) => self.on_dynamically_define_data_identifier(src, &frame, suppressed, now),

            ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::RequestUpload) => {
                self.on_request_upload(src, &frame, now)
            }

            ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::WriteMemoryByAddress) => {
                self.on_write_memory_by_address(src, &frame, now)
            }

            ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::SecuredDataTransmission) => {
                self.on_secured_data_transmission(src, &frame, now)
            }

            ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::ResponseOnEvent) => {
                self.on_response_on_event(src, &frame, suppressed, now)
            }

            ServiceIdentifier::UdsServiceRequest(UdsServiceRequest::LinkControl) => {
                self.on_link_control(src, &frame, suppressed, now)
            }

            _ => self.nrc_raw(src, sid_byte, H::Error::service_not_supported().into(), now),
        }
    }

    /// Advances internal timers - S3 watchdog and periodic DID scheduling.
    pub fn tick(&mut self, now: Instant) -> Result<(), ServerError<H::Error>> {
        self.check_s3(now);
        self.check_security_timeout(now);
        self.refresh_pending(now)?;
        self.dispatch_periodic(now)
    }

    /// Re-sends `0x78` shortly before the response-pending timeout for a pending request runs
    /// out (see [`Self::with_response_pending_margin`]).
    ///
    /// ISO 14229-1 permits repeated response-pending messages, each restarting the timeout. Without
    /// this the client's extended deadline would expire while the server was still working,
    /// and the client would declare a timeout on a request the server fully intends to
    /// answer - the exact confusion `0x78` exists to prevent.
    fn refresh_pending(&mut self, now: Instant) -> Result<(), ServerError<H::Error>> {
        let margin = self.pending_margin();
        let Some(pending) = self.pending.as_ref() else {
            return Ok(());
        };

        // Sent `margin` early, so it reaches the client before its timeout runs out.
        if now < pending.deadline - margin {
            return Ok(());
        }

        let dst = pending.dst.clone();
        let sid = pending.sid;
        let next_deadline = now + self.pending_timeout();

        if let Some(pending) = self.pending.as_mut() {
            pending.deadline = next_deadline;
        }

        self.nrc_raw_unconditional(&dst, sid, H::Error::response_pending().into(), now)
    }

    /// Takes the reset the server accepted, if any.
    ///
    /// EcuReset (0x11) is two-phase because the server is sans-IO. The `ecu_reset` hook only
    /// accepts or refuses. When it accepts, the server queues the positive response (unless the
    /// request suppressed it) and records the reset type here. The application must:
    ///
    /// 1. call [`Self::drain_outbox`] and send the frames,
    /// 2. call this method, and
    /// 3. reset the device if it returns `Some(reset_type)`.
    ///
    /// Resetting before step 1 loses the positive response. The reset type is the sub-function
    /// without the suppress bit. A second accepted reset replaces an earlier one that was not
    /// taken. The request carries no powerDownTime, so none is returned.
    pub fn take_pending_reset(&mut self) -> Option<u8> {
        self.pending_reset.take()
    }

    /// Drains pending outbound frames into `out`.
    pub fn drain_outbox(
        &mut self,
        out: &mut Vec<(NodeAddress, Vec<u8, MAX_FRAME>), MAX_OUTBOX>,
    ) -> Result<usize, CapacityError> {
        // Refused before draining rather than during: the source is emptied as it is
        // read, so a partial move would lose the remainder with no way to recover it.
        if self.outbox.len() > out.capacity() - out.len() {
            return Err(CapacityError);
        }

        let n = self.outbox.len();

        for item in self.outbox.drain(..) {
            // Cannot fail: capacity checked above.
            let _ = out.push(item);
        }

        Ok(n)
    }

    // endregion: SimNode surface

    // region: Session helpers

    fn current_session(&self) -> Option<&SessionConfig> {
        self.config.find_session(self.session.session_type)
    }

    fn check_s3(&mut self, now: Instant) {
        // S3 never runs in ISO defaultSession (0x01), even with another power-on default. While a
        // request is pending the server is busy answering it, not idle: S3 must not drop the
        // session (and relock security) before the final response goes out.
        if self.session.session_type == 0x01
            || self.session.session_type == self.config.default_session
            || self.pending.is_some()
        {
            return;
        }
        let s3 = self
            .current_session()
            .map(|s| s.s3_timeout)
            .unwrap_or(Duration::from_millis(DEFAULT_S3));
        if let Some(elapsed) = now.checked_duration_since(self.session.last_rx)
            && elapsed > s3
        {
            self.session.session_type = self.config.default_session;
            self.session.security_level = 0;
            self.session.dtc_setting_on = true;
            self.security.clear_pending();
            self.transfer = None;
        }
    }

    /// Relocks security after the configured idle time ([`ServerConfig::with_security_timeout`]).
    fn check_security_timeout(&mut self, now: Instant) {
        let Some(timeout) = self.config.security_timeout else {
            return;
        };
        // A seed requested while locked must expire too, so an idle lock with a seed is not skipped.
        let idle = self.session.security_level == 0 && self.security.pending_seed.is_empty();
        if idle || self.pending.is_some() {
            return;
        }
        if let Some(elapsed) = now.checked_duration_since(self.session.last_rx)
            && elapsed > timeout
        {
            // A seed request restarted the timer, so a seed still unanswered now was abandoned.
            self.session.security_level = 0;
            self.security.clear_pending();
            // Periodic dispatch does not recheck security, so secured subscriptions end here.
            let config = &self.config;
            self.periodic
                .entries
                .retain(|e| config.find_did(e.did).is_none_or(|d| d.security_level == 0));
        }
    }

    /// Rejects a service the session does not allow.
    ///
    /// Distinguishes two conditions the standard gives different codes: a SID this
    /// server does not implement at all is `serviceNotSupported`, while one it
    /// implements but which this session does not permit is
    /// `serviceNotSupportedInActiveSession`. Collapsing both into the latter, as this
    /// did previously, tells a tester the service might work in another session when it
    /// does not exist here at all.
    ///
    /// Both codes are suppressed on a functionally addressed request, so this changes
    /// only what a physically addressed tester is told - accurately.
    fn guard_service(&self, sid: u8) -> Result<(), u8> {
        let Some(service) = self.config.find_service(sid) else {
            return Err(H::Error::service_not_supported().into());
        };

        if !self.config.service_allowed(sid, self.session.session_type) {
            return Err(H::Error::service_not_supported_in_active_session().into());
        }

        // The service's own security level, from `ServiceConfig::secured`. 0 means no security.
        self.guard_security(service.security_level)
    }

    fn guard_security(&self, required: u8) -> Result<(), u8> {
        if required > 0 && self.session.security_level < required {
            return Err(H::Error::security_access_denied().into());
        }
        Ok(())
    }

    // endregion: Session helpers

    // region: Response helpers

    fn enqueue(
        &mut self,
        dst: NodeAddress,
        frame: Vec<u8, MAX_FRAME>,
    ) -> Result<(), ServerError<H::Error>> {
        // Propagated from the push itself. This replaces a `len() >= MAX_OUTBOX`
        // guard that existed only because `push` had different signatures in the two
        // feature configurations; the Phase 3 storage newtype removed that split.
        self.outbox
            .push((dst, frame))
            .map_err(|_| ServerError::OutboxFull)?;

        Ok(())
    }

    fn pos(
        &mut self,
        dst: &NodeAddress,
        request_sid: impl Into<u8> + Copy,
        payload: &[u8],
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let mut frame: Vec<u8, MAX_FRAME> = Vec::new();

        // Cannot fail: a server configured with MAX_FRAME < 1 cannot answer anything.
        let _ = frame.push(request_sid.into() | POSITIVE_RESPONSE_SID_OFFSET);

        if frame.extend_from_slice(payload).is_err() {
            // ISO 14229-1 0x14 responseTooLong. The payload plus the response SID
            // byte exceeds MAX_FRAME. Truncating instead would put a well-formed
            // looking but semantically wrong frame on the wire, and still report
            // success - the tester would decode a positive response with its data
            // field silently missing.
            //
            // Note the frame needs `payload.len() + 1`, so a handler that fills a
            // MAX_FRAME-sized response buffer completely will land here: the
            // response SID leaves only MAX_FRAME - 1 bytes for data.
            return self.nrc_raw(dst, request_sid, H::Error::response_too_long().into(), now);
        }

        self.enqueue(dst.clone(), frame)
    }

    /// Sends NRC 0x14 responseTooLong for a request whose response would not fit.
    ///
    /// Used by the handler paths that assemble a response body before handing it to
    /// [`Self::pos`], where an over-long handler result would otherwise be lost
    /// before `pos` ever sees it.
    fn nrc_too_long(
        &mut self,
        dst: &NodeAddress,
        request_sid: impl Into<u8> + Copy,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        self.nrc_raw(dst, request_sid, H::Error::response_too_long().into(), now)
    }

    /// Answers a transfer step (RequestDownload, TransferData, RequestTransferExit) that the
    /// handler refused.
    ///
    /// A `0x78` from the handler means the step was accepted and will finish later. The transfer
    /// state moves to `counter_after` only when the pending request completes successfully
    /// ([`Self::complete_pending`]). A failure, or any other refusal, leaves the state as it was.
    fn refuse_transfer_step(
        &mut self,
        dst: &NodeAddress,
        request_sid: impl Into<u8> + Copy,
        error: H::Error,
        counter_after: Option<u8>,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let nrc_byte: u8 = error.into();
        let pending: u8 = H::Error::response_pending().into();
        if nrc_byte == pending {
            return self.begin_pending(
                dst,
                request_sid,
                Some(PendingEffect::Transfer(counter_after)),
                now,
            );
        }
        self.nrc_raw(dst, request_sid, nrc_byte, now)
    }

    fn nrc(
        &mut self,
        dst: &NodeAddress,
        request_sid: impl Into<u8> + Copy,
        error: H::Error,
        _now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let nrc_byte: u8 = error.into();

        // `0x78` is not a refusal, it is a promise. A handler returning it says the request
        // was accepted and is still being worked on, so instead of terminating the exchange
        // the server records the obligation to finish it.
        if nrc_byte == H::Error::response_pending().into() {
            return self.begin_pending(dst, request_sid, None, _now);
        }

        self.nrc_raw(dst, request_sid, nrc_byte, _now)
    }

    /// The response-pending timeout (P2*) for the active session, defaulting to this server's
    /// configured value.
    fn pending_timeout(&self) -> Duration {
        self.config
            .find_session(self.session.session_type)
            .map(|s| s.response_pending_timeout)
            .unwrap_or(Duration::from_millis(DEFAULT_RESPONSE_PENDING_TIMEOUT))
    }

    /// How long before the response-pending deadline a repeated `0x78` is due: the configured
    /// margin (default: a tenth of the timeout, at most 500 ms), limited to half of the timeout.
    fn pending_margin(&self) -> Duration {
        let timeout = self.pending_timeout().as_micros();
        let margin = match self.pending_margin {
            Some(margin) => margin.as_micros(),
            None => (timeout / 10).min(Self::DEFAULT_PENDING_MARGIN_CAP.as_micros()),
        };
        Duration::from_micros(margin.min(timeout / 2))
    }

    /// Upper bound of the default [`Self::pending_margin`].
    const DEFAULT_PENDING_MARGIN_CAP: Duration = Duration::from_millis(500);

    /// Records that a request is still being worked on and tells the client so.
    fn begin_pending(
        &mut self,
        dst: &NodeAddress,
        request_sid: impl Into<u8> + Copy,
        on_success: Option<PendingEffect>,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        self.pending = Some(PendingRequest {
            dst: dst.clone(),
            sid: request_sid.into(),
            deadline: now + self.pending_timeout(),
            on_success,
        });

        // Sent unconditionally. ISO 14229-1: once this NRC is used the server shall always
        // send a final response, independent of the suppress-positive bit and of the
        // suppression required for the five "not implemented" codes on a functionally
        // addressed request. A promise that could itself be suppressed would be worthless.
        self.nrc_raw_unconditional(dst, request_sid, H::Error::response_pending().into(), now)
    }

    /// Whether a request is awaiting its final response.
    pub fn has_pending_request(&self) -> bool {
        self.pending.is_some()
    }

    /// Answers a pending request positively with `payload`.
    ///
    /// The counterpart to a handler returning `response_pending`: the long-running work
    /// finishes outside the request that started it and hands its result back here. The
    /// response is sent regardless of how the original request was addressed or whether it
    /// asked for positive responses to be suppressed, because `0x78` has already committed
    /// the server to answering.
    pub fn complete_pending(
        &mut self,
        payload: &[u8],
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let Some(pending) = self.pending.take() else {
            return Err(ServerError::NoPendingRequest);
        };
        // The session timer restarts when the final response goes out, not when the request
        // came in: otherwise work longer than S3 would end the session as soon as it is answered.
        self.session.last_rx = now;

        match pending.on_success {
            Some(PendingEffect::Transfer(counter)) => self.transfer = counter,
            Some(PendingEffect::DtcSetting(on)) => self.session.dtc_setting_on = on,
            None => {}
        }

        self.pos(&pending.dst, pending.sid, payload, now)
    }

    /// Answers a pending request negatively.
    ///
    /// For work that was accepted and then failed. Also unconditional - the client is owed
    /// an answer either way, and a failure it never hears about is indistinguishable to it
    /// from a server that stopped responding.
    pub fn fail_pending(
        &mut self,
        error: H::Error,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let Some(pending) = self.pending.take() else {
            return Err(ServerError::NoPendingRequest);
        };
        self.session.last_rx = now;

        self.nrc_raw_unconditional(&pending.dst, pending.sid, error.into(), now)
    }

    /// NRCs ISO 14229-1 requires a server to withhold on a functionally addressed
    /// request: serviceNotSupported, subFunctionNotSupported, requestOutOfRange,
    /// subFunctionNotSupportedInActiveSession, serviceNotSupportedInActiveSession.
    ///
    /// Every one means "this server does not implement that". On a broadcast most
    /// servers legitimately do not, so answering would flood the client.
    const FUNCTIONALLY_SUPPRESSED: [u8; 5] = [
        Nrc::ServiceNotSupported.to_repr(),
        Nrc::SubFunctionNotSupported.to_repr(),
        Nrc::RequestOutOfRange.to_repr(),
        Nrc::SubFunctionNotSupportedInActiveSession.to_repr(),
        Nrc::ServiceNotSupportedInActiveSession.to_repr(),
    ];

    fn nrc_raw(
        &mut self,
        dst: &NodeAddress,
        request_sid: impl Into<u8> + Copy,
        nrc_byte: u8,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        if self.inbound == AddressMode::Functional
            && Self::FUNCTIONALLY_SUPPRESSED.contains(&nrc_byte)
        {
            return Ok(());
        }

        self.nrc_raw_unconditional(dst, request_sid, nrc_byte, now)
    }

    /// Sends a negative response regardless of how the request was addressed.
    ///
    /// For the case ISO 14229-1 distinguishes from "not implemented": the request *is*
    /// ours and processing it failed. Such a response is transmitted even on a
    /// functional request, and even with the suppress-positive bit set, because the
    /// condition is specific to this server and the client needs it.
    fn nrc_raw_unconditional(
        &mut self,
        dst: &NodeAddress,
        request_sid: impl Into<u8> + Copy,
        nrc_byte: u8,
        _now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let mut frame: Vec<u8, MAX_FRAME> = Vec::new();

        // A negative response is exactly three bytes. These cannot fail for any
        // server that can answer at all, and they deliberately do not recurse into
        // the responseTooLong path: failing to build an NRC has no NRC to report it.
        debug_assert!(
            MAX_FRAME >= 3,
            "MAX_FRAME must hold a 3-byte negative response"
        );
        let _ = frame.push(NEGATIVE_RESPONSE_SID);
        let _ = frame.push(request_sid.into());
        let _ = frame.push(nrc_byte);
        self.enqueue(dst.clone(), frame)
    }

    // endregion: Response helpers

    // region: Service handlers
    //
    // Each handler receives:
    //   - `frame` - the raw UdsFrame for sub-function/payload access
    //   - `suppressed` - suppress bit already extracted at dispatch
    //
    // Typed decode via `frame.to_message()` is used only where structured
    // field access is needed. Services that only need the sub-function value
    // and a payload slice never allocate a typed message.

    fn on_tester_present(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        suppressed: bool,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        // The request is the sub-function byte alone, and the only valid value is 0x00.
        if frame.payload().len() != 1 {
            return self.nrc(
                src,
                UdsServiceRequest::TesterPresent,
                H::Error::incorrect_message_length_or_invalid_format(),
                now,
            );
        }
        if frame.sub_function_value() != Some(0x00) {
            return self.nrc(
                src,
                UdsServiceRequest::TesterPresent,
                H::Error::sub_function_not_supported(),
                now,
            );
        }
        if suppressed {
            return Ok(());
        }
        self.pos(src, UdsServiceRequest::TesterPresent, &[0x00], now)
    }

    fn on_session_control(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        suppressed: bool,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        // Sub-function value IS the session type byte, and the request carries nothing after it.
        let session_type = match frame.sub_function_value() {
            Some(v) if frame.payload().len() == 1 => v,
            _ => {
                return self.nrc(
                    src,
                    UdsServiceRequest::DiagnosticSessionControl,
                    H::Error::incorrect_message_length_or_invalid_format(),
                    now,
                );
            }
        };

        if self.config.find_session(session_type).is_none() {
            return self.nrc(
                src,
                UdsServiceRequest::DiagnosticSessionControl,
                H::Error::sub_function_not_supported(),
                now,
            );
        }

        self.session.session_type = session_type;
        self.session.security_level = 0;
        self.session.last_rx = now;
        if session_type == 0x01 || session_type == self.config.default_session {
            // ISO 14229-1: DTC setting is switched back on when the default session is entered.
            self.session.dtc_setting_on = true;
        }
        self.security.clear_pending();
        self.transfer = None;

        if suppressed {
            return Ok(());
        }

        let (p2_ms, p2_ext_ms) = self
            .config
            .find_session(session_type)
            .map(|s| {
                (
                    s.response_timeout.as_millis(),
                    s.response_pending_timeout.as_millis() / 10,
                )
            })
            // Both branches must be in the units the response encodes: P2 in milliseconds
            // and P2* in tens of milliseconds. The fallback previously used the configured
            // value verbatim while the session branch divided by ten, so a server with no
            // matching session config advertised a P2* ten times longer than it honours -
            // and a client that believed it would wait ten times too long before giving up.
            .unwrap_or((
                DEFAULT_RESPONSE_TIMEOUT,
                DEFAULT_RESPONSE_PENDING_TIMEOUT / 10,
            ));

        let payload = [
            session_type,
            (p2_ms >> 8) as u8,
            p2_ms as u8,
            (p2_ext_ms >> 8) as u8,
            p2_ext_ms as u8,
        ];
        self.pos(
            src,
            UdsServiceRequest::DiagnosticSessionControl,
            &payload,
            now,
        )
    }

    fn on_ecu_reset(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        suppressed: bool,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        // Sub-function value IS the reset type byte, and the request carries nothing after it.
        let reset_type = match frame.sub_function_value() {
            Some(v) if frame.payload().len() == 1 => v,
            _ => {
                return self.nrc(
                    src,
                    UdsServiceRequest::EcuReset,
                    H::Error::incorrect_message_length_or_invalid_format(),
                    now,
                );
            }
        };

        // Attempted before it is confirmed. This previously sent the positive response
        // first, so a reset the handler then refused had already been reported as
        // successful - and with handler errors now reaching the client, it would have
        // produced a positive response and a negative one for the same request.
        self.handler
            .ecu_reset(reset_type)
            .map_err(ServerError::Handler)?;

        if !suppressed {
            self.pos(src, UdsServiceRequest::EcuReset, &[reset_type], now)?;
        }
        self.pending_reset = Some(reset_type);

        // A reset returns the server to its power-on diagnostic state. Previously it
        // reset nothing: the session, the unlocked security level and any pending seed all
        // survived, so a tester could reset an ECU and still be in a programming session
        // holding an unlocked level - a privilege that should not outlive the reset.
        //
        // Ordered after the response so the answer reflects the request that was accepted.
        self.session.session_type = self.config.default_session;
        self.session.security_level = 0;
        self.session.dtc_setting_on = true;
        self.session.last_rx = now;
        self.security.clear_pending();
        self.transfer = None;

        // Lockouts deliberately survive. Clearing them would make a reset an escape from
        // the attempt limit, so an attacker could reset between guesses and never be
        // delayed - which is what the limit exists to prevent.

        Ok(())
    }

    fn on_security_access(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        _suppressed: bool, // SecurityAccess has no suppress bit
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        // Access type byte: odd = RequestSeed, even = SendKey.
        let access_type = match frame.sub_function_value() {
            Some(v) => v,
            None => {
                return self.nrc(
                    src,
                    UdsServiceRequest::SecurityAccess,
                    H::Error::incorrect_message_length_or_invalid_format(),
                    now,
                );
            }
        };

        // Sub-function 0x00 is reserved. Refusing it here keeps the sendKey path from computing
        // `0 - 1`, which panics in debug and test builds.
        if access_type == 0x00 {
            return self.nrc(
                src,
                UdsServiceRequest::SecurityAccess,
                H::Error::sub_function_not_supported(),
                now,
            );
        }

        let is_request_seed = access_type % 2 != 0;

        if is_request_seed {
            let level = access_type;

            if self.security.is_locked(level, now) {
                return self.nrc(
                    src,
                    UdsServiceRequest::SecurityAccess,
                    H::Error::required_time_delay_not_expired(),
                    now,
                );
            }
            if self.config.find_security_level(level).is_none() {
                return self.nrc(
                    src,
                    UdsServiceRequest::SecurityAccess,
                    H::Error::sub_function_not_supported(),
                    now,
                );
            }

            // Already unlocked for this level: ISO 14229-1 answers with an all-zero seed, not a new
            // one. No seed is stored, so a key sent against it is refused as out of sequence.
            if self.session.security_level == level {
                self.security.clear_pending();
                let seed_length = self
                    .config
                    .find_security_level(level)
                    .map_or(0, |l| l.seed_length);
                let mut payload: Vec<u8, MAX_SEED> = Vec::new();
                if payload.push(level).is_err() {
                    return self.nrc_too_long(src, UdsServiceRequest::SecurityAccess, now);
                }
                for _ in 0..seed_length {
                    if payload.push(0).is_err() {
                        return self.nrc_too_long(src, UdsServiceRequest::SecurityAccess, now);
                    }
                }
                return self.pos(src, UdsServiceRequest::SecurityAccess, &payload, now);
            }

            let mut seed_buf = [0u8; MAX_SEED];
            let seed_len = self
                .security_provider
                .generate_seed(level, &mut seed_buf)
                .map_err(|_| ServerError::Handler(H::Error::conditions_not_correct()))?;

            // `SecurityLevelConfig::seed_length` was declared and read nowhere: the server
            // handed out whatever the provider produced. A provider returning a different
            // length than the level declares is a contract violation, and shipping the
            // wrong-length seed would make the tester derive a key against it and fail the
            // unlock with nothing to explain why.
            //
            // Reported as conditionsNotCorrect, matching the `generate_seed` failure path
            // above: the fault is the server's, not a malformed request.
            if let Some(expected) = self
                .config
                .find_security_level(level)
                .map(|l| l.seed_length)
                && seed_len != expected
            {
                self.security.clear_pending();
                return self.nrc(
                    src,
                    UdsServiceRequest::SecurityAccess,
                    H::Error::conditions_not_correct(),
                    now,
                );
            }

            // The provider reports how many bytes it wrote. A count past the buffer is a broken
            // provider, and the server must not slice with it.
            let Some(seed) = seed_buf.get(..seed_len) else {
                return self.nrc_too_long(src, UdsServiceRequest::SecurityAccess, now);
            };

            self.security.pending_seed.clear();
            // A truncated stored seed would make the later SendKey comparison run
            // against the wrong seed, so a legitimate unlock would fail with no
            // indication why.
            if self.security.pending_seed.extend_from_slice(seed).is_err() {
                self.security.pending_seed.clear();
                return self.nrc_too_long(src, UdsServiceRequest::SecurityAccess, now);
            }
            self.security.pending_level = level;

            let mut payload: Vec<u8, MAX_SEED> = Vec::new();
            if payload.push(level).is_err() || payload.extend_from_slice(seed).is_err() {
                self.security.pending_seed.clear();
                self.security.pending_level = 0;
                return self.nrc_too_long(src, UdsServiceRequest::SecurityAccess, now);
            }
            self.pos(src, UdsServiceRequest::SecurityAccess, &payload, now)
        } else {
            // SendKey: the level is the requestSeed value less one. access_type is even and not 0
            // here, so the subtraction cannot underflow.
            let level = access_type - 1;

            if self.config.find_security_level(level).is_none() {
                return self.nrc(
                    src,
                    UdsServiceRequest::SecurityAccess,
                    H::Error::sub_function_not_supported(),
                    now,
                );
            }
            if self.security.is_locked(level, now) {
                return self.nrc(
                    src,
                    UdsServiceRequest::SecurityAccess,
                    H::Error::required_time_delay_not_expired(),
                    now,
                );
            }
            if self.security.pending_level != level || self.security.pending_seed.is_empty() {
                return self.nrc(
                    src,
                    UdsServiceRequest::SecurityAccess,
                    H::Error::request_sequence_error(),
                    now,
                );
            }

            // Key bytes are the payload after the access_type byte.
            // frame.payload() is everything after SID - key starts at payload[1].
            let key = frame.payload().get(1..).unwrap_or(&[]);

            let level_cfg = self.config.find_security_level(level);
            let max_attempts = level_cfg
                .map(|l| l.max_attempts)
                .unwrap_or(DEFAULT_MAX_SECURITY_ATTEMPTS);
            let lockout_dur = level_cfg
                .map(|l| l.lockout_duration)
                .unwrap_or(Duration::from_millis(DEFAULT_LOCKOUT));

            if let Some(expected) = level_cfg.map(|l| l.key_length)
                && key.len() != expected
            {
                return self.nrc(
                    src,
                    UdsServiceRequest::SecurityAccess,
                    H::Error::incorrect_message_length_or_invalid_format(),
                    now,
                );
            }

            let seed = self.security.pending_seed.clone();

            match self.security_provider.validate_key(level, &seed, key) {
                Ok(()) => {
                    self.security.reset_failed(level);
                    self.security.clear_pending();
                    self.session.security_level = level;
                    self.pos(src, UdsServiceRequest::SecurityAccess, &[access_type], now)
                }
                Err(_) => {
                    // A failed key invalidates the seed. Without this the client could
                    // send key after key against the same seed, which is the reuse the
                    // attempt counter exists to bound - and every retry would be measured
                    // against a seed the server had already shown it would not accept.
                    // ISO 14229-1 requires a fresh requestSeed after a failure.
                    self.security.clear_pending();

                    // Fail closed. If the failed attempt cannot be recorded then the
                    // attempt limit cannot be enforced, and proceeding would grant
                    // this level unlimited key guesses. Deny instead of allowing an
                    // unbounded retry window.
                    if self.security.increment_failed(level).is_err() {
                        return self.nrc(
                            src,
                            UdsServiceRequest::SecurityAccess,
                            H::Error::conditions_not_correct(),
                            now,
                        );
                    }

                    if self.security.failed_count(level) >= max_attempts {
                        // Likewise: an unrecorded lockout is never enforced, so a
                        // failure here must deny rather than report a lockout that
                        // does not exist.
                        if self.security.set_lockout(level, now + lockout_dur).is_err() {
                            return self.nrc(
                                src,
                                UdsServiceRequest::SecurityAccess,
                                H::Error::conditions_not_correct(),
                                now,
                            );
                        }

                        return self.nrc(
                            src,
                            UdsServiceRequest::SecurityAccess,
                            H::Error::exceeded_number_of_attempts(),
                            now,
                        );
                    }

                    self.nrc(
                        src,
                        UdsServiceRequest::SecurityAccess,
                        H::Error::invalid_key(),
                        now,
                    )
                }
            }
        }
    }

    fn on_read_did(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        _suppressed: bool, // ReadDataByIdentifier has no sub-function
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        // Payload is pairs of DID bytes: [DID_high, DID_low, DID_high, DID_low, ...]
        let payload = frame.payload();
        if payload.len() < 2 || !payload.len().is_multiple_of(2) {
            return self.nrc(
                src,
                UdsServiceRequest::ReadDataByIdentifier,
                H::Error::incorrect_message_length_or_invalid_format(),
                now,
            );
        }

        let mut resp: Vec<u8, MAX_FRAME> = Vec::new();

        for chunk in payload.as_chunks::<2>().0 {
            let did = u16::from_be_bytes([chunk[0], chunk[1]]);

            if !self.config.did_readable(did, self.session.session_type) {
                return self.nrc(
                    src,
                    UdsServiceRequest::ReadDataByIdentifier,
                    H::Error::request_out_of_range(),
                    now,
                );
            }
            let required_sec = self
                .config
                .find_did(did)
                .map(|d| d.security_level)
                .unwrap_or(0);
            if let Err(nrc) = self.guard_security(required_sec) {
                return self.nrc_raw(src, UdsServiceRequest::ReadDataByIdentifier, nrc, now);
            }

            if resp.push(chunk[0]).is_err() || resp.push(chunk[1]).is_err() {
                return self.nrc_too_long(src, UdsServiceRequest::ReadDataByIdentifier, now);
            }

            let mut data_buf = [0u8; MAX_FRAME];
            let len = self
                .handler
                .read_did(did, &mut data_buf)
                .map_err(ServerError::Handler)?;
            if data_buf
                .get(..len)
                .is_none_or(|d| resp.extend_from_slice(d).is_err())
            {
                return self.nrc_too_long(src, UdsServiceRequest::ReadDataByIdentifier, now);
            }
        }

        self.pos(src, UdsServiceRequest::ReadDataByIdentifier, &resp, now)
    }

    fn on_write_did(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        _suppressed: bool,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let payload = frame.payload();
        if payload.len() < 3 {
            return self.nrc(
                src,
                UdsServiceRequest::WriteDataByIdentifier,
                H::Error::incorrect_message_length_or_invalid_format(),
                now,
            );
        }

        let did = u16::from_be_bytes([payload[0], payload[1]]);
        let data_rec = &payload[2..];

        if !self.config.did_writable(did, self.session.session_type) {
            return self.nrc(
                src,
                UdsServiceRequest::WriteDataByIdentifier,
                H::Error::request_out_of_range(),
                now,
            );
        }
        let required_sec = self
            .config
            .find_did(did)
            .map(|d| d.security_level)
            .unwrap_or(0);
        if let Err(nrc) = self.guard_security(required_sec) {
            return self.nrc_raw(src, UdsServiceRequest::WriteDataByIdentifier, nrc, now);
        }

        self.handler
            .write_did(did, data_rec)
            .map_err(ServerError::Handler)?;

        self.pos(
            src,
            UdsServiceRequest::WriteDataByIdentifier,
            &payload[..2],
            now,
        )
    }

    fn on_periodic_did(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        suppressed: bool,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        // The transmission mode is a data byte (not a UDS sub-function). Its top bit is masked off
        // and still honoured as suppress, and the identifiers follow it.
        let mode_byte = frame.payload().first().copied();
        let suppressed =
            suppressed || mode_byte.is_some_and(|m| m & SUPPRESS_POSITIVE_RESPONSE_MASK != 0);
        let Some(mode) = mode_byte.map(|m| m & SUB_FUNCTION_VALUE_MASK) else {
            return self.nrc(
                src,
                UdsServiceRequest::ReadDataByPeriodicIdentifier,
                H::Error::incorrect_message_length_or_invalid_format(),
                now,
            );
        };
        let periodic_ids = frame.payload().get(1..).unwrap_or(&[]);

        match TransmissionMode::try_from(mode) {
            Ok(TransmissionMode::StopSending) => {
                for &id in periodic_ids {
                    self.periodic.cancel(0xF200u16 | id as u16, src);
                }
                if suppressed {
                    return Ok(());
                }
                self.pos(
                    src,
                    UdsServiceRequest::ReadDataByPeriodicIdentifier,
                    &[mode],
                    now,
                )
            }
            Ok(
                rate @ (TransmissionMode::SendAtSlowRate
                | TransmissionMode::SendAtMediumRate
                | TransmissionMode::SendAtFastRate),
            ) => {
                // A subscribe names at least one identifier.
                if periodic_ids.is_empty() {
                    return self.nrc(
                        src,
                        UdsServiceRequest::ReadDataByPeriodicIdentifier,
                        H::Error::incorrect_message_length_or_invalid_format(),
                        now,
                    );
                }

                // Every identifier is checked before any is subscribed. A refused request
                // therefore leaves no subscription behind.
                for &id in periodic_ids {
                    let did = 0xF200u16 | id as u16;
                    let config = self.config.find_did(did);
                    let periodic = config.is_some_and(|d| d.periodic);
                    let required_sec = config.map(|d| d.security_level).unwrap_or(0);

                    if !periodic || !self.config.did_readable(did, self.session.session_type) {
                        return self.nrc(
                            src,
                            UdsServiceRequest::ReadDataByPeriodicIdentifier,
                            H::Error::request_out_of_range(),
                            now,
                        );
                    }
                    if let Err(nrc) = self.guard_security(required_sec) {
                        return self.nrc_raw(
                            src,
                            UdsServiceRequest::ReadDataByPeriodicIdentifier,
                            nrc,
                            now,
                        );
                    }
                }

                let requested_interval = match rate {
                    TransmissionMode::SendAtSlowRate => periodic::SLOW,
                    TransmissionMode::SendAtMediumRate => periodic::MEDIUM,
                    _ => periodic::FAST,
                };

                for &id in periodic_ids {
                    let did = 0xF200u16 | id as u16;

                    let effective = self
                        .config
                        .find_did(did)
                        .map(|d| requested_interval.max(d.min_periodic_interval))
                        .unwrap_or(requested_interval);

                    // Refuse rather than confirm a subscription that was not stored:
                    // a positive response here would promise periodic data the server
                    // has no record of and will never send.
                    //
                    // Sent unconditionally. This reuses requestOutOfRange, which is
                    // normally suppressed on a functional request, but the meaning here
                    // is the opposite of "not implemented": the DID *is* supported and
                    // the server ran out of room. ISO 14229-1 requires that outcome to
                    // be reported even on a broadcast, so it must bypass the
                    // suppression.
                    if self
                        .periodic
                        .register(did, effective, src.clone(), now)
                        .is_err()
                    {
                        return self.nrc_raw_unconditional(
                            src,
                            UdsServiceRequest::ReadDataByPeriodicIdentifier,
                            H::Error::request_out_of_range().into(),
                            now,
                        );
                    }
                }

                if suppressed {
                    return Ok(());
                }
                self.pos(
                    src,
                    UdsServiceRequest::ReadDataByPeriodicIdentifier,
                    &[mode],
                    now,
                )
            }
            _ => self.nrc(
                src,
                UdsServiceRequest::ReadDataByPeriodicIdentifier,
                H::Error::sub_function_not_supported(),
                now,
            ),
        }
    }

    fn on_routine_control(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        suppressed: bool,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        // Sub-function value is the routine control type (0x01/0x02/0x03).
        // Payload after SID: [sub_function, routine_id_high, routine_id_low, option_record...]
        let payload = frame.payload();
        if payload.len() < 3 {
            return self.nrc(
                src,
                UdsServiceRequest::RoutineControl,
                H::Error::incorrect_message_length_or_invalid_format(),
                now,
            );
        }

        let sub_function = frame.sub_function_value().unwrap_or(0);
        // Routine control types are 0x01 to 0x03 (ISO 14229-1). Others are reserved.
        if RoutineControlType::try_from(sub_function).is_err() {
            return self.nrc(
                src,
                UdsServiceRequest::RoutineControl,
                H::Error::sub_function_not_supported(),
                now,
            );
        }
        let routine_id = u16::from_be_bytes([payload[1], payload[2]]);
        let option_record = payload.get(3..).unwrap_or(&[]);

        let mut buf = [0u8; MAX_FRAME];
        let len = self
            .handler
            .routine_control(routine_id, sub_function, option_record, &mut buf)
            .map_err(ServerError::Handler)?;

        if suppressed {
            return Ok(());
        }

        let mut resp: Vec<u8, MAX_FRAME> = Vec::new();
        if resp.push(sub_function).is_err()
            || resp.push(payload[1]).is_err()
            || resp.push(payload[2]).is_err()
            || buf
                .get(..len)
                .is_none_or(|d| resp.extend_from_slice(d).is_err())
        {
            return self.nrc_too_long(src, UdsServiceRequest::RoutineControl, now);
        }
        self.pos(src, UdsServiceRequest::RoutineControl, &resp, now)
    }

    /// ClearDiagnosticInformation (0x14).
    ///
    /// Request: `groupOfDTC` (3 bytes) and an optional `memorySelection` byte. The service has
    /// no sub-function, so there is no suppress bit to honour.
    fn on_clear_dtc(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let payload = frame.payload();
        if payload.len() != 3 && payload.len() != 4 {
            return self.nrc(
                src,
                UdsServiceRequest::ClearDiagnosticInformation,
                H::Error::incorrect_message_length_or_invalid_format(),
                now,
            );
        }

        let group_of_dtc = [payload[0], payload[1], payload[2]];
        let memory_selection = payload.get(3).copied();

        self.handler
            .clear_dtc(group_of_dtc, memory_selection)
            .map_err(ServerError::Handler)?;

        self.pos(src, UdsServiceRequest::ClearDiagnosticInformation, &[], now)
    }

    /// ReadDTCInformation (0x19).
    ///
    /// Checked in the ISO 14229-1 order: a request without a sub-function byte is
    /// `incorrectMessageLengthOrInvalidFormat` (0x13); a report type the handler does not
    /// support (`supports_dtc_report_type`) or the codec does not decode is
    /// `subFunctionNotSupported` (0x12); and a request whose length does not fit its report type
    /// is 0x13. The typed codec makes the server, not each application, answer these errors.
    /// The report itself comes from the handler.
    fn on_read_dtc_information(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        suppressed: bool,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let payload = frame.payload();
        let Some(&first) = payload.first() else {
            return self.nrc(
                src,
                UdsServiceRequest::ReadDtcInformation,
                H::Error::incorrect_message_length_or_invalid_format(),
                now,
            );
        };

        // The suppress bit is part of the sub-function byte on the wire but not part of the
        // report type the codec decodes.
        let sub_function = first & SUB_FUNCTION_VALUE_MASK;
        // ISO 14229-1: the sub-function is checked after the minimum length, but before the
        // length that its report type needs.
        if !self.handler.supports_dtc_report_type(sub_function) {
            return self.nrc(
                src,
                UdsServiceRequest::ReadDtcInformation,
                H::Error::sub_function_not_supported(),
                now,
            );
        }
        let mut masked: Vec<u8, MAX_FRAME> = Vec::new();
        if masked.push(sub_function).is_err() || masked.extend_from_slice(&payload[1..]).is_err() {
            return self.nrc(
                src,
                UdsServiceRequest::ReadDtcInformation,
                H::Error::incorrect_message_length_or_invalid_format(),
                now,
            );
        }

        let mut cursor: &[u8] = masked.as_slice();
        match ReadDtcInformationRequest::decode(&mut cursor) {
            Ok(ReadDtcInformationRequest::IsoSaeReserved(_)) => {
                return self.nrc(
                    src,
                    UdsServiceRequest::ReadDtcInformation,
                    H::Error::sub_function_not_supported(),
                    now,
                );
            }
            Ok(_) if cursor.is_empty() => {}
            _ => {
                return self.nrc(
                    src,
                    UdsServiceRequest::ReadDtcInformation,
                    H::Error::incorrect_message_length_or_invalid_format(),
                    now,
                );
            }
        }

        let mut buf = [0u8; MAX_FRAME];
        let len = self
            .handler
            .read_dtc_information(sub_function, &payload[1..], &mut buf)
            .map_err(ServerError::Handler)?;

        if suppressed {
            return Ok(());
        }

        let mut resp: Vec<u8, MAX_FRAME> = Vec::new();
        if resp.push(sub_function).is_err()
            || buf
                .get(..len)
                .is_none_or(|d| resp.extend_from_slice(d).is_err())
        {
            return self.nrc_too_long(src, UdsServiceRequest::ReadDtcInformation, now);
        }
        self.pos(src, UdsServiceRequest::ReadDtcInformation, &resp, now)
    }

    /// ControlDTCSetting (0x85).
    ///
    /// The server owns the on/off state: it flips only after the handler accepts the change, so
    /// a refusal leaves the setting as it was. Manufacturer and supplier specific types
    /// (0x40 to 0x7E) go to the handler and leave the on/off state alone.
    fn on_control_dtc_setting(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        suppressed: bool,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let payload = frame.payload();
        if payload.is_empty() {
            return self.nrc(
                src,
                UdsServiceRequest::ControlDtcSetting,
                H::Error::incorrect_message_length_or_invalid_format(),
                now,
            );
        }

        let setting_type = payload[0] & SUB_FUNCTION_VALUE_MASK;
        let option_record = &payload[1..];

        // 0x00, 0x03..=0x3F and 0x7F are reserved by ISO 14229-1.
        let setting = DtcSettingType::try_from(setting_type).ok();
        if setting.is_none() && !matches!(setting_type, 0x40..=0x7E) {
            return self.nrc(
                src,
                UdsServiceRequest::ControlDtcSetting,
                H::Error::sub_function_not_supported(),
                now,
            );
        }

        let new_state = match setting {
            Some(DtcSettingType::On) => Some(true),
            Some(DtcSettingType::Off) => Some(false),
            _ => None,
        };

        // A `0x78` from the hook accepts the request and finishes it later. The setting changes
        // only when `complete_pending` runs, so a request that then fails changes nothing.
        if let Err(error) = self
            .handler
            .control_dtc_setting(setting_type, option_record)
        {
            let nrc_byte: u8 = error.into();
            if nrc_byte == H::Error::response_pending().into() {
                let effect = new_state.map(PendingEffect::DtcSetting);
                return self.begin_pending(src, UdsServiceRequest::ControlDtcSetting, effect, now);
            }
            return self.nrc_raw(src, UdsServiceRequest::ControlDtcSetting, nrc_byte, now);
        }

        if let Some(on) = new_state {
            self.session.dtc_setting_on = on;
        }

        if suppressed {
            return Ok(());
        }

        self.pos(
            src,
            UdsServiceRequest::ControlDtcSetting,
            &[setting_type],
            now,
        )
    }

    fn on_communication_control(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        suppressed: bool,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let payload = frame.payload();
        if payload.len() < 2 {
            return self.nrc(
                src,
                UdsServiceRequest::CommunicationControl,
                H::Error::incorrect_message_length_or_invalid_format(),
                now,
            );
        }

        let control_type = frame.sub_function_value().unwrap_or(0);
        // Types 0x04 and 0x05 carry a two-byte node identification number after communicationType.
        // Types 0x06 to 0x3F and 0x7F are reserved by ISO 14229-1.
        match CommunicationLevel::try_from(control_type) {
            Ok(
                CommunicationLevel::EnableRxAndDisableTxWithEnhancedAddressInformation
                | CommunicationLevel::EnableRxAndTxWithEnhancedAddressInformation,
            ) if payload.len() != 4 => {
                return self.nrc(
                    src,
                    UdsServiceRequest::CommunicationControl,
                    H::Error::incorrect_message_length_or_invalid_format(),
                    now,
                );
            }
            _ if matches!(control_type, 0x06..=0x3F | 0x7F) => {
                return self.nrc(
                    src,
                    UdsServiceRequest::CommunicationControl,
                    H::Error::sub_function_not_supported(),
                    now,
                );
            }
            _ => {}
        }
        let comm_type = payload[1];

        self.handler
            .communication_control(control_type, comm_type)
            .map_err(ServerError::Handler)?;

        if suppressed {
            return Ok(());
        }

        self.pos(
            src,
            UdsServiceRequest::CommunicationControl,
            &[control_type],
            now,
        )
    }

    fn on_io_control(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        _suppressed: bool,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let payload = frame.payload();
        if payload.len() < 3 {
            return self.nrc(
                src,
                UdsServiceRequest::InputOutputControlByIdentifier,
                H::Error::incorrect_message_length_or_invalid_format(),
                now,
            );
        }

        let did = u16::from_be_bytes([payload[0], payload[1]]);
        let control_param = payload[2];
        let control_state = payload.get(3..).unwrap_or(&[]);

        // The DID must list the active session in `io_control_in`. Writability is a separate
        // question, answered by `writable_in` for WriteDataByIdentifier.
        if !self
            .config
            .did_io_controllable(did, self.session.session_type)
        {
            return self.nrc(
                src,
                UdsServiceRequest::InputOutputControlByIdentifier,
                H::Error::request_out_of_range(),
                now,
            );
        }
        let required_sec = self
            .config
            .find_did(did)
            .map(|d| d.security_level)
            .unwrap_or(0);
        if let Err(nrc) = self.guard_security(required_sec) {
            return self.nrc_raw(
                src,
                UdsServiceRequest::InputOutputControlByIdentifier,
                nrc,
                now,
            );
        }

        let mut buf = [0u8; MAX_FRAME];
        let len = self
            .handler
            .io_control(did, control_param, control_state, &mut buf)
            .map_err(ServerError::Handler)?;

        // The positive response echoes the DID and inputOutputControlParameter, then the status record.
        let mut resp: Vec<u8, MAX_FRAME> = Vec::new();
        if resp.push(payload[0]).is_err()
            || resp.push(payload[1]).is_err()
            || resp.push(control_param).is_err()
            || buf
                .get(..len)
                .is_none_or(|d| resp.extend_from_slice(d).is_err())
        {
            return self.nrc_too_long(src, UdsServiceRequest::InputOutputControlByIdentifier, now);
        }
        self.pos(
            src,
            UdsServiceRequest::InputOutputControlByIdentifier,
            &resp,
            now,
        )
    }

    fn on_request_download(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        _suppressed: bool,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        // Payload: dataFormatIdentifier, addressAndLengthFormatIdentifier, memoryAddress,
        // memorySize. The typed codec reads the lengths: low nibble for the address, high nibble
        // for the size. Trailing bytes are an incorrect length.
        let mut cursor = frame.payload();
        let request = match RequestDownloadRequest::decode(&mut cursor) {
            Ok(request) if cursor.is_empty() => request,
            _ => {
                return self.nrc(
                    src,
                    UdsServiceRequest::RequestDownload,
                    H::Error::incorrect_message_length_or_invalid_format(),
                    now,
                );
            }
        };

        // A zero length nibble leaves the address or the size empty. ISO 14229-1 refuses that as
        // requestOutOfRange, before the handler runs.
        if request.memory_address.is_empty() || request.memory_size.is_empty() {
            return self.nrc(
                src,
                UdsServiceRequest::RequestDownload,
                H::Error::request_out_of_range(),
                now,
            );
        }

        // dataFormatIdentifier: high nibble is the compression method, low nibble the encrypting
        // method.
        let compression = request.data_format_identifier >> 4;
        let encryption = request.data_format_identifier & 0x0F;

        let mut buf = [0u8; 64];
        let len = match self.handler.request_download(
            request.memory_address,
            request.memory_size,
            compression,
            encryption,
            &mut buf,
        ) {
            Ok(len) => {
                self.transfer = Some(0x01);
                len
            }
            Err(error) => {
                return self.refuse_transfer_step(
                    src,
                    UdsServiceRequest::RequestDownload,
                    error,
                    Some(0x01),
                    now,
                );
            }
        };

        let Some(data) = buf.get(..len) else {
            return self.nrc_too_long(src, UdsServiceRequest::RequestDownload, now);
        };

        self.pos(src, UdsServiceRequest::RequestDownload, data, now)
    }

    fn on_transfer_data(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        _suppressed: bool,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let payload = frame.payload();
        if payload.is_empty() {
            return self.nrc(
                src,
                UdsServiceRequest::TransferData,
                H::Error::incorrect_message_length_or_invalid_format(),
                now,
            );
        }

        // Blocks are accepted only inside an open download, and in sequence.
        let block_seq = payload[0];
        let Some(expected) = self.transfer else {
            return self.nrc(
                src,
                UdsServiceRequest::TransferData,
                H::Error::request_sequence_error(),
                now,
            );
        };
        if block_seq != expected {
            return self.nrc(
                src,
                UdsServiceRequest::TransferData,
                H::Error::wrong_block_sequence_counter(),
                now,
            );
        }

        let data = payload.get(1..).unwrap_or(&[]);
        let next = expected.wrapping_add(1);

        let mut buf = [0u8; MAX_FRAME];
        let len = match self.handler.transfer_data(block_seq, data, &mut buf) {
            Ok(len) => {
                self.transfer = Some(next);
                len
            }
            Err(error) => {
                return self.refuse_transfer_step(
                    src,
                    UdsServiceRequest::TransferData,
                    error,
                    Some(next),
                    now,
                );
            }
        };

        let mut resp: Vec<u8, MAX_FRAME> = Vec::new();
        if resp.push(block_seq).is_err()
            || buf
                .get(..len)
                .is_none_or(|d| resp.extend_from_slice(d).is_err())
        {
            return self.nrc_too_long(src, UdsServiceRequest::TransferData, now);
        }
        self.pos(src, UdsServiceRequest::TransferData, &resp, now)
    }

    fn on_transfer_exit(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        _suppressed: bool,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        if self.transfer.is_none() {
            return self.nrc(
                src,
                UdsServiceRequest::RequestTransferExit,
                H::Error::request_sequence_error(),
                now,
            );
        }

        let parameter_record = frame.payload();

        let mut buf = [0u8; MAX_FRAME];
        let len = match self
            .handler
            .request_transfer_exit(parameter_record, &mut buf)
        {
            Ok(len) => {
                self.transfer = None;
                len
            }
            Err(error) => {
                return self.refuse_transfer_step(
                    src,
                    UdsServiceRequest::RequestTransferExit,
                    error,
                    None,
                    now,
                );
            }
        };

        let Some(data) = buf.get(..len) else {
            return self.nrc_too_long(src, UdsServiceRequest::RequestTransferExit, now);
        };

        self.pos(src, UdsServiceRequest::RequestTransferExit, data, now)
    }

    fn on_file_transfer(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        _suppressed: bool,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let payload = frame.payload();
        if payload.len() < 3 {
            return self.nrc(
                src,
                UdsServiceRequest::RequestFileTransfer,
                H::Error::incorrect_message_length_or_invalid_format(),
                now,
            );
        }

        let operation = payload[0];
        // Bytes 1-2 are file path length (big-endian u16), rest is path
        let path_len = u16::from_be_bytes([payload[1], payload[2]]) as usize;
        // A declared path longer than the request is an incorrect length, not an empty path.
        let Some(path) = payload.get(3..3 + path_len) else {
            return self.nrc(
                src,
                UdsServiceRequest::RequestFileTransfer,
                H::Error::incorrect_message_length_or_invalid_format(),
                now,
            );
        };

        let mut buf = [0u8; MAX_FRAME];
        let len = self
            .handler
            .request_file_transfer(operation, path, &mut buf)
            .map_err(ServerError::Handler)?;

        let Some(data) = buf.get(..len) else {
            return self.nrc_too_long(src, UdsServiceRequest::RequestFileTransfer, now);
        };

        self.pos(src, UdsServiceRequest::RequestFileTransfer, data, now)
    }

    /// ReadMemoryByAddress (0x23).
    ///
    /// The typed codec splits the address and size. A truncated or trailing request is NRC 0x13.
    /// The server reads no memory: the handler writes the data record.
    fn on_read_memory_by_address(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let mut cursor = frame.payload();
        let request = match ReadMemoryByAddressRequest::decode(&mut cursor) {
            Ok(request) if cursor.is_empty() => request,
            _ => {
                return self.nrc(
                    src,
                    UdsServiceRequest::ReadMemoryByAddress,
                    H::Error::incorrect_message_length_or_invalid_format(),
                    now,
                );
            }
        };

        // A zero length nibble leaves the address or the size empty. ISO 14229-1 refuses that as
        // requestOutOfRange, before the hook runs.
        if request.memory_address.is_empty() || request.memory_size.is_empty() {
            return self.nrc(
                src,
                UdsServiceRequest::ReadMemoryByAddress,
                H::Error::request_out_of_range(),
                now,
            );
        }

        let mut buf = [0u8; MAX_FRAME];
        let len = self
            .handler
            .read_memory_by_address(request.memory_address, request.memory_size, &mut buf)
            .map_err(ServerError::Handler)?;

        let Some(data) = buf.get(..len) else {
            return self.nrc_too_long(src, UdsServiceRequest::ReadMemoryByAddress, now);
        };

        self.pos(src, UdsServiceRequest::ReadMemoryByAddress, data, now)
    }

    /// ReadScalingDataByIdentifier (0x24).
    ///
    /// The DID is checked as ReadDataByIdentifier (0x22) checks it: it must be readable in the
    /// active session, and its security level must be unlocked. Both checks run before the
    /// handler, so an undefined or secured DID never reaches it.
    fn on_read_scaling_data(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let &[did_high, did_low] = frame.payload() else {
            return self.nrc(
                src,
                UdsServiceRequest::ReadScalingDataByIdentifier,
                H::Error::incorrect_message_length_or_invalid_format(),
                now,
            );
        };
        let did = u16::from_be_bytes([did_high, did_low]);

        if !self.config.did_readable(did, self.session.session_type) {
            return self.nrc(
                src,
                UdsServiceRequest::ReadScalingDataByIdentifier,
                H::Error::request_out_of_range(),
                now,
            );
        }
        let required_sec = self
            .config
            .find_did(did)
            .map(|d| d.security_level)
            .unwrap_or(0);
        if let Err(nrc) = self.guard_security(required_sec) {
            return self.nrc_raw(
                src,
                UdsServiceRequest::ReadScalingDataByIdentifier,
                nrc,
                now,
            );
        }

        let mut buf = [0u8; MAX_FRAME];
        let len = self
            .handler
            .read_scaling_data(did, &mut buf)
            .map_err(ServerError::Handler)?;

        let mut resp: Vec<u8, MAX_FRAME> = Vec::new();
        if resp.extend_from_slice(&did.to_be_bytes()).is_err()
            || buf
                .get(..len)
                .is_none_or(|d| resp.extend_from_slice(d).is_err())
        {
            return self.nrc_too_long(src, UdsServiceRequest::ReadScalingDataByIdentifier, now);
        }
        self.pos(
            src,
            UdsServiceRequest::ReadScalingDataByIdentifier,
            &resp,
            now,
        )
    }

    /// Authentication (0x29).
    ///
    /// Sub-functions 0x00 to 0x08 are defined. A reserved one (0x09 to 0x7F) is NRC 0x12 here. The
    /// handler gets the sub-function and the raw bytes after it, and the server echoes the
    /// sub-function ahead of the handler's reply.
    fn on_authentication(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        suppressed: bool,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let Some(sub_function) = frame.sub_function_value() else {
            return self.nrc(
                src,
                UdsServiceRequest::Authentication,
                H::Error::incorrect_message_length_or_invalid_format(),
                now,
            );
        };
        if AuthenticationSubFunction::try_from(sub_function).is_err() {
            return self.nrc(
                src,
                UdsServiceRequest::Authentication,
                H::Error::sub_function_not_supported(),
                now,
            );
        }
        let data = frame.payload().get(1..).unwrap_or(&[]);

        let mut buf = [0u8; MAX_FRAME];
        let len = self
            .handler
            .authentication(sub_function, data, &mut buf)
            .map_err(ServerError::Handler)?;

        if suppressed {
            return Ok(());
        }

        let mut resp: Vec<u8, MAX_FRAME> = Vec::new();
        if resp.push(sub_function).is_err()
            || buf
                .get(..len)
                .is_none_or(|d| resp.extend_from_slice(d).is_err())
        {
            return self.nrc_too_long(src, UdsServiceRequest::Authentication, now);
        }
        self.pos(src, UdsServiceRequest::Authentication, &resp, now)
    }

    /// DynamicallyDefineDataIdentifier (0x2C).
    ///
    /// Sub-functions 0x01 to 0x03 are defined. A reserved one (0x00 or 0x04 to 0x7F) is NRC 0x12.
    /// The handler accepts or refuses the definition, and the server sends the positive response,
    /// which echoes the sub-function and the DDID.
    fn on_dynamically_define_data_identifier(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        suppressed: bool,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let payload = frame.payload();
        let Some(sub_function) = frame.sub_function_value() else {
            return self.nrc(
                src,
                UdsServiceRequest::DynamicallyDefineDataIdentifier,
                H::Error::incorrect_message_length_or_invalid_format(),
                now,
            );
        };
        if DataDefinitionType::try_from(sub_function).is_err() {
            return self.nrc(
                src,
                UdsServiceRequest::DynamicallyDefineDataIdentifier,
                H::Error::sub_function_not_supported(),
                now,
            );
        }

        let rest = payload.get(1..).unwrap_or(&[]);
        if rest.len() < 2 {
            return self.nrc(
                src,
                UdsServiceRequest::DynamicallyDefineDataIdentifier,
                H::Error::incorrect_message_length_or_invalid_format(),
                now,
            );
        }
        let ddid = u16::from_be_bytes([rest[0], rest[1]]);

        self.handler
            .dynamically_define_data_identifier(sub_function, ddid, &rest[2..])
            .map_err(ServerError::Handler)?;

        if suppressed {
            return Ok(());
        }
        self.pos(
            src,
            UdsServiceRequest::DynamicallyDefineDataIdentifier,
            &[sub_function, rest[0], rest[1]],
            now,
        )
    }

    /// RequestUpload (0x35).
    ///
    /// The typed codec splits the address and size. The server reads no memory: the handler
    /// decides the whole reply, which the server sends after 0x75.
    fn on_request_upload(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let mut cursor = frame.payload();
        let request = match RequestUploadRequest::decode(&mut cursor) {
            Ok(request) if cursor.is_empty() => request,
            _ => {
                return self.nrc(
                    src,
                    UdsServiceRequest::RequestUpload,
                    H::Error::incorrect_message_length_or_invalid_format(),
                    now,
                );
            }
        };

        // A zero length nibble leaves the address or the size empty. ISO 14229-1 refuses that as
        // requestOutOfRange, before the hook runs.
        if request.memory_address.is_empty() || request.memory_size.is_empty() {
            return self.nrc(
                src,
                UdsServiceRequest::RequestUpload,
                H::Error::request_out_of_range(),
                now,
            );
        }

        let mut buf = [0u8; MAX_FRAME];
        let len = self
            .handler
            .request_upload(
                request.data_format_identifier,
                request.memory_address,
                request.memory_size,
                &mut buf,
            )
            .map_err(ServerError::Handler)?;

        // The upload is open once the hook accepts, so TransferData (0x36) and
        // RequestTransferExit (0x37) pass their sequence check, as after RequestDownload.
        self.transfer = Some(0x01);

        let Some(data) = buf.get(..len) else {
            return self.nrc_too_long(src, UdsServiceRequest::RequestUpload, now);
        };

        self.pos(src, UdsServiceRequest::RequestUpload, data, now)
    }

    /// WriteMemoryByAddress (0x3D).
    ///
    /// The server writes no memory. The handler receives the address, the size and the data
    /// record. The positive response echoes the address-and-length byte, the address and the size.
    fn on_write_memory_by_address(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let mut cursor = frame.payload();
        let request = match WriteMemoryByAddressRequest::decode(&mut cursor) {
            Ok(request) => request,
            Err(_) => {
                return self.nrc(
                    src,
                    UdsServiceRequest::WriteMemoryByAddress,
                    H::Error::incorrect_message_length_or_invalid_format(),
                    now,
                );
            }
        };

        // A zero length nibble leaves the address or the size empty. ISO 14229-1 refuses that as
        // requestOutOfRange, before the hook runs.
        if request.memory_address.is_empty() || request.memory_size.is_empty() {
            return self.nrc(
                src,
                UdsServiceRequest::WriteMemoryByAddress,
                H::Error::request_out_of_range(),
                now,
            );
        }

        self.handler
            .write_memory_by_address(
                request.memory_address,
                request.memory_size,
                request.data_record,
            )
            .map_err(ServerError::Handler)?;

        let mut resp: Vec<u8, MAX_FRAME> = Vec::new();
        if resp
            .push(request.address_and_length_format_identifier)
            .is_err()
            || resp.extend_from_slice(request.memory_address).is_err()
            || resp.extend_from_slice(request.memory_size).is_err()
        {
            return self.nrc_too_long(src, UdsServiceRequest::WriteMemoryByAddress, now);
        }
        self.pos(src, UdsServiceRequest::WriteMemoryByAddress, &resp, now)
    }

    /// SecuredDataTransmission (0x84).
    ///
    /// The typed codec checks the envelope's signature length, and a mismatch is NRC 0x13. The
    /// handler gets the raw bytes after the SID and decides the whole reply, which the server
    /// sends after 0xC4.
    fn on_secured_data_transmission(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let payload = frame.payload();
        let mut cursor = payload;
        if SecuredDataTransmissionRequest::decode(&mut cursor).is_err() {
            return self.nrc(
                src,
                UdsServiceRequest::SecuredDataTransmission,
                H::Error::incorrect_message_length_or_invalid_format(),
                now,
            );
        }

        let mut buf = [0u8; MAX_FRAME];
        let len = self
            .handler
            .secured_data_transmission(payload, &mut buf)
            .map_err(ServerError::Handler)?;

        let Some(data) = buf.get(..len) else {
            return self.nrc_too_long(src, UdsServiceRequest::SecuredDataTransmission, now);
        };

        self.pos(src, UdsServiceRequest::SecuredDataTransmission, data, now)
    }

    /// ResponseOnEvent (0x86).
    ///
    /// Bit 6 of the sub-function byte is the storeEvent flag, and bits 0 to 5 are the event type.
    /// Types 0x02 and 0x0A to 0x3F are reserved (NRC 0x12). The positive response echoes the event
    /// type without bit 6, and the handler writes the rest.
    fn on_response_on_event(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        suppressed: bool,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let Some(sub_function) = frame.sub_function_value() else {
            return self.nrc(
                src,
                UdsServiceRequest::ResponseOnEvent,
                H::Error::incorrect_message_length_or_invalid_format(),
                now,
            );
        };
        let event_type = sub_function & ResponseOnEventType::EVENT_TYPE_MASK;
        if ResponseOnEventType::try_from(event_type).is_err() {
            return self.nrc(
                src,
                UdsServiceRequest::ResponseOnEvent,
                H::Error::sub_function_not_supported(),
                now,
            );
        }

        // Each event type has its own parameter record, which the typed codec reads. A record
        // that is cut short, or a fixed one followed by more bytes, is an incorrect length.
        let mut cursor = frame.payload();
        if ResponseOnEventRequest::decode(&mut cursor).is_err() || !cursor.is_empty() {
            return self.nrc(
                src,
                UdsServiceRequest::ResponseOnEvent,
                H::Error::incorrect_message_length_or_invalid_format(),
                now,
            );
        }
        let data = frame.payload().get(1..).unwrap_or(&[]);

        let mut buf = [0u8; MAX_FRAME];
        let len = self
            .handler
            .response_on_event(sub_function, data, &mut buf)
            .map_err(ServerError::Handler)?;

        if suppressed {
            return Ok(());
        }

        let mut resp: Vec<u8, MAX_FRAME> = Vec::new();
        if resp.push(event_type).is_err()
            || buf
                .get(..len)
                .is_none_or(|d| resp.extend_from_slice(d).is_err())
        {
            return self.nrc_too_long(src, UdsServiceRequest::ResponseOnEvent, now);
        }
        self.pos(src, UdsServiceRequest::ResponseOnEvent, &resp, now)
    }

    /// LinkControl (0x87).
    ///
    /// Types 0x01 to 0x03 and the manufacturer or supplier range 0x40 to 0x7E are accepted. Other
    /// values are NRC 0x12. The positive response echoes the type, and the handler writes the rest.
    fn on_link_control(
        &mut self,
        src: &NodeAddress,
        frame: &UdsFrame<'_>,
        suppressed: bool,
        now: Instant,
    ) -> Result<(), ServerError<H::Error>> {
        let Some(link_control_type) = frame.sub_function_value() else {
            return self.nrc(
                src,
                UdsServiceRequest::LinkControl,
                H::Error::incorrect_message_length_or_invalid_format(),
                now,
            );
        };
        let link_type = LinkControlType::try_from(link_control_type).ok();
        if link_type.is_none() && !matches!(link_control_type, 0x40..=0x7E) {
            return self.nrc(
                src,
                UdsServiceRequest::LinkControl,
                H::Error::sub_function_not_supported(),
                now,
            );
        }
        let data = frame.payload().get(1..).unwrap_or(&[]);

        // Type 0x01 carries a one-byte linkControlModeIdentifier and type 0x02 a three-byte
        // linkRecord. Missing or extra bytes are an incorrect length.
        // shortcut: type 0x03 and the manufacturer range 0x40 to 0x7E keep any record, because
        // the codec's transition-mode request does not match the ISO layout. Check it first.
        let mut cursor = data;
        let record_ok = match link_type {
            Some(LinkControlType::VerifyModeTransitionWithFixedParameter) => {
                VerifyModeTransitionWithFixedParameterRequest::decode(&mut cursor).is_ok()
            }
            Some(LinkControlType::VerifyModeTransitionWithSpecificParameter) => {
                VerifyModeTransitionWithSpecificParameterRequest::decode(&mut cursor).is_ok()
            }
            _ => {
                cursor = &[];
                true
            }
        };
        if !record_ok || !cursor.is_empty() {
            return self.nrc(
                src,
                UdsServiceRequest::LinkControl,
                H::Error::incorrect_message_length_or_invalid_format(),
                now,
            );
        }

        let mut buf = [0u8; MAX_FRAME];
        let len = self
            .handler
            .link_control(link_control_type, data, &mut buf)
            .map_err(ServerError::Handler)?;

        if suppressed {
            return Ok(());
        }

        let mut resp: Vec<u8, MAX_FRAME> = Vec::new();
        if resp.push(link_control_type).is_err()
            || buf
                .get(..len)
                .is_none_or(|d| resp.extend_from_slice(d).is_err())
        {
            return self.nrc_too_long(src, UdsServiceRequest::LinkControl, now);
        }
        self.pos(src, UdsServiceRequest::LinkControl, &resp, now)
    }

    // endregion: Service handlers

    // region: Periodic dispatch

    fn dispatch_periodic(&mut self, now: Instant) -> Result<(), ServerError<H::Error>> {
        let mut due: Vec<(u16, NodeAddress), MAX_PERIODIC> = Vec::new();
        self.periodic.collect_due(now, &mut due);

        for (did, client) in &due {
            let mut data_buf = [0u8; MAX_FRAME];
            let len = self
                .handler
                .read_did(*did, &mut data_buf)
                .map_err(ServerError::Handler)?;

            // [periodic_data_identifier (1 byte), data_record (n bytes)]
            let did_low = (*did & 0xFF) as u8;
            let mut frame = Vec::new();
            // Unsolicited, so there is no request to answer with NRC 0x14.
            if frame.push(did_low).is_err()
                || data_buf
                    .get(..len)
                    .is_none_or(|d| frame.extend_from_slice(d).is_err())
            {
                return Err(ServerError::ResponseTooLong);
            }

            self.enqueue(client.clone(), frame)?;
            self.periodic.advance(*did, client, now);
        }

        Ok(())
    }

    // endregion: Periodic dispatch
}

// endregion: UdsServer
