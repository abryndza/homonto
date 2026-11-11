//! The agent: owns the `Conversation` and runs turns.

mod tool_queue;
mod turn;

use std::sync::Arc;

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::{
    config::Config,
    conversation::{Conversation, ResponseItem},
    provider::Usage,
};
pub use turn::TurnError;
use turn::{Stop, Turn};

/// What the agent tells the front end.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    TextChunk(String),
    /// A part of the reasoning summary starts.
    ReasoningStarted,
    /// The part that started last is complete. Carries its full text.
    ReasoningFinished(String),
    /// A tool call starts. `description` says what it does, for the user.
    ToolStarted {
        call_id: String,
        description: String,
    },
    /// A tool call ends: its output text or its error text.
    ToolFinished {
        call_id: String,
        result: Result<String, String>,
    },
    TurnDone {
        usage: Usage,
    },
    TurnFailed(TurnError),
    TurnCancelled,
}

/// How a turn ended. The front end learns the same from the last `Event` of the turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnOutcome {
    Done,
    Failed,
    Cancelled,
}

/// Owns the `Conversation` and runs turns on it, one at a time.
pub struct Agent {
    config: Arc<Config>,
    conversation: Conversation,
    events: mpsc::UnboundedSender<Event>,
}

impl Agent {
    pub fn new(config: Arc<Config>, events: mpsc::UnboundedSender<Event>) -> Self {
        let conversation = Conversation::new(config.system_prompt().to_owned(), Vec::new());
        Self {
            config,
            conversation,
            events,
        }
    }

    /// Everything between a user message and the final answer: send a request, read the
    /// response, and ask the model again after a response with tool calls, up to
    /// `max_turn_requests()` times. `cancel` is the only thing the front end can do during the
    /// turn. A failed or cancelled turn keeps what happened, and every tool call it left
    /// without an answer gets an aborted answer. Returning drops the stream, which cancels the
    /// response.
    pub async fn run_turn(
        &mut self,
        user_message: String,
        cancel: CancellationToken,
    ) -> TurnOutcome {
        self.conversation
            .items
            .push(ResponseItem::User { text: user_message });
        // Taken once per turn: the provider can change between turns, not during one.
        let provider = self.config.provider();
        let turn = Turn {
            provider: provider.as_ref(),
            config: &self.config,
            conversation: &mut self.conversation,
            cancel: &cancel,
            events: &self.events,
        };

        // A closed receiver means the front end is gone; there is no one to tell.
        let (outcome, event) = match turn.run().await {
            Ok(usage) => (TurnOutcome::Done, Event::TurnDone { usage }),
            Err(Stop::Cancelled) => (TurnOutcome::Cancelled, Event::TurnCancelled),
            Err(Stop::Failed(error)) => (TurnOutcome::Failed, Event::TurnFailed(error)),
        };
        let _ = self.events.send(event);
        outcome
    }
}
