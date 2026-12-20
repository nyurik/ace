// region: Imports

use ace_core::clock::{Duration, Instant};

// endregion: Imports

// region: Response Timer State

/// Tracks which timeout phase a pending request is in.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ResponseTimerState {
    /// Waiting for the initial response within the response timeout (P2).
    Waiting,
    /// An 0x78 Response Pending was received - now waiting within the response-pending timeout
    /// (P2*).
    Extended,
}

// endregion: Response Timer State

// region: Pending Request

/// A request that has been sent and is waiting a response.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct PendingRequest {
    /// The request SID byte - used to match incoming responses.
    pub sid: u8,

    /// The time at which this request was sent.
    pub sent_at: Instant,

    /// The deadline by which a response must arrive.
    pub deadline: Instant,

    /// Current timeout phase.
    pub timer_state: ResponseTimerState,
}

impl PendingRequest {
    pub fn new(sid: u8, sent_at: Instant, response_timeout: Duration) -> Self {
        Self {
            sid,
            sent_at,
            deadline: sent_at + response_timeout,
            timer_state: ResponseTimerState::Waiting,
        }
    }

    /// Returns true if the deadline has passed.
    pub fn is_expired(&self, now: Instant) -> bool {
        now > self.deadline
    }

    /// Transitions to the response-pending timeout (P2*) after receiving 0x78.
    pub fn extend(&mut self, now: Instant, response_pending_timeout: Duration) {
        self.deadline = now + response_pending_timeout;
        self.timer_state = ResponseTimerState::Extended;
    }
}

// endregion: Pending Request
