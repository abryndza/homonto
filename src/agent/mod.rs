//! The agent: a task that lives for the whole session, owns the `Conversation` and runs turns.

mod tool_calls;

use std::{ops::ControlFlow, sync::Arc};

use tokio::{sync::mpsc, task::JoinHandle};

use crate::{
    conversation::{Conversation, ResponseItem},
    env::{self, PositiveNumberError},
    provider::{ModelEvent, ModelEventStream, Provider, ProviderError, Usage},
    tool::{self, BuildTool},
};
use tool_calls::{Finished, ToolCalls};

const MAX_TOOL_CONCURRENCY_VARIABLE: &str = "HARNESS_MAX_TOOL_CONCURRENCY";
const DEFAULT_MAX_TOOL_CONCURRENCY: usize = 10;

/// How the agent runs tool calls.
pub struct Config {
    /// The most tool calls that run at the same time.
    pub max_tool_concurrency: usize,
    pub build_tool: BuildTool,
}

impl Config {
    /// The limits from the environment, with the built-in tools. A wrong value is an error.
    pub fn from_env() -> Result<Self, PositiveNumberError> {
        Ok(Self {
            max_tool_concurrency: env::read_positive_number(
                MAX_TOOL_CONCURRENCY_VARIABLE,
                DEFAULT_MAX_TOOL_CONCURRENCY,
            )?,
            build_tool: Arc::new(tool::build),
        })
    }
}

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

pub fn spawn(provider: Arc<dyn Provider>, system_prompt: String, config: Config) -> Agent {
    let (commands, command_receiver) = mpsc::unbounded_channel();
    let (event_sender, events) = mpsc::unbounded_channel();
    let conversation = Conversation::new(system_prompt, Vec::new());
    let task = tokio::spawn(run(
        provider,
        config,
        conversation,
        command_receiver,
        event_sender,
    ));

    Agent {
        commands,
        events,
        task,
    }
}

async fn run(
    provider: Arc<dyn Provider>,
    config: Config,
    mut conversation: Conversation,
    mut commands: mpsc::UnboundedReceiver<Command>,
    events: mpsc::UnboundedSender<Event>,
) {
    while let Some(command) = commands.recv().await {
        match command {
            Command::UserMessage(text) => {
                conversation.items.push(ResponseItem::User { text });
                let turn = run_turn(
                    provider.as_ref(),
                    &config,
                    &mut conversation,
                    &mut commands,
                    &events,
                );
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
    config: &Config,
    conversation: &mut Conversation,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    events: &mpsc::UnboundedSender<Event>,
) -> TurnEnd {
    let checkpoint = conversation.checkpoint();

    // A closed receiver means the front end is gone; the agent ends with its command sender.
    match run_responses(provider, config, conversation, commands, events).await {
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
    config: &Config,
    conversation: &mut Conversation,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    events: &mpsc::UnboundedSender<Event>,
) -> Result<Usage, Stop> {
    let mut usage = Usage::default();

    loop {
        let response = stream_response(provider, config, conversation, commands, events).await?;
        usage += response.usage;

        if response.answers.is_empty() {
            return Ok(usage);
        }
        conversation.items.extend(response.answers);
    }
}

/// What one response of the model left to do: the answers to its tool calls, which are
/// empty when the response had none.
struct Response {
    usage: Usage,
    answers: Vec<ResponseItem>,
}

/// The state of a response while it streams.
struct StreamingResponse {
    usage: Usage,
    tool_calls: ToolCalls,
}

impl StreamingResponse {
    /// Adds the completed `item` to the conversation, and starts it if it is a tool call.
    fn take_item(&mut self, item: ResponseItem, conversation: &mut Conversation) {
        if let ResponseItem::ToolCall {
            call_id,
            name,
            arguments,
            ..
        } = &item
        {
            self.tool_calls.start(call_id.clone(), name, arguments);
        }
        conversation.items.push(item);
    }
}

/// What ends a wait during a response.
enum Wake {
    Interrupted(Stop),
    Model(Option<Result<ModelEvent, ProviderError>>),
    ToolFinished(Finished),
}

/// Connects, reads one response and waits for its tool calls. Returning drops the stream,
/// which cancels the response, and the tool calls, which aborts them.
async fn stream_response(
    provider: &dyn Provider,
    config: &Config,
    conversation: &mut Conversation,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    events: &mpsc::UnboundedSender<Event>,
) -> Result<Response, Stop> {
    let mut stream = tokio::select! {
        stop = interrupted(commands) => return Err(stop),
        stream = provider.stream(conversation) => stream?,
    };
    let mut response = StreamingResponse {
        usage: Usage::default(),
        tool_calls: ToolCalls::new(config, events.clone()),
    };

    loop {
        let wake = wait_for_model_or_tool(&mut stream, &mut response.tool_calls, commands).await;
        match wake {
            Wake::Interrupted(stop) => return Err(stop),
            Wake::ToolFinished(finished) => response.tool_calls.finish(finished),
            Wake::Model(event) => {
                let event = event.ok_or(ProviderError::StreamClosed)??;
                if handle_model_event(event, &mut response, conversation, events).is_break() {
                    break;
                }
            }
        }
    }

    wait_for_tool_calls(&mut response.tool_calls, commands).await?;

    Ok(Response {
        usage: response.usage,
        answers: response.tool_calls.into_answers(),
    })
}

/// Breaks when the response is complete.
fn handle_model_event(
    event: ModelEvent,
    response: &mut StreamingResponse,
    conversation: &mut Conversation,
    events: &mpsc::UnboundedSender<Event>,
) -> ControlFlow<()> {
    match event {
        ModelEvent::TextChunk(text) => {
            let _ = events.send(Event::TextChunk(text));
            ControlFlow::Continue(())
        }
        ModelEvent::ItemCompleted(item) => {
            response.take_item(item, conversation);
            ControlFlow::Continue(())
        }
        ModelEvent::Done { response_id, usage } => {
            conversation.record_stored_response(response_id);
            response.usage = usage;
            ControlFlow::Break(())
        }
    }
}

async fn wait_for_model_or_tool(
    stream: &mut ModelEventStream,
    tool_calls: &mut ToolCalls,
    commands: &mut mpsc::UnboundedReceiver<Command>,
) -> Wake {
    tokio::select! {
        stop = interrupted(commands) => Wake::Interrupted(stop),
        event = stream.recv() => Wake::Model(event),
        Some(finished) = tool_calls.next_finished() => Wake::ToolFinished(finished),
    }
}

async fn wait_for_tool_calls(
    tool_calls: &mut ToolCalls,
    commands: &mut mpsc::UnboundedReceiver<Command>,
) -> Result<(), Stop> {
    while tool_calls.is_running() {
        tokio::select! {
            stop = interrupted(commands) => return Err(stop),
            Some(finished) = tool_calls.next_finished() => tool_calls.finish(finished),
        }
    }

    Ok(())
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
