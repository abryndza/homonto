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
    Cancel,
}

/// What the agent tells the front end.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    TextChunk(String),
    TurnDone { usage: Usage },
    TurnFailed(ProviderError),
    TurnCancelled,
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
                let turn = run_turn(provider.as_ref(), &mut conversation, &mut commands, &events);
                if turn.await == TurnEnd::CommandsClosed {
                    return;
                }
            }
            Command::Cancel => {}
        }
    }
}

#[derive(PartialEq, Eq)]
enum TurnEnd {
    Finished,
    Cancelled,
    CommandsClosed,
}

/// One request to the provider and its answer. A failed or cancelled turn keeps only the user message.
async fn run_turn(
    provider: &dyn Provider,
    conversation: &mut Conversation,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    events: &mpsc::UnboundedSender<Event>,
) -> TurnEnd {
    let item_count = conversation.items.len();

    // A closed receiver means the front end is gone; the agent ends with its command sender.
    match stream_answer(provider, conversation, commands, events).await {
        Ok(TurnEnd::Finished) => TurnEnd::Finished,
        Ok(TurnEnd::Cancelled) => {
            conversation.items.truncate(item_count);
            let _ = events.send(Event::TurnCancelled);
            TurnEnd::Finished
        }
        Ok(TurnEnd::CommandsClosed) => TurnEnd::CommandsClosed,
        Err(error) => {
            conversation.items.truncate(item_count);
            let _ = events.send(Event::TurnFailed(error));
            TurnEnd::Finished
        }
    }
}

/// Connects and reads the answer. Returning drops the stream, which cancels the response.
async fn stream_answer(
    provider: &dyn Provider,
    conversation: &mut Conversation,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    events: &mpsc::UnboundedSender<Event>,
) -> Result<TurnEnd, ProviderError> {
    let mut stream = tokio::select! {
        end = interrupted(commands) => return Ok(end),
        stream = provider.stream(conversation) => stream?,
    };

    loop {
        tokio::select! {
            end = interrupted(commands) => return Ok(end),
            model_event = stream.recv() => match model_event {
                Some(Ok(ModelEvent::TextChunk(text))) => {
                    let _ = events.send(Event::TextChunk(text));
                }
                Some(Ok(ModelEvent::ItemCompleted(item))) => conversation.items.push(item),
                Some(Ok(ModelEvent::Done { response_id, usage })) => {
                    conversation.record_stored_response(response_id);
                    let _ = events.send(Event::TurnDone { usage });
                    return Ok(TurnEnd::Finished);
                }
                Some(Err(error)) => return Err(error),
                None => return Err(ProviderError::StreamClosed),
            },
        }
    }
}

/// Waits until the turn must stop. A `UserMessage` during a turn is ignored.
async fn interrupted(commands: &mut mpsc::UnboundedReceiver<Command>) -> TurnEnd {
    loop {
        match commands.recv().await {
            Some(Command::Cancel) => return TurnEnd::Cancelled,
            Some(Command::UserMessage(_)) => {}
            None => return TurnEnd::CommandsClosed,
        }
    }
}
