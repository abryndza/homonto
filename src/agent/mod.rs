//! The agent: a task that lives for the whole session, owns the `Conversation` and runs turns.

use std::sync::Arc;

use tokio::{sync::mpsc, task::JoinHandle};

use crate::{
    conversation::{Conversation, ResponseItem},
    provider::{ModelEvent, Provider, Usage},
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
    CommandsClosed,
}

/// One request to the provider and its answer. Reads commands while the answer streams.
async fn run_turn(
    provider: &dyn Provider,
    conversation: &mut Conversation,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    events: &mpsc::UnboundedSender<Event>,
) -> TurnEnd {
    // Provider errors are not reported yet: no event carries them in this stage.
    let Ok(mut stream) = provider.stream(conversation).await else {
        return TurnEnd::Finished;
    };

    loop {
        // Returning drops the stream, which cancels the response.
        tokio::select! {
            command = commands.recv() => match command {
                Some(Command::Cancel) => {
                    let _ = events.send(Event::TurnCancelled);
                    return TurnEnd::Finished;
                }
                Some(Command::UserMessage(_)) => {}
                None => return TurnEnd::CommandsClosed,
            },
            model_event = stream.recv() => match model_event {
                // A closed receiver means the front end is gone; the agent ends with its command sender.
                Some(Ok(ModelEvent::TextChunk(text))) => {
                    let _ = events.send(Event::TextChunk(text));
                }
                Some(Ok(ModelEvent::ItemCompleted(item))) => conversation.items.push(item),
                Some(Ok(ModelEvent::Done { response_id, usage })) => {
                    conversation.record_stored_response(response_id);
                    let _ = events.send(Event::TurnDone { usage });
                    return TurnEnd::Finished;
                }
                Some(Err(_)) | None => return TurnEnd::Finished,
            },
        }
    }
}
