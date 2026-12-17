use ace_core::clock::{Duration, Instant};

use crate::error::IsoTpError;
use crate::isotp::address::IsoTpAddressingMode;
use crate::isotp::pci::{FlowStatus, PciFrame};

// region: SegmenterConfig

/// Configuration for an ISO-TP segmenter session.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct SegmenterConfig {
    pub addressing_mode: IsoTpAddressingMode,

    /// Length of the whole CAN frame - 8 for classic CAN, up to 64 for CAN FD. With extended or
    /// mixed addressing it includes the address byte the caller adds, so the segmenter writes at
    /// most one byte less.
    pub max_frame_data_len: usize,

    /// Byte used to pad each frame up to the full frame length. `None` (the default) sends
    /// frames at their natural length.
    pub padding: Option<u8>,

    /// N_As: how long a frame may wait for its bus confirmation. ISO 15765-2 default 1000 ms.
    /// Used only by [`Segmenter::next_frame_at`].
    pub n_as: Duration,

    /// N_Bs: how long to wait for flow control after a first frame or the end of a block.
    /// ISO 15765-2 default 1000 ms. Used only by the `_at` methods.
    pub n_bs: Duration,
}

impl SegmenterConfig {
    pub fn classic(addressing_mode: IsoTpAddressingMode) -> Self {
        Self {
            addressing_mode,
            max_frame_data_len: 8,
            padding: None,
            n_as: Duration::from_millis(1_000),
            n_bs: Duration::from_millis(1_000),
        }
    }

    pub fn fd(addressing_mode: IsoTpAddressingMode) -> Self {
        Self {
            addressing_mode,
            max_frame_data_len: 64,
            padding: None,
            n_as: Duration::from_millis(1_000),
            n_bs: Duration::from_millis(1_000),
        }
    }
}

// endregion: SegmenterConfig

// region: SegmenterState

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
enum SegmenterState {
    Idle,

    WaitingForFlowControl {
        next_sequence: u8,
        sent: usize,
        /// WAIT flow controls received since the last first frame or ContinueToSend.
        waits: u8,
    },

    Sending {
        next_sequence: u8,
        sent: usize,
        /// 0 = send all remaining without waiting.
        block_remaining: u8,
        st_min: u8,
    },
}

// endregion: SegmenterState

// region: SegmentResult

/// Outcome of calling [`Segmenter::next_frame`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum SegmentResult {
    /// Raw PCI bytes written into `out_buf` - `len` bytes are valid.
    ///
    /// For extended/mixed addressing the caller prepends N_TA or N_AE
    /// before putting the frame on the wire.
    Frame { len: usize },

    /// All frames sent - session complete.
    Complete,

    /// Waiting for flow control - call [`Segmenter::handle_flow_control`]
    /// before calling [`Segmenter::next_frame`] again.
    WaitForFlowControl,

    /// The receiver's STmin has not yet passed. Only [`Segmenter::next_frame_at`] returns this.
    /// Call it again at `ready_at` or later.
    WaitForSeparation { ready_at: Instant },
}

// endregion: SegmentResult

// region: Segmenter

/// Stateful ISO-TP segmenter.
///
/// Produces raw PCI bytes - the caller prepends the addressing prefix byte
/// (N_TA for extended, N_AE for mixed) before putting each frame on the wire.
///
/// `handle_flow_control` similarly expects raw PCI bytes - the caller strips
/// the addressing prefix byte before passing to this function.
///
/// `next_frame` and `handle_flow_control` take no clock, so they neither enforce the receiver's
/// STmin nor run timers: the caller honours the inter-frame delay. The `_at` variants
/// ([`Self::next_frame_at`], [`Self::handle_flow_control_at`], [`Self::frame_confirmed`],
/// [`Self::poll_timeout`]) take the current `Instant` and enforce STmin and the N_As and N_Bs
/// timers.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Segmenter<const ISOTP_MAX_FRAME: usize> {
    config: SegmenterConfig,
    payload: heapless::Vec<u8, ISOTP_MAX_FRAME>,
    state: SegmenterState,
    timing: SegmenterTiming,
    /// WAIT flow controls accepted in a row. `None` accepts any number.
    max_wait_frames: Option<u8>,
}

/// Deadlines used by the `_at` methods.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
struct SegmenterTiming {
    /// N_As: the last frame must be confirmed by then.
    tx_deadline: Option<Instant>,
    /// N_Bs: flow control must have arrived by then.
    fc_deadline: Option<Instant>,
    /// STmin: the next consecutive frame may not go out before this.
    next_cf_at: Option<Instant>,
}

/// Decodes an STmin byte. 0x00 to 0x7F is milliseconds and 0xF1 to 0xF9 is 100 to 900
/// microseconds. Reserved values are read as the longest legal value, 127 ms, as ISO 15765-2
/// tells a sender to do.
fn st_min_duration(raw: u8) -> Duration {
    match raw {
        0x00..=0x7F => Duration::from_millis(u64::from(raw)),
        0xF1..=0xF9 => Duration::from_micros(u64::from(raw - 0xF0) * 100),
        _ => Duration::from_millis(127),
    }
}

impl<const ISOTP_MAX_FRAME: usize> Segmenter<ISOTP_MAX_FRAME> {
    pub fn new(config: SegmenterConfig) -> Self {
        Self {
            config,
            payload: heapless::Vec::new(),
            state: SegmenterState::Idle,
            timing: SegmenterTiming::default(),
            max_wait_frames: None,
        }
    }

    /// Whether no transfer is in progress: nothing was started, the last frame went out, or the
    /// transfer ended (reset, error, timeout).
    pub const fn is_idle(&self) -> bool {
        matches!(self.state, SegmenterState::Idle)
    }

    /// Whether the transfer is waiting for the receiver's flow control (after the first frame,
    /// at the end of a block, or after a WAIT).
    pub const fn is_waiting_for_flow_control(&self) -> bool {
        matches!(self.state, SegmenterState::WaitingForFlowControl { .. })
    }

    /// The raw STmin byte of the last ContinueToSend flow control, while consecutive frames are
    /// being sent. `None` before the first frame, while waiting for flow control and when idle.
    ///
    /// For callers that pace frames themselves with [`Self::next_frame`]. ISO 15765-2 encoding:
    /// 0x00 to 0x7F milliseconds, 0xF1 to 0xF9 100 to 900 microseconds, other values reserved.
    pub const fn peer_st_min(&self) -> Option<u8> {
        match self.state {
            SegmenterState::Sending { sent, st_min, .. } if sent > 0 => Some(st_min),
            _ => None,
        }
    }

    /// Limits how many WAIT flow controls in a row the receiver may send.
    ///
    /// A sender-side safeguard beyond ISO 15765-2, which limits WAITs on the receiver (N_WFTmax)
    /// and protects the sender only through N_Bs: a receiver that keeps sending WAIT within N_Bs
    /// would otherwise hold the transfer forever. The count restarts with every first
    /// frame and every ContinueToSend. One WAIT more than `max` ends the transfer with
    /// [`IsoTpError::WaitLimit`]; `0` refuses the first WAIT. Without this call any number of
    /// WAITs is accepted, as before.
    pub fn with_max_wait_frames(mut self, max: u8) -> Self {
        self.max_wait_frames = Some(max);
        self
    }

    /// Begins a new segmentation session with the given payload.
    pub fn start(&mut self, payload: &[u8]) -> Result<(), IsoTpError> {
        if payload.is_empty() {
            return Err(IsoTpError::InvalidLength);
        }

        if payload.len() > ISOTP_MAX_FRAME {
            return Err(IsoTpError::PayloadTooLarge);
        }

        if payload.len() > u32::MAX as usize {
            return Err(IsoTpError::PayloadTooLarge);
        }

        self.payload.clear();
        self.payload
            .extend_from_slice(payload)
            .map_err(|_| IsoTpError::PayloadTooLarge)?;

        self.state = SegmenterState::Sending {
            next_sequence: 1,
            sent: 0,
            block_remaining: 0,
            st_min: 0,
        };

        Ok(())
    }

    /// Resets to idle, discarding any active session.
    pub fn reset(&mut self) {
        self.payload.clear();
        self.state = SegmenterState::Idle;
        self.timing = SegmenterTiming::default();
    }

    /// Fails with `TimeoutNAs` or `TimeoutNBs` when a deadline has passed, and ends the session.
    ///
    /// Expiry is `now >= deadline`.
    pub fn poll_timeout(&mut self, now: Instant) -> Result<(), IsoTpError> {
        if self.timing.tx_deadline.is_some_and(|d| now >= d) {
            self.reset();
            return Err(IsoTpError::TimeoutNAs);
        }
        if self.timing.fc_deadline.is_some_and(|d| now >= d) {
            self.reset();
            return Err(IsoTpError::TimeoutNBs);
        }
        Ok(())
    }

    /// Reports that the bus confirmed the last frame, which stops the N_As timer. While a flow
    /// control is awaited, N_Bs starts from this moment.
    pub fn frame_confirmed(&mut self, now: Instant) {
        self.timing.tx_deadline = None;
        if self.timing.fc_deadline.is_some() {
            self.timing.fc_deadline = Some(now + self.config.n_bs);
        }
    }

    /// Like [`Self::handle_flow_control`], and restarts or stops the N_Bs timer. A WAIT flow
    /// control restarts it. Clear to send stops it and takes the STmin from the frame.
    pub fn handle_flow_control_at(
        &mut self,
        pci_bytes: &[u8],
        now: Instant,
    ) -> Result<(), IsoTpError> {
        self.poll_timeout(now)?;
        self.handle_flow_control(pci_bytes)?;
        match self.state {
            SegmenterState::WaitingForFlowControl { .. } => {
                self.timing.fc_deadline = Some(now + self.config.n_bs);
            }
            _ => {
                self.timing.fc_deadline = None;
                // STmin spaces consecutive frames from each other. The first one after a flow
                // control may go at once.
                // shortcut: ISO 15765-2 may also space the first one from the flow control.
                self.timing.next_cf_at = None;
            }
        }
        Ok(())
    }

    /// Like [`Self::next_frame`], with the clock: it enforces the N_As and N_Bs timeouts and
    /// the receiver's STmin.
    ///
    /// Call [`Self::frame_confirmed`] when the bus confirms each frame, or N_As expires.
    pub fn next_frame_at(
        &mut self,
        out_buf: &mut [u8],
        now: Instant,
    ) -> Result<SegmentResult, IsoTpError> {
        self.poll_timeout(now)?;

        if let (SegmenterState::Sending { .. }, Some(ready_at)) =
            (&self.state, self.timing.next_cf_at)
            && now < ready_at
        {
            return Ok(SegmentResult::WaitForSeparation { ready_at });
        }

        let st_min = match self.state {
            SegmenterState::Sending { st_min, .. } => st_min,
            _ => 0,
        };

        let result = self.next_frame(out_buf)?;
        if matches!(result, SegmentResult::Frame { .. }) {
            self.timing.tx_deadline = Some(now + self.config.n_as);
            match self.state {
                SegmenterState::WaitingForFlowControl { .. } => {
                    self.timing.fc_deadline = Some(now + self.config.n_bs);
                    self.timing.next_cf_at = None;
                }
                SegmenterState::Sending { .. } => {
                    self.timing.next_cf_at = Some(now + st_min_duration(st_min));
                }
                SegmenterState::Idle => {
                    self.timing.fc_deadline = None;
                    self.timing.next_cf_at = None;
                }
            }
        }
        Ok(result)
    }

    /// Pads a frame of `len` bytes with the configured padding byte up to the full frame
    /// length, and returns the new length. A frame already that long is returned unchanged.
    fn pad(&self, out_buf: &mut [u8], len: usize) -> Result<usize, IsoTpError> {
        let Some(byte) = self.config.padding else {
            return Ok(len);
        };
        let target = self
            .config
            .max_frame_data_len
            .saturating_sub(self.config.addressing_mode.pci_offset());
        if len >= target {
            return Ok(len);
        }
        let Some(tail) = out_buf.get_mut(len..target) else {
            return Err(IsoTpError::FrameTooShort {
                actual: out_buf.len(),
            });
        };
        tail.fill(byte);
        Ok(target)
    }

    /// Handles an incoming flow control frame from the receiver.
    ///
    /// `pci_bytes` must be raw PCI bytes - the caller strips the addressing
    /// prefix byte before passing to this function.
    pub fn handle_flow_control(&mut self, pci_bytes: &[u8]) -> Result<(), IsoTpError> {
        let pci = PciFrame::parse(pci_bytes)?;

        let (next_sequence, sent, waits) = match &self.state {
            SegmenterState::WaitingForFlowControl {
                next_sequence,
                sent,
                waits,
            } => (*next_sequence, *sent, *waits),
            _ => return Err(IsoTpError::UnknownFrameType(0x3)),
        };

        match pci {
            PciFrame::FlowControl {
                status,
                block_size,
                st_min,
            } => match status {
                FlowStatus::ContinueToSend => {
                    self.state = SegmenterState::Sending {
                        next_sequence,
                        sent,
                        block_remaining: block_size,
                        st_min,
                    };
                    Ok(())
                }
                FlowStatus::Wait => {
                    if self.max_wait_frames.is_some_and(|max| waits >= max) {
                        self.reset();
                        return Err(IsoTpError::WaitLimit);
                    }
                    self.state = SegmenterState::WaitingForFlowControl {
                        next_sequence,
                        sent,
                        waits: waits.saturating_add(1),
                    };
                    Ok(())
                }
                FlowStatus::Overflow => {
                    self.reset();
                    Err(IsoTpError::PayloadTooLarge)
                }
            },
            _ => Err(IsoTpError::UnknownFrameType(0x0)),
        }
    }

    /// Writes the next ISO-TP frame as raw PCI bytes into `out_buf`.
    ///
    /// For extended/mixed addressing the caller prepends N_TA or N_AE
    /// before putting the frame on the wire.
    pub fn next_frame(&mut self, out_buf: &mut [u8]) -> Result<SegmentResult, IsoTpError> {
        match self.state.clone() {
            SegmenterState::Idle => Ok(SegmentResult::Complete),

            SegmenterState::WaitingForFlowControl { .. } => Ok(SegmentResult::WaitForFlowControl),

            SegmenterState::Sending {
                next_sequence,
                sent,
                block_remaining,
                st_min,
            } => {
                let total = self.payload.len();
                // With extended or mixed addressing the caller puts the address byte in front of
                // every frame, so PCI and data get one byte less of the frame.
                let offset = self.config.addressing_mode.pci_offset();
                let max_data = self.config.max_frame_data_len.saturating_sub(offset);

                // ISO 15765-2: a frame of up to 8 bytes has a 1-byte single frame PCI (SF_DL in the
                // low nibble); a longer CAN FD frame needs the 2-byte escape form (SF_DL in byte 1).
                let short_sf_max = 7usize.saturating_sub(offset);
                let max_sf = if max_data <= 8 {
                    short_sf_max
                } else {
                    max_data.saturating_sub(2)
                };

                // region: Single frame

                if sent == 0 && total <= max_sf {
                    // `total` fits in a byte: max_sf is at most 62.
                    let header: &[u8] = if total <= short_sf_max {
                        &[total as u8]
                    } else {
                        &[0x00, total as u8]
                    };
                    let pci_len = header.len();
                    let Some(pci) = out_buf.get_mut(..pci_len) else {
                        return Err(IsoTpError::FrameTooShort {
                            actual: out_buf.len(),
                        });
                    };
                    pci.copy_from_slice(header);
                    let end = pci_len + total;

                    if out_buf.len() < end {
                        return Err(IsoTpError::FrameTooShort {
                            actual: out_buf.len(),
                        });
                    }
                    out_buf[pci_len..end].copy_from_slice(&self.payload);

                    self.state = SegmenterState::Idle;

                    return Ok(SegmentResult::Frame {
                        len: self.pad(out_buf, end)?,
                    });
                }

                // endregion: Single frame

                // region: First frame

                if sent == 0 {
                    let pci = PciFrame::FirstFrame {
                        total_len: total as u32,
                        data: &self.payload,
                    };

                    let pci_len = pci.encode_header(out_buf)?;
                    let Some(room) = max_data.checked_sub(pci_len).filter(|room| *room > 0) else {
                        return Err(IsoTpError::FrameTooShort { actual: max_data });
                    };
                    let data_in_ff = room.min(total);
                    let end = pci_len + data_in_ff;

                    if out_buf.len() < end {
                        return Err(IsoTpError::FrameTooShort {
                            actual: out_buf.len(),
                        });
                    }
                    out_buf[pci_len..end].copy_from_slice(&self.payload[..data_in_ff]);

                    self.state = SegmenterState::WaitingForFlowControl {
                        next_sequence: 1,
                        sent: data_in_ff,
                        waits: 0,
                    };

                    return Ok(SegmentResult::Frame { len: end });
                }

                // endregion: First frame

                // region: Consecutive frame

                let remaining = &self.payload[sent..];
                let pci = PciFrame::ConsecutiveFrame {
                    sequence_number: next_sequence,
                    data: remaining,
                };

                let pci_len = pci.encode_header(out_buf)?;
                let Some(room) = max_data.checked_sub(pci_len).filter(|room| *room > 0) else {
                    return Err(IsoTpError::FrameTooShort { actual: max_data });
                };
                let data_in_cf = room.min(remaining.len());
                let end = pci_len + data_in_cf;

                if out_buf.len() < end {
                    return Err(IsoTpError::FrameTooShort {
                        actual: out_buf.len(),
                    });
                }

                out_buf[pci_len..end].copy_from_slice(&remaining[..data_in_cf]);

                let new_sent = sent + data_in_cf;
                let new_sequence = (next_sequence + 1) & 0x0F;

                if new_sent >= total {
                    self.state = SegmenterState::Idle;
                    return Ok(SegmentResult::Frame {
                        len: self.pad(out_buf, end)?,
                    });
                }

                let new_block = if block_remaining == 0 {
                    0
                } else if block_remaining == 1 {
                    self.state = SegmenterState::WaitingForFlowControl {
                        next_sequence: new_sequence,
                        sent: new_sent,
                        waits: 0,
                    };
                    return Ok(SegmentResult::Frame { len: end });
                } else {
                    block_remaining - 1
                };

                self.state = SegmenterState::Sending {
                    next_sequence: new_sequence,
                    sent: new_sent,
                    block_remaining: new_block,
                    st_min,
                };

                Ok(SegmentResult::Frame { len: end })

                // endregion: Consecutive frame
            }
        }
    }
}

// endregion: Segmenter
