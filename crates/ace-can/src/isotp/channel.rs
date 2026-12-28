//! A complete ISO-TP endpoint: [`Segmenter`] and [`Reassembler`] with flow control, timers, padding
//! and address bytes handled.
//!
//! [`Segmenter`]: crate::Segmenter
//! [`Reassembler`]: crate::Reassembler

use ace_core::clock::{Duration, Instant};

use crate::constants::{
    CAN_FD_MAX_DATA, CF_TYPE, FC_TYPE, FF_MAX_LEN_CLASSIC, FF_TYPE, SF_TYPE, TYPE_MASK,
};
use crate::error::IsoTpError;
use crate::ext::fd::{dlc_to_len, len_to_dlc};
use crate::isotp::address::IsoTpAddressingMode;
use crate::isotp::reassembler::{ReassembleResult, ReassemblerConfig, ReassemblerCore};
use crate::isotp::segmenter::{SegmentResult, SegmenterConfig, SegmenterCore};

/// Fills CAN FD frames up to a valid length when no padding byte is configured (the ISO 15765-2
/// default).
const DEFAULT_FD_PADDING: u8 = 0xCC;

/// First byte of a flow control with status overflow.
const FC_OVERFLOW: u8 = FC_TYPE | 0x02;

/// The CAN frames an [`IsoTpChannel`] sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum IsoTpFrameFormat {
    /// Classic CAN, up to 8 bytes.
    Classic,
    /// CAN FD, up to 64 bytes.
    Fd,
}

/// Configuration of an [`IsoTpChannel`].
///
/// ```
/// use ace_can::{IsoTpChannelConfig, IsoTpFrameFormat};
///
/// let config = IsoTpChannelConfig {
///     padding: Some(0x55),
///     block_size: 8,
///     ..IsoTpChannelConfig::new(IsoTpFrameFormat::Classic)
/// };
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct IsoTpChannelConfig {
    pub format: IsoTpFrameFormat,

    /// Address byte put in front of every sent frame: N_TA of the peer (extended addressing) or
    /// N_AE (mixed addressing). `None` is normal addressing.
    pub tx_address: Option<u8>,

    /// Address byte expected in front of every received frame: our N_TA (extended addressing) or
    /// N_AE (mixed addressing). Frames with another one are ignored. `None` is normal addressing.
    pub rx_address: Option<u8>,

    /// Fills short frames up to 8 bytes. `None` sends them at their natural length.
    ///
    /// CAN FD frames above 8 bytes are always filled up to the next valid length, with 0xCC if this
    /// is `None`.
    pub padding: Option<u8>,

    /// Consecutive frames the peer may send before it needs another flow control. 0 is no limit.
    pub block_size: u8,

    /// Raw STmin byte sent to the peer: 0x00 to 0x7F milliseconds, 0xF1 to 0xF9 100 to 900
    /// microseconds.
    pub st_min: u8,

    /// WAIT flow controls accepted in a row, see
    /// [`Segmenter::with_max_wait_frames`](crate::Segmenter::with_max_wait_frames). `None` is no limit.
    pub max_wait_frames: Option<u8>,

    /// How long to wait for the peer's flow control.
    pub n_bs: Duration,

    /// How long to wait for the peer's next consecutive frame.
    pub n_cr: Duration,
}

impl IsoTpChannelConfig {
    /// Normal addressing, no padding, no block or WAIT limit, STmin 0 and the ISO 15765-2 timeouts of
    /// 1 second.
    pub const fn new(format: IsoTpFrameFormat) -> Self {
        Self {
            format,
            tx_address: None,
            rx_address: None,
            padding: None,
            block_size: 0,
            st_min: 0,
            max_wait_frames: None,
            n_bs: Duration::from_millis(1_000),
            n_cr: Duration::from_millis(1_000),
        }
    }
}

/// A transfer that ended early. The other direction is not affected.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum IsoTpChannelError {
    /// The message being received is lost.
    Rx(IsoTpError),
    /// The message being sent was not delivered.
    Tx(IsoTpError),
}

impl core::fmt::Display for IsoTpChannelError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Rx(e) => write!(f, "ISO-TP reception failed: {e:?}"),
            Self::Tx(e) => write!(f, "ISO-TP transmission failed: {e:?}"),
        }
    }
}

impl core::error::Error for IsoTpChannelError {}

/// One ISO-TP connection: messages of up to `RX` bytes in, messages of up to `TX` bytes out, both at
/// the same time.
///
/// It does no I/O and reads no clock. The caller owns the CAN IDs and filters, and:
///
/// - passes the data field of every received frame to [`Self::handle`];
/// - after each [`Self::handle`] and [`Self::send`], and at [`Self::next_poll_at`], calls
///   [`Self::poll`] until it returns `Ok(None)`, and puts the frames on the bus.
///
/// ```
/// use ace_can::{IsoTpChannel, IsoTpChannelConfig, IsoTpChannelError, IsoTpFrameFormat};
/// use ace_core::clock::Instant;
///
/// # fn main() -> Result<(), IsoTpChannelError> {
/// let config = IsoTpChannelConfig::new(IsoTpFrameFormat::Classic);
/// let mut tester: IsoTpChannel<64, 64> = IsoTpChannel::new(config.clone());
/// let mut ecu: IsoTpChannel<64, 64> = IsoTpChannel::new(config);
/// let now = Instant::ZERO;
///
/// tester.send(&[0x22, 0xF1, 0x90, 0xF1, 0x8C, 0xF1, 0x87, 0xF1, 0x91])?;
///
/// let mut buf = [0; 64];
/// let mut request = None;
/// while request.is_none() {
///     while let Some(frame) = tester.poll(&mut buf, now)? {
///         request = ecu.handle(frame, now)?.map(<[u8]>::to_vec);
///     }
///     // the flow control
///     while let Some(frame) = ecu.poll(&mut buf, now)? {
///         tester.handle(frame, now)?;
///     }
/// }
/// assert_eq!(request.unwrap().len(), 9);
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct IsoTpChannel<const RX: usize, const TX: usize> {
    core: ChannelCore,
    rx_buf: [u8; RX],
    tx_buf: heapless::Vec<u8, TX>,
}

/// All of [`IsoTpChannel`] but the buffers, so its code is compiled once and not once per pair of
/// buffer sizes.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
struct ChannelCore {
    tx_address: Option<u8>,
    rx_address: Option<u8>,
    padding: Option<u8>,
    st_min_override: Option<u8>,
    rx: ReassemblerCore,
    tx: SegmenterCore,
    /// Longest message to send. Classic CAN receivers need not know the escape form of the first
    /// frame, and those that check lengths (as we do) ignore it.
    tx_max: usize,
    /// A reception that a new message ended, not reported yet.
    lost_reception: Option<LostReception>,
    /// Flow control to send before anything else.
    flow_control: Option<[u8; 3]>,
}

/// Why a reception ended when a new message arrived. An [`IsoTpError`] would take 72 bytes of every
/// channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
enum LostReception {
    TimedOut,
    Replaced,
}

impl<const RX: usize, const TX: usize> IsoTpChannel<RX, TX> {
    pub fn new(config: IsoTpChannelConfig) -> Self {
        Self {
            core: ChannelCore::new(config, TX),
            rx_buf: [0; RX],
            tx_buf: heapless::Vec::new(),
        }
    }

    /// Paces our consecutive frames with this raw STmin byte instead of the one the peer asks for,
    /// from its next flow control on. `None` follows the peer.
    pub const fn set_st_min_override(&mut self, st_min: Option<u8>) {
        self.core.st_min_override = st_min;
    }

    /// Whether a message is being sent.
    pub const fn is_sending(&self) -> bool {
        !self.core.tx.is_idle()
    }

    /// Whether a segmented message is being received.
    pub const fn is_receiving(&self) -> bool {
        self.core.is_receiving()
    }

    /// Starts sending `message`. It replaces a message still being sent, unless it is refused for
    /// being empty, longer than `TX` or, on classic CAN, longer than 4095 bytes.
    pub fn send(&mut self, message: &[u8]) -> Result<(), IsoTpChannelError> {
        self.core.send(&mut self.tx_buf, message)
    }

    /// Abandons the message being sent, for example when the CAN controller cannot take a frame that
    /// [`Self::poll`] returned. The peer notices when its N_Cr runs out.
    pub fn abort_send(&mut self) {
        self.core.tx.reset();
    }

    /// Takes the data field of a received CAN frame, and returns the message it completes.
    ///
    /// As ISO 15765-2 asks, frames that are malformed or not expected are ignored, and a new message
    /// replaces one still being received. The next [`Self::poll`] reports the replaced one.
    pub fn handle(
        &mut self,
        frame: &[u8],
        now: Instant,
    ) -> Result<Option<&[u8]>, IsoTpChannelError> {
        self.core.handle(&mut self.rx_buf, frame, now)
    }

    /// Writes the next frame to send into `buf` and returns its data field, or reports a transfer
    /// that timed out or was replaced.
    ///
    /// The frame counts as sent at `now`, so call this only when the CAN controller can take one.
    pub fn poll<'a>(
        &mut self,
        buf: &'a mut [u8; CAN_FD_MAX_DATA],
        now: Instant,
    ) -> Result<Option<&'a [u8]>, IsoTpChannelError> {
        self.core.poll(&self.tx_buf, buf, now)
    }

    /// When the next frame is due, for callers that need no wake-up for timeouts: those are then
    /// reported by whichever [`Self::poll`] or [`Self::handle`] comes after them. A time in the past
    /// means now, `None` that no frame is scheduled.
    pub fn next_frame_at(&self) -> Option<Instant> {
        self.core.next_frame_at()
    }

    /// When to call [`Self::poll`] next, if no frame arrives before: a frame is due or a timeout
    /// runs out. A time in the past means now, `None` that nothing is scheduled.
    pub fn next_poll_at(&self) -> Option<Instant> {
        self.core.next_poll_at()
    }
}

impl ChannelCore {
    fn new(config: IsoTpChannelConfig, tx_capacity: usize) -> Self {
        // Both modes with an address byte have the same layout.
        let mode = |address: Option<u8>| match address {
            None => IsoTpAddressingMode::Normal,
            Some(_) => IsoTpAddressingMode::Extended,
        };
        let is_classic = config.format == IsoTpFrameFormat::Classic;

        let mut rx = ReassemblerCore::new(ReassemblerConfig {
            block_size: config.block_size,
            st_min: config.st_min,
            n_cr: config.n_cr,
            ..ReassemblerConfig::new(mode(config.rx_address))
        });
        rx.strict_classic_dlc = is_classic;

        let tx_mode = mode(config.tx_address);
        let mut tx = SegmenterCore::new(SegmenterConfig {
            n_bs: config.n_bs,
            ..if is_classic {
                SegmenterConfig::classic(tx_mode)
            } else {
                SegmenterConfig::fd(tx_mode)
            }
        });
        tx.max_wait_frames = config.max_wait_frames;

        Self {
            tx_address: config.tx_address,
            rx_address: config.rx_address,
            padding: config.padding,
            st_min_override: None,
            rx,
            tx,
            tx_max: if is_classic {
                tx_capacity.min(FF_MAX_LEN_CLASSIC as usize)
            } else {
                tx_capacity
            },
            lost_reception: None,
            flow_control: None,
        }
    }

    const fn is_receiving(&self) -> bool {
        !self.rx.is_idle()
    }

    fn send(
        &mut self,
        payload: &mut heapless::VecView<u8>,
        message: &[u8],
    ) -> Result<(), IsoTpChannelError> {
        if message.len() > self.tx_max {
            return Err(IsoTpChannelError::Tx(IsoTpError::PayloadTooLarge));
        }
        self.tx
            .start(payload, message)
            .map_err(IsoTpChannelError::Tx)
    }

    fn handle<'a>(
        &mut self,
        buf: &'a mut [u8],
        frame: &[u8],
        now: Instant,
    ) -> Result<Option<&'a [u8]>, IsoTpChannelError> {
        let pci = match (self.rx_address, frame.split_first()) {
            (None, _) => frame,
            (Some(expected), Some((address, pci))) if *address == expected => pci,
            (Some(_), _) => return Ok(None),
        };
        match pci.first().map(|byte| byte & TYPE_MASK) {
            Some(SF_TYPE | FF_TYPE) => {
                // An overdue reception must not take the new message down with it.
                if self.rx.poll_timeout(now).is_err() {
                    self.lost_reception = Some(LostReception::TimedOut);
                }
                self.receive(buf, pci, now)
            }
            Some(CF_TYPE) => self.receive(buf, pci, now),
            Some(FC_TYPE) => self.resume_sending(pci, now).map(|()| None),
            _ => Ok(None),
        }
    }

    fn receive<'a>(
        &mut self,
        buf: &'a mut [u8],
        pci: &[u8],
        now: Instant,
    ) -> Result<Option<&'a [u8]>, IsoTpChannelError> {
        let was_receiving = self.is_receiving();
        let is = |pci_type| pci.first().is_some_and(|b| b & TYPE_MASK == pci_type);
        match self.rx.feed_at(buf, pci, now) {
            Ok(ReassembleResult::Complete { len }) => {
                if was_receiving && is(SF_TYPE) {
                    self.lost_reception = Some(LostReception::Replaced);
                }
                Ok(self.rx.message(buf, len))
            }
            Ok(ReassembleResult::InProgress) => Ok(None),
            Ok(
                ReassembleResult::FlowControl { frame, .. }
                | ReassembleResult::SessionAborted {
                    flow_control: frame,
                    ..
                },
            ) => {
                self.flow_control = Some(frame);
                if was_receiving && is(FF_TYPE) {
                    self.lost_reception = Some(LostReception::Replaced);
                }
                if frame[0] == FC_OVERFLOW {
                    Err(IsoTpChannelError::Rx(IsoTpError::PayloadTooLarge))
                } else {
                    Ok(None)
                }
            }
            Err(e) if was_receiving && self.rx.is_idle() => Err(IsoTpChannelError::Rx(e)),
            Err(_) => Ok(None),
        }
    }

    fn resume_sending(&mut self, pci: &[u8], now: Instant) -> Result<(), IsoTpChannelError> {
        // A flow control too short to hold its three bytes is ignored: N_Bs keeps running.
        let (true, Some(&[status, block_size, st_min])) =
            (self.tx.is_waiting_for_flow_control(), pci.first_chunk())
        else {
            return Ok(());
        };
        let st_min = self.st_min_override.unwrap_or(st_min);
        self.tx
            .handle_flow_control_at(&[status, block_size, st_min], now)
            .map_err(|e| self.abort_sending(e))
    }

    /// Whatever went wrong, the transmission is over: an error is reported once.
    fn abort_sending(&mut self, error: IsoTpError) -> IsoTpChannelError {
        self.tx.reset();
        IsoTpChannelError::Tx(error)
    }

    fn poll<'a>(
        &mut self,
        payload: &[u8],
        buf: &'a mut [u8; CAN_FD_MAX_DATA],
        now: Instant,
    ) -> Result<Option<&'a [u8]>, IsoTpChannelError> {
        if let Some(lost) = self.lost_reception.take() {
            return Err(IsoTpChannelError::Rx(match lost {
                LostReception::TimedOut => IsoTpError::TimeoutNCr,
                LostReception::Replaced => IsoTpError::SessionAborted,
            }));
        }
        self.rx.poll_timeout(now).map_err(IsoTpChannelError::Rx)?;

        let offset = usize::from(self.tx_address.is_some());
        if let (Some(address), Some(first)) = (self.tx_address, buf.first_mut()) {
            *first = address;
        }
        let pci = buf.get_mut(offset..).unwrap_or_default();

        // Only a refusal still matters once its reception is over.
        let flow_control = self
            .flow_control
            .take()
            .filter(|fc| fc[0] == FC_OVERFLOW || self.is_receiving());
        let len = if let Some(flow_control) = flow_control {
            self.rx.flow_control_sent(now);
            for (to, from) in pci.iter_mut().zip(flow_control) {
                *to = from;
            }
            flow_control.len()
        } else {
            match self.tx.next_frame_at(payload, pci, now) {
                Ok(SegmentResult::Frame { len }) => {
                    self.tx.frame_confirmed(now);
                    len
                }
                Ok(_) => return Ok(None),
                Err(e) => return Err(self.abort_sending(e)),
            }
        };
        Ok(self.pad(buf, offset + len))
    }

    fn pad<'a>(&self, buf: &'a mut [u8; CAN_FD_MAX_DATA], len: usize) -> Option<&'a [u8]> {
        let min = if self.padding.is_some() { 8 } else { 0 };
        let padded = dlc_to_len(len_to_dlc(len.max(min))?);
        buf.get_mut(len..padded)?
            .fill(self.padding.unwrap_or(DEFAULT_FD_PADDING));
        buf.get(..padded)
    }

    fn next_frame_at(&self) -> Option<Instant> {
        if self.flow_control.is_some() {
            Some(Instant::ZERO)
        } else if self.tx.is_waiting_for_flow_control() {
            None
        } else {
            self.tx.next_poll_at()
        }
    }

    fn next_poll_at(&self) -> Option<Instant> {
        if self.flow_control.is_some() || self.lost_reception.is_some() {
            return Some(Instant::ZERO);
        }
        [self.tx.next_poll_at(), self.rx.next_poll_at()]
            .into_iter()
            .flatten()
            .min()
    }
}
