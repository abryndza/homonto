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
    ReasoningSummaryChunk(String),
    /// The message joined the conversation and started a turn.
    UserMessageSent(String),
    /// A turn is running, so the message waits for its next request.
    UserMessageQueued(String),
    /// Every queued message joined the conversation, in the order they were queued.
    QueuedMessagesSent,
    /// After each completed request.
    Usage(Usage),
    TurnDone,
    TurnCancelled,
    TurnFailed(ProviderError),
}
