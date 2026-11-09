//! The agent: a task that lives for the whole session, owns the `Conversation` and runs turns.

use std::sync::Arc;

use tokio::{sync::mpsc, task::JoinHandle};

use crate::{
    conversation::{Conversation, ResponseItem},
    provider::{ModelEvent, ModelEventStream, Provider, ProviderError, Usage},
    tool::{self, ToolCall, ToolError, ToolOutput},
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
    CommandsClosed,
}

/// Why a turn stops before it is done.
enum Stop {
    Cancelled,
    CommandsClosed,
    Failed(ProviderError),
}

impl From<ProviderError> for Stop {
    fn from(error: ProviderError) -> Self {
        Self::Failed(error)
    }
}

/// Everything between a user message and the final answer. A failed or cancelled turn keeps
/// only the user message.
async fn run_turn(
    provider: &dyn Provider,
    conversation: &mut Conversation,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    events: &mpsc::UnboundedSender<Event>,
) -> TurnEnd {
    let checkpoint = conversation.checkpoint();

    // A closed receiver means the front end is gone; the agent ends with its command sender.
    match run_responses(provider, conversation, commands, events).await {
        Ok(usage) => {
            let _ = events.send(Event::TurnDone { usage });
            TurnEnd::Finished
        }
        Err(Stop::Cancelled) => {
            conversation.rollback(checkpoint);
            let _ = events.send(Event::TurnCancelled);
            TurnEnd::Finished
        }
        Err(Stop::CommandsClosed) => TurnEnd::CommandsClosed,
        Err(Stop::Failed(error)) => {
            conversation.rollback(checkpoint);
            let _ = events.send(Event::TurnFailed(error));
            TurnEnd::Finished
        }
    }
}

/// Asks the model again after each response with tool calls. Returns the usage of all responses.
async fn run_responses(
    provider: &dyn Provider,
    conversation: &mut Conversation,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    events: &mpsc::UnboundedSender<Event>,
) -> Result<Usage, Stop> {
    let mut usage = Usage::default();

    loop {
        let response = stream_response(provider, conversation, commands, events).await?;
        usage += response.usage;

        if response.tool_calls.is_empty() {
            return Ok(usage);
        }
        answer_tool_calls(response.tool_calls, conversation, commands, events).await?;
    }
}

/// What one response of the model left to do.
#[derive(Default)]
struct Response {
    usage: Usage,
    tool_calls: Vec<PendingToolCall>,
}

struct PendingToolCall {
    call_id: String,
    name: String,
    arguments: String,
}

impl Response {
    /// Adds the completed `item` to the conversation, and remembers it if it is a tool call.
    fn take_item(&mut self, item: ResponseItem, conversation: &mut Conversation) {
        if let ResponseItem::ToolCall {
            call_id,
            name,
            arguments,
            ..
        } = &item
        {
            self.tool_calls.push(PendingToolCall {
                call_id: call_id.clone(),
                name: name.clone(),
                arguments: arguments.clone(),
            });
        }
        conversation.items.push(item);
    }
}

/// Connects and reads one response. Returning drops the stream, which cancels the response.
async fn stream_response(
    provider: &dyn Provider,
    conversation: &mut Conversation,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    events: &mpsc::UnboundedSender<Event>,
) -> Result<Response, Stop> {
    let mut stream = tokio::select! {
        stop = interrupted(commands) => return Err(stop),
        stream = provider.stream(conversation) => stream?,
    };
    let mut response = Response::default();

    loop {
        match next_model_event(&mut stream, commands).await? {
            ModelEvent::TextChunk(text) => {
                let _ = events.send(Event::TextChunk(text));
            }
            ModelEvent::ItemCompleted(item) => response.take_item(item, conversation),
            ModelEvent::Done { response_id, usage } => {
                conversation.record_stored_response(response_id);
                response.usage = usage;
                return Ok(response);
            }
        }
    }
}

async fn next_model_event(
    stream: &mut ModelEventStream,
    commands: &mut mpsc::UnboundedReceiver<Command>,
) -> Result<ModelEvent, Stop> {
    let event = tokio::select! {
        stop = interrupted(commands) => return Err(stop),
        event = stream.recv() => event,
    };

    Ok(event.ok_or(ProviderError::StreamClosed)??)
}

/// Runs the calls one after another and adds their answers to the conversation in call order.
async fn answer_tool_calls(
    calls: Vec<PendingToolCall>,
    conversation: &mut Conversation,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    events: &mpsc::UnboundedSender<Event>,
) -> Result<(), Stop> {
    for call in calls {
        let answer = run_tool_call(call, commands, events).await?;
        conversation.items.push(answer);
    }

    Ok(())
}

/// A call the program can't run (unknown tool, invalid arguments) gets its error as the answer.
async fn run_tool_call(
    call: PendingToolCall,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    events: &mpsc::UnboundedSender<Event>,
) -> Result<ResponseItem, Stop> {
    let built = tool::build(&call.name, &call.arguments);
    let description = match &built {
        Ok(tool_call) => tool_call.describe(),
        Err(_) => describe_unbuilt(&call),
    };
    let _ = events.send(Event::ToolStarted {
        call_id: call.call_id.clone(),
        description,
    });

    let result = match built {
        Ok(tool_call) => run_until_interrupted(tool_call, commands).await?,
        Err(error) => Err(error),
    };
    let _ = events.send(Event::ToolFinished {
        call_id: call.call_id.clone(),
        result: match &result {
            Ok(output) => Ok(output.text().to_owned()),
            Err(error) => Err(error.to_string()),
        },
    });

    Ok(answer(call.call_id, result))
}

/// The most characters of the arguments shown for a call that cannot be built.
const SHOWN_ARGUMENT_CHARS: usize = 80;

fn describe_unbuilt(call: &PendingToolCall) -> String {
    let arguments: String = call.arguments.chars().take(SHOWN_ARGUMENT_CHARS).collect();
    let cut = if call.arguments.chars().count() > SHOWN_ARGUMENT_CHARS {
        "..."
    } else {
        ""
    };
    format!("{} {arguments}{cut}", call.name)
}

async fn run_until_interrupted(
    tool_call: Box<dyn ToolCall>,
    commands: &mut mpsc::UnboundedReceiver<Command>,
) -> Result<Result<ToolOutput, ToolError>, Stop> {
    // TEMPORARY: no tool is unsafe yet, so this cannot fire. It must be replaced by batch
    // scheduling (consecutive concurrency-safe calls run together, any other call alone)
    // together with the first tool that changes anything.
    assert!(
        tool_call.is_concurrency_safe(),
        "scheduling of calls that are not concurrency-safe is not implemented"
    );

    tokio::select! {
        stop = interrupted(commands) => Err(stop),
        result = tool_call.run() => Ok(result),
    }
}

fn answer(call_id: String, result: Result<ToolOutput, ToolError>) -> ResponseItem {
    match result {
        Ok(output) => ResponseItem::ToolAnswer {
            call_id,
            text: output.text().to_owned(),
            is_error: false,
        },
        Err(error) => ResponseItem::ToolAnswer {
            call_id,
            text: error.to_string(),
            is_error: true,
        },
    }
}

/// Waits until the turn must stop. A `UserMessage` during a turn is ignored.
async fn interrupted(commands: &mut mpsc::UnboundedReceiver<Command>) -> Stop {
    loop {
        match commands.recv().await {
            Some(Command::Cancel) => return Stop::Cancelled,
            Some(Command::UserMessage(_)) => {}
            None => return Stop::CommandsClosed,
        }
    }
}
