//! The agent: a task that lives for the whole session, owns the `Conversation` and runs turns.

use std::sync::Arc;

use tokio::{sync::mpsc, task::JoinHandle};

use crate::{
    conversation::{Conversation, ResponseItem},
    provider::{ModelEvent, Provider, ProviderError, Usage},
};

/// What the front end tells the agent.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    UserMessage(String),
}

/// What the agent tells the front end.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    TextChunk(String),
    TurnDone { usage: Usage },
    TurnFailed(ProviderError),
}

/// The ends of a running agent. Dropping `commands` ends the `task`.
pub struct Agent {
    pub commands: mpsc::UnboundedSender<Command>,
    pub events: mpsc::UnboundedReceiver<Event>,
    pub task: JoinHandle<()>,
}

pub fn spawn(provider: Arc<dyn Provider>, system_prompt: String) -> Agent {
    let (commands, command_receiver) = mpsc::unbounded_channel();
    let (event_sender, events) = mpsc::unbounded_channel();
    let conversation = Conversation::new(system_prompt, Vec::new());
    let task = tokio::spawn(run(provider, conversation, command_receiver, event_sender));

    Agent {
        commands,
        events,
        task,
    }
}

async fn run(
    provider: Arc<dyn Provider>,
    mut conversation: Conversation,
    mut commands: mpsc::UnboundedReceiver<Command>,
    events: mpsc::UnboundedSender<Event>,
) {
    while let Some(command) = commands.recv().await {
        match command {
            Command::UserMessage(text) => {
                conversation.items.push(ResponseItem::User { text });
                run_turn(provider.as_ref(), &mut conversation, &events).await;
            }
        }
    }
}

/// One request to the provider and its answer. A failed turn keeps only the user message.
async fn run_turn(
    provider: &dyn Provider,
    conversation: &mut Conversation,
    events: &mpsc::UnboundedSender<Event>,
) {
    let item_count = conversation.items.len();

    // A closed receiver means the front end is gone; the agent ends with its command sender.
    if let Err(error) = stream_answer(provider, conversation, events).await {
        conversation.items.truncate(item_count);
        let _ = events.send(Event::TurnFailed(error));
    }
}

async fn stream_answer(
    provider: &dyn Provider,
    conversation: &mut Conversation,
    events: &mpsc::UnboundedSender<Event>,
) -> Result<(), ProviderError> {
    let mut stream = provider.stream(conversation).await?;

    while let Some(model_event) = stream.recv().await {
        match model_event? {
            ModelEvent::TextChunk(text) => {
                let _ = events.send(Event::TextChunk(text));
            }
            ModelEvent::ItemCompleted(item) => conversation.items.push(item),
            ModelEvent::Done { response_id, usage } => {
                conversation.record_stored_response(response_id);
                let _ = events.send(Event::TurnDone { usage });
                return Ok(());
            }
        }
    }

    Ok(())
}
