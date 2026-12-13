use std::mem::take;

use futures_util::{StreamExt, TryStreamExt, stream};
use tokio::select;
use tokio::sync::mpsc::{Receiver, UnboundedSender};

use crate::agent::{AgentEvent, Command};
use crate::provider::{Effort, Input, ModelEvent, Provider, ProviderError, Usage};

pub(super) const MODEL: &str = "gpt-5-mini";
pub(super) const EFFORT: Effort = Effort::Medium;

/// Tells the model that the cut-off response was the user's choice, not a failure.
pub(super) const CANCEL_NOTE: &str = "The user interrupted the previous turn on purpose.";

/// How a request ended: a fact, not a decision.
enum RequestEnd {
    Completed(Usage),
    Cancelled,
    Failed(ProviderError),
}

/// Lives for the whole program. The caller creates the channels and the task.
pub struct AgentLoop {
    provider: Box<dyn Provider>,
    commands: Receiver<Command>,
    events: UnboundedSender<AgentEvent>,
}

impl AgentLoop {
    pub fn new(
        provider: Box<dyn Provider>,
        commands: Receiver<Command>,
        events: UnboundedSender<AgentEvent>,
    ) -> Self {
        Self {
            provider,
            commands,
            events,
        }
    }

    /// Between turns: waits for a message and runs a turn.
    /// Ends when the front end drops its sender.
    pub async fn run(mut self) {
        while let Some(command) = self.commands.recv().await {
            match command {
                Command::UserMessage(text) => self.run_turn(text).await,
                Command::Cancel => {} // nothing to cancel
            }
        }
    }

    /// A turn: requests while there is a queue.
    async fn run_turn(&mut self, first: String) {
        let Self {
            provider,
            commands,
            events,
        } = self; // separate field borrows
        let mut queue = Vec::new();
        let mut messages = vec![first];
        loop {
            send(events, AgentEvent::MessagesSent(messages.clone()));
            push_messages(&mut **provider, messages);
            // once + try_flatten: Escape also works while connecting
            let mut stream = stream::once(provider.stream(MODEL, EFFORT)).try_flatten();

            // The request runs until something ends it.
            let end = loop {
                select! {
                    event = stream.next() => match event {
                        Some(Ok(ModelEvent::Completed { usage })) => {
                            break RequestEnd::Completed(usage);
                        }
                        Some(Ok(event)) => forward(events, event),
                        Some(Err(error)) => break RequestEnd::Failed(error),
                        None => break RequestEnd::Failed(ProviderError::StreamClosed),
                    },
                    command = commands.recv() => match command {
                        Some(Command::UserMessage(text)) => queue.push(text),
                        Some(Command::Cancel) => break RequestEnd::Cancelled,
                        // The front end is gone: the queue has nobody to go to.
                        None => return send(events, AgentEvent::TurnCancelled),
                    },
                }
            };
            drop(stream); // ends the borrow of the provider

            // The only decision of the turn: end, or the next request with the queue.
            let last = match end {
                RequestEnd::Completed(usage) => {
                    send(events, AgentEvent::Usage(usage));
                    AgentEvent::TurnDone
                }
                RequestEnd::Cancelled => {
                    provider.push(Input::UserMessage(CANCEL_NOTE.to_owned()));
                    AgentEvent::TurnCancelled
                }
                RequestEnd::Failed(error) => AgentEvent::TurnFailed(error),
            };
            if queue.is_empty() {
                return send(events, last);
            }
            if !matches!(last, AgentEvent::TurnDone) {
                send(events, last); // the cancel or the error shows even when the turn goes on
            }
            messages = take(&mut queue);
        }
    }
}

fn push_messages(provider: &mut dyn Provider, messages: Vec<String>) {
    for text in messages {
        provider.push(Input::UserMessage(text));
    }
}

/// `ItemCompleted` stays inside the agent loop: the provider already keeps the item.
fn forward(events: &UnboundedSender<AgentEvent>, event: ModelEvent) {
    match event {
        ModelEvent::TextChunk(text) => send(events, AgentEvent::TextChunk(text)),
        ModelEvent::ReasoningSummaryPartStarted => {
            send(events, AgentEvent::ReasoningSummaryPartStarted);
        }
        ModelEvent::ReasoningSummaryChunk(text) => {
            send(events, AgentEvent::ReasoningSummaryChunk(text));
        }
        ModelEvent::ItemCompleted(_) | ModelEvent::Completed { .. } => {}
    }
}

fn send(events: &UnboundedSender<AgentEvent>, event: AgentEvent) {
    // The front end may have gone away; the loop then ends on its next command.
    drop(events.send(event));
}
