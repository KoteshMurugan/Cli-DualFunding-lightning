//! Dual funding state machines for both Initiator and Responder roles.

pub mod initiator;
pub mod responder;
pub mod session;

pub use initiator::InitiatorSM;
pub use responder::ResponderSM;
pub use session::DualFundingSession;

use crate::msgs::Message;

/// The direction of a message in the transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    InitiatorToResponder,
    ResponderToInitiator,
}

/// An entry in the negotiation transcript.
#[derive(Debug, Clone)]
pub struct TranscriptEntry {
    pub direction: Direction,
    pub message: Message,
    pub hex: String,
    pub explanation: String,
}

/// Result of processing a message in the state machine.
#[derive(Debug, Clone)]
pub enum ProcessResult {
    /// State transition successful
    Success,
    /// Message was skipped (filtered by validation)
    Skipped(String),
    /// Error during processing
    Error(String),
}

impl ProcessResult {
    pub fn is_ok(&self) -> bool {
        matches!(self, ProcessResult::Success)
    }
}
