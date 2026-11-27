mod tool_queue;
mod turn;

use std::sync::Arc;

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::{
    config::Config,
    conversation::{Conversation, ResponseItem},
    provider::{ProviderCursor, Usage},
};
pub use turn::TurnError;
use turn::{Stop, Turn};

#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    TextChunk(String),
    ReasoningPartStarted,
    /// Carries the full text of the part that started last.
    ReasoningPartFinished(String),
    /// `description` says what the call does, for the user.
    ToolStarted {
        call_id: String,
        description: String,
    },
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

/// The front end learns the same from the last `Event` of the turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnOutcome {
    Done,
    Failed,
    Cancelled,
}

pub struct Agent {
    config: Arc<Config>,
    conversation: Conversation,
    /// Belongs to `conversation`: dropped whenever its history changes other than by appending.
    cursor: Option<ProviderCursor>,
    events: EventSender,
}

struct EventSender(mpsc::UnboundedSender<Event>);

impl EventSender {
    #[expect(
        clippy::let_underscore_must_use,
        reason = "a closed receiver means the front end is gone; there is no one to tell"
    )]
    fn emit(&self, event: Event) {
        let _ = self.0.send(event);
    }
}

impl Agent {
    pub fn new(config: Arc<Config>, events: mpsc::UnboundedSender<Event>) -> Self {
        let conversation = Conversation::new(config.system_prompt().to_owned(), Vec::new());
        Self {
            config,
            conversation,
            cursor: None,
            events: EventSender(events),
        }
    }

    /// Asks the model again after a response with tool calls, up to `max_turn_requests()` times.
    /// `cancel` is the only thing the front end can do during the turn. A failed or cancelled
    /// turn keeps what happened, and every tool call it left without an answer gets an aborted
    /// answer. Returning drops the stream, which cancels the response.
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
            cursor: &mut self.cursor,
            cancel: &cancel,
            events: &self.events,
        };

        let (outcome, event) = match turn.run().await {
            Ok(usage) => (TurnOutcome::Done, Event::TurnDone { usage }),
            Err(Stop::Cancelled) => (TurnOutcome::Cancelled, Event::TurnCancelled),
            Err(Stop::Failed(error)) => (TurnOutcome::Failed, Event::TurnFailed(error)),
        };
        self.events.emit(event);
        outcome
    }
}
