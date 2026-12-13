use crate::provider::{ProviderError, Usage};

/// What the front end asks of the agent loop.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    UserMessage(String),
    Cancel,
}

/// What the agent loop tells the front end. The front end builds its view of the conversation
/// from these events alone.
#[derive(Debug)]
pub enum AgentEvent {
    TextChunk(String),
    /// The chunks after it belong to a new part of the reasoning summary.
    ReasoningSummaryPartStarted,
    ReasoningSummaryChunk(String),
    /// User messages joined the conversation, at the start of each request: the message that
    /// starts a turn, or the queued messages.
    MessagesSent(Vec<String>),
    /// After each completed request.
    Usage(Usage),
    TurnDone,
    /// With queued messages the turn goes on: `MessagesSent` follows.
    TurnCancelled,
    /// With queued messages the turn goes on: `MessagesSent` follows.
    TurnFailed(ProviderError),
}
