use crate::provider::{ProviderError, Usage};
use crate::tool::ToolResult;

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
    /// The next chunks belong to a new part of the reasoning summary.
    ReasoningSummaryPartStarted,
    ReasoningSummaryChunk(String),
    /// The message joined the conversation and started a turn.
    UserMessageSent(String),
    /// A turn is running, so the message waits for its next request.
    UserMessageQueued(String),
    /// Every queued message joined the conversation, in the order they were queued.
    QueuedMessagesSent,
    /// The model called a tool. `ToolCallFinished` with the same `call_id` follows, unless the
    /// response ends early: then `TurnCancelled`, `TurnFailed` or, after a steer,
    /// `QueuedMessagesSent` comes instead.
    ToolCallStarted {
        call_id: String,
        /// Never shortened, may have many lines.
        description: String,
    },
    /// Calls of one response finish in any order.
    ToolCallFinished {
        call_id: String,
        result: ToolResult,
    },
    /// After each completed request.
    Usage(Usage),
    TurnDone,
    TurnCancelled,
    TurnFailed(ProviderError),
}
