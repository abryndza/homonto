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
    /// Queued messages joined the conversation.
    QueuedMessagesSent(Vec<String>),
    /// After each completed request.
    Usage(Usage),
    TurnDone,
    TurnCancelled,
    TurnFailed(ProviderError),
}
