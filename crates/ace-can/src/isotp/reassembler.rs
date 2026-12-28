use ace_core::clock::{Duration, Instant};

use crate::constants::NIBBLE_MASK;
use crate::error::IsoTpError;
use crate::isotp::address::IsoTpAddressingMode;
use crate::isotp::pci::{FlowStatus, PciFrame};

// region: ReassemblerConfig

/// Configuration for an ISO-TP reassembler session.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct ReassemblerConfig {
    pub addressing_mode: IsoTpAddressingMode,
    /// Block size to advertise in flow control frames.
    /// 0 = send all consecutive frames without waiting.
    pub block_size: u8,
    /// Minimum separation time to advertise in flow control frames (ms).
    pub st_min: u8,
    /// Byte used by [`Reassembler::pad`] to pad flow control frames. `None` (the default)
    /// leaves them at their natural length.
    pub padding: Option<u8>,
    /// N_Cr: how long to wait for the next consecutive frame. ISO 15765-2 default 1000 ms.
    /// Used only by [`Reassembler::feed_at`] and [`Reassembler::poll_timeout`].
    pub n_cr: Duration,
}

impl ReassemblerConfig {
    pub fn new(addressing_mode: IsoTpAddressingMode) -> Self {
        Self {
            addressing_mode,
            block_size: 0,
            st_min: 0,
            padding: None,
            n_cr: Duration::from_millis(1_000),
        }
    }
}

// endregion: ReassemblerConfig

// region: ReassemblerState

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
enum ReassemblerState {
    Idle,
    Active {
        total_len: u32,
        received: usize,
        next_sequence: u8,

        /// Consecutive frames still permitted before the sender must wait for another
        /// flow control.
        ///
        /// Counted down from the configured block size. Without this the reassembler
        /// advertised a block size in the flow control it sent and then never sent
        /// another, so any sender honouring that block size waited forever.
        block_remaining: u8,
    },
}

// endregion: ReassemblerState

// region: ReassembleResult

/// Outcome of feeding PCI bytes to the reassembler.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ReassembleResult {
    /// Frame consumed, message not yet complete.
    InProgress,
    /// Message is complete - `len` bytes are valid in the buffer.
    Complete { len: usize },
    /// First frame received - caller must send this FC on the wire.
    ///
    /// The status is overflow (0x32) when the message is larger than the buffer. The
    /// reassembler is then idle and the sender is expected to abort.
    ///
    /// Contains raw PCI bytes only (3 bytes, no address prefix).
    /// For extended/mixed addressing the caller prepends N_TA or N_AE
    /// before putting the frame on the wire.
    FlowControl { frame: [u8; 3], len: usize },
    /// New first frame arrived mid-session - previous session abandoned.
    /// Caller must send this FC on the wire.
    SessionAborted {
        flow_control: [u8; 3],
        fc_len: usize,
    },
}

// endregion: ReassembleResult

// region: Reassembler

/// Stateful ISO-TP reassembler.
///
/// Operates on raw PCI bytes - the caller strips the addressing prefix byte
/// (N_TA for extended, N_AE for mixed) before calling `feed`. Flow control
/// frames returned contain raw PCI bytes only - the caller prepends the
/// address prefix byte before putting them on the wire.
///
/// Buffer size `N` must be large enough to hold the complete reassembled
/// message. For classic CAN ISO-TP the maximum is 4095 bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Reassembler<const MAX_FRAME: usize> {
    core: ReassemblerCore,
    buf: [u8; MAX_FRAME],
}

/// All of [`Reassembler`] but the buffer, which every method that needs it takes as a slice. This
/// compiles the logic once, not once per buffer size.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub(super) struct ReassemblerCore {
    config: ReassemblerConfig,
    state: ReassemblerState,
    /// N_Cr: the next consecutive frame must arrive by then. Set by `feed_at`.
    cr_deadline: Option<Instant>,
    /// Whether `feed` applies the classic CAN length rules. See
    /// [`Reassembler::with_strict_classic_dlc`].
    pub(super) strict_classic_dlc: bool,
}

impl<const MAX_FRAME: usize> Reassembler<MAX_FRAME> {
    pub fn new(config: ReassemblerConfig) -> Self {
        Self {
            core: ReassemblerCore::new(config),
            buf: [0; MAX_FRAME],
        }
    }

    /// Applies the classic CAN (8-byte frame) length rules of ISO 15765-2 to every received
    /// frame. Off by default.
    ///
    /// By default the reassembler trusts the PCI lengths and accepts the CAN FD forms on any
    /// frame length. With this set, `feed` refuses with [`IsoTpError::InvalidLength`], leaving
    /// any reception in progress untouched:
    ///
    /// - a frame longer than a classic frame (8 bytes less the addressing byte),
    /// - a single frame with SF_DL 0 (the CAN FD escape) or above 7 (6 with an addressing byte),
    /// - a first frame shorter than the full classic frame, or with FF_DL below 8 (7 with an
    ///   addressing byte), which includes the CAN FD escape (FF_DL 0).
    ///
    /// ISO 15765-2 has a receiver ignore such frames. Consecutive frames are not checked (a short
    /// consecutive frame that is not the last one is still accepted). Use it only on classic CAN.
    ///
    /// A reception in progress continues after `InvalidLength`, see [`Self::is_idle`].
    pub fn with_strict_classic_dlc(mut self, strict: bool) -> Self {
        self.core.strict_classic_dlc = strict;
        self
    }

    /// Whether no segmented message is being received.
    pub const fn is_idle(&self) -> bool {
        self.core.is_idle()
    }

    /// Resets to idle, discarding any in-progress session.
    pub fn reset(&mut self) {
        self.core.reset()
    }

    /// Fails with `TimeoutNCr` when the next consecutive frame is overdue, and ends the session.
    ///
    /// Expiry is `now >= deadline`. Only sessions fed with [`Self::feed_at`] have a deadline.
    pub fn poll_timeout(&mut self, now: Instant) -> Result<(), IsoTpError> {
        self.core.poll_timeout(now)
    }

    /// Like [`Self::feed`], with the clock: a frame that arrives after the N_Cr deadline ends the
    /// session with `TimeoutNCr`, and every first or consecutive frame restarts the timer.
    pub fn feed_at(
        &mut self,
        pci_bytes: &[u8],
        now: Instant,
    ) -> Result<ReassembleResult, IsoTpError> {
        self.core.feed_at(&mut self.buf, pci_bytes, now)
    }

    /// Pads a flow control frame of `len` bytes in `frame` with the configured padding byte up to
    /// the full classic frame length (8 bytes less the addressing prefix), and returns the new
    /// length. With no padding configured, or a frame already that long, the length is unchanged.
    ///
    /// Call it on the frame buffer the caller built, before the address prefix is added.
    pub fn pad(&self, frame: &mut [u8], len: usize) -> Result<usize, IsoTpError> {
        self.core.pad(frame, len)
    }

    /// Returns the reassembled message bytes after a `Complete` result.
    /// Returns `None` if reassembly is still in progress or `len` exceeds the buffer.
    pub fn message(&self, len: usize) -> Option<&[u8]> {
        self.core.message(&self.buf, len)
    }

    /// Feeds raw PCI bytes into the reassembler.
    ///
    /// The caller must strip the addressing prefix byte before calling this
    /// function - byte 0 of `pci_bytes` must be the PCI byte.
    pub fn feed(&mut self, pci_bytes: &[u8]) -> Result<ReassembleResult, IsoTpError> {
        self.core.feed(&mut self.buf, pci_bytes)
    }
}

impl ReassemblerCore {
    pub(super) fn new(config: ReassemblerConfig) -> Self {
        Self {
            config,
            state: ReassemblerState::Idle,
            cr_deadline: None,
            strict_classic_dlc: false,
        }
    }

    pub(super) const fn is_idle(&self) -> bool {
        matches!(self.state, ReassemblerState::Idle)
    }

    /// When [`Self::poll_timeout`] reports a timeout.
    pub(super) const fn next_poll_at(&self) -> Option<Instant> {
        self.cr_deadline
    }

    /// Restarts N_Cr: the flow control the sender waits for goes out at `now`.
    pub(super) fn flow_control_sent(&mut self, now: Instant) {
        if !self.is_idle() {
            self.cr_deadline = Some(now + self.config.n_cr);
        }
    }

    /// The classic CAN length rules of [`Reassembler::with_strict_classic_dlc`].
    fn check_classic_dlc(&self, pci_bytes: &[u8]) -> Result<(), IsoTpError> {
        // Bytes left for PCI and data in an 8-byte frame after the addressing byte.
        let frame_len = 8 - self.config.addressing_mode.pci_offset();
        if pci_bytes.len() > frame_len {
            return Err(IsoTpError::InvalidLength);
        }
        let Some(&pci) = pci_bytes.first() else {
            // Too short for any PCI: `PciFrame::parse` reports it.
            return Ok(());
        };
        let valid = match pci >> 4 {
            // Single frame: SF_DL in the low nibble, 0 being the CAN FD escape.
            0x0 => (1..frame_len).contains(&usize::from(pci & 0x0F)),
            // First frame: fills the frame, and announces more than one single frame holds.
            0x1 => {
                let ff_dl = (usize::from(pci & 0x0F) << 8)
                    | usize::from(pci_bytes.get(1).copied().unwrap_or(0));
                pci_bytes.len() == frame_len && ff_dl >= frame_len
            }
            _ => true,
        };
        if valid {
            Ok(())
        } else {
            Err(IsoTpError::InvalidLength)
        }
    }

    /// Builds a continue-to-send flow control carrying this reassembler's block size
    /// and separation time.
    ///
    /// Shared by the first frame and every block boundary, so the block size a receiver
    /// advertises cannot drift from the one it enforces.
    fn continue_to_send(&self) -> Result<[u8; 3], IsoTpError> {
        let fc_pci = PciFrame::FlowControl {
            status: FlowStatus::ContinueToSend,
            block_size: self.config.block_size,
            st_min: self.config.st_min,
        };

        let mut fc_buf = [0u8; 3];
        fc_pci.encode_header(&mut fc_buf)?;

        Ok(fc_buf)
    }

    pub(super) fn reset(&mut self) {
        self.state = ReassemblerState::Idle;
        self.cr_deadline = None;
    }

    pub(super) fn poll_timeout(&mut self, now: Instant) -> Result<(), IsoTpError> {
        if self.cr_deadline.is_some_and(|d| now >= d) {
            self.reset();
            return Err(IsoTpError::TimeoutNCr);
        }
        Ok(())
    }

    pub(super) fn feed_at(
        &mut self,
        buf: &mut [u8],
        pci_bytes: &[u8],
        now: Instant,
    ) -> Result<ReassembleResult, IsoTpError> {
        self.poll_timeout(now)?;
        let result = self.feed(buf, pci_bytes);
        self.cr_deadline = match self.state {
            // A rejected frame is not the awaited consecutive frame: keep the running N_Cr, so
            // invalid traffic cannot hold a reception open forever.
            ReassemblerState::Active { .. } if result.is_err() => self.cr_deadline,
            ReassemblerState::Active { .. } => Some(now + self.config.n_cr),
            ReassemblerState::Idle => None,
        };
        result
    }

    pub(super) fn pad(&self, frame: &mut [u8], len: usize) -> Result<usize, IsoTpError> {
        let Some(byte) = self.config.padding else {
            return Ok(len);
        };
        let target = 8 - self.config.addressing_mode.pci_offset();
        if len >= target {
            return Ok(len);
        }
        let Some(tail) = frame.get_mut(len..target) else {
            return Err(IsoTpError::FrameTooShort {
                actual: frame.len(),
            });
        };
        tail.fill(byte);
        Ok(target)
    }

    pub(super) fn message<'a>(&self, buf: &'a [u8], len: usize) -> Option<&'a [u8]> {
        match &self.state {
            ReassemblerState::Idle => buf.get(..len),
            ReassemblerState::Active { .. } => None,
        }
    }

    pub(super) fn feed(
        &mut self,
        buf: &mut [u8],
        pci_bytes: &[u8],
    ) -> Result<ReassembleResult, IsoTpError> {
        if self.strict_classic_dlc {
            self.check_classic_dlc(pci_bytes)?;
        }
        let pci = PciFrame::parse(pci_bytes)?;

        match pci {
            // region: Single Frame
            PciFrame::SingleFrame { len, data } => {
                let len = len as usize;
                if len == 0 {
                    return Err(IsoTpError::EmptySingleFrame);
                }
                if len > buf.len() {
                    return Err(IsoTpError::PayloadTooLarge);
                }
                // The PCI promises `len` bytes. A frame that carries fewer must not
                // complete a message, or the missing bytes come from an earlier one.
                if data.len() < len {
                    return Err(IsoTpError::FrameTooShort { actual: data.len() });
                }
                buf[..len].copy_from_slice(&data[..len]);
                self.state = ReassemblerState::Idle;
                Ok(ReassembleResult::Complete { len })
            }
            // endregion: Single Frame

            // region: First Frame
            PciFrame::FirstFrame { total_len, data } => {
                let total = total_len as usize;
                if total == 0 {
                    return Err(IsoTpError::InvalidLength);
                }
                // A first frame announces a message that does not fit in one frame. One that
                // fits in a single frame is malformed (ISO 15765-2). The frame has the same
                // length as the single frame it would have been: one PCI byte, or two above
                // 8 bytes (CAN FD).
                let single_frame_capacity = match pci_bytes.len() {
                    n if n <= 8 => n - 1,
                    n => n - 2,
                };
                if total <= single_frame_capacity {
                    return Err(IsoTpError::InvalidLength);
                }

                // A message larger than the buffer is refused on the wire with flow control
                // status overflow (0x32), so the sender stops, and any session in progress is
                // dropped.
                if total > buf.len() {
                    self.state = ReassemblerState::Idle;
                    let mut fc_buf = [0u8; 3];
                    PciFrame::FlowControl {
                        status: FlowStatus::Overflow,
                        block_size: 0,
                        st_min: 0,
                    }
                    .encode_header(&mut fc_buf)?;
                    return Ok(ReassembleResult::FlowControl {
                        frame: fc_buf,
                        len: 3,
                    });
                }

                let was_active = matches!(self.state, ReassemblerState::Active { .. });

                let copy_len = data.len().min(total).min(buf.len());
                buf[..copy_len].copy_from_slice(&data[..copy_len]);

                self.state = ReassemblerState::Active {
                    total_len,
                    received: copy_len,
                    next_sequence: 1,
                    block_remaining: self.config.block_size,
                };

                let fc_buf = self.continue_to_send()?;

                if was_active {
                    Ok(ReassembleResult::SessionAborted {
                        flow_control: fc_buf,
                        fc_len: 3,
                    })
                } else {
                    Ok(ReassembleResult::FlowControl {
                        frame: fc_buf,
                        len: 3,
                    })
                }
            }
            // endregion: First Frame

            // region: Consecutive Frame
            PciFrame::ConsecutiveFrame {
                sequence_number,
                data,
            } => {
                let (total_len, received, next_sequence, block_remaining) = match &self.state {
                    ReassemblerState::Active {
                        total_len,
                        received,
                        next_sequence,
                        block_remaining,
                    } => (*total_len, *received, *next_sequence, *block_remaining),
                    ReassemblerState::Idle => return Err(IsoTpError::UnexpectedConsecutiveFrame),
                };

                if sequence_number != next_sequence {
                    self.reset();
                    return Err(IsoTpError::SequenceError {
                        expected: next_sequence,
                        actual: sequence_number,
                    });
                }

                let total = total_len as usize;
                // Both ends hold by construction: `total` was checked against the buffer.
                let free = buf.get_mut(received..total).unwrap_or_default();
                let copy_len = data.len().min(free.len());
                for (to, from) in free.iter_mut().zip(data) {
                    *to = *from;
                }

                let new_received = received + copy_len;
                let new_sequence = (next_sequence + 1) & NIBBLE_MASK;

                if new_received >= total {
                    // Completion wins over a block boundary: there is nothing left to
                    // authorise, so no further flow control is due.
                    self.state = ReassemblerState::Idle;
                    return Ok(ReassembleResult::Complete { len: total });
                }

                // A block size of zero means "send everything without further flow
                // control", so the counter is only meaningful above zero.
                let block_exhausted = self.config.block_size > 0 && block_remaining <= 1;

                self.state = ReassemblerState::Active {
                    total_len,
                    received: new_received,
                    next_sequence: new_sequence,
                    block_remaining: if block_exhausted {
                        self.config.block_size
                    } else {
                        block_remaining.saturating_sub(1)
                    },
                };

                if block_exhausted {
                    // The block the last flow control authorised is used up. ISO 15765-2
                    // requires a new flow control here; the sender is blocked until it
                    // arrives.
                    return Ok(ReassembleResult::FlowControl {
                        frame: self.continue_to_send()?,
                        len: 3,
                    });
                }

                Ok(ReassembleResult::InProgress)
            }
            // endregion: Consecutive Frame

            // FC received by reassembler is unexpected
            PciFrame::FlowControl { .. } => Err(IsoTpError::UnknownFrameType(0x3)),
        }
    }
}

// endregion: Reassembler
