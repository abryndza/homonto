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
const MAX_TURN_REQUESTS_VARIABLE: &str = "HARNESS_MAX_TURN_REQUESTS";
const DEFAULT_MAX_TURN_REQUESTS: usize = 25;

/// How the agent runs tool calls.
pub struct Config {
    /// The most tool calls that run at the same time.
    pub max_tool_concurrency: usize,
    /// The most requests to the model in one turn.
    pub max_turn_requests: usize,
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
            max_turn_requests: env::read_positive_number(
                MAX_TURN_REQUESTS_VARIABLE,
                DEFAULT_MAX_TURN_REQUESTS,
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
    TurnFailed(TurnError),
    TurnCancelled,
}

/// Why a turn failed.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum TurnError {
    #[error("{0}")]
    Provider(#[from] ProviderError),

    /// A panic in a tool task is a bug in the program, not an answer for the model.
    #[error("a tool crashed (internal error)")]
    ToolPanicked,

    #[error(
        "the turn reached the limit of {limit} requests; set {MAX_TURN_REQUESTS_VARIABLE} to change it"
    )]
    TooManyRequests { limit: usize },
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
    Failed(TurnError),
}

impl From<TurnError> for Stop {
    fn from(error: TurnError) -> Self {
        Self::Failed(error)
    }
}

impl From<ProviderError> for Stop {
    fn from(error: ProviderError) -> Self {
        Self::Failed(error.into())
    }
}

/// Everything between a user message and the final answer. A failed or cancelled turn keeps
/// what happened, and every tool call it left without an answer gets an aborted answer.
async fn run_turn(
    provider: &dyn Provider,
    config: &Config,
    conversation: &mut Conversation,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    events: &mpsc::UnboundedSender<Event>,
) -> TurnEnd {
    // A closed receiver means the front end is gone; the agent ends with its command sender.
    match run_responses(provider, config, conversation, commands, events).await {
        Ok(usage) => {
            let _ = events.send(Event::TurnDone { usage });
            TurnEnd::Finished
        }
        Err(Stop::Cancelled) => {
            let _ = events.send(Event::TurnCancelled);
            TurnEnd::Finished
        }
        Err(Stop::CommandsClosed) => TurnEnd::CommandsClosed,
        Err(Stop::Failed(error)) => {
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

    for request_number in 1.. {
        let response = stream_response(provider, config, conversation, commands, events).await?;
        usage += response.usage;

        if !response.had_tool_calls {
            return Ok(usage);
        }
        // The answers of the last response are in the conversation, so it stays valid.
        if request_number == config.max_turn_requests {
            return Err(TurnError::TooManyRequests {
                limit: config.max_turn_requests,
            }
            .into());
        }
    }
    unreachable!("the range of request numbers has no end")
}

/// What one response of the model left behind.
struct Response {
    usage: Usage,
    had_tool_calls: bool,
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

/// Connects, reads one response and waits for its tool calls. However it ends, the answers of
/// its tool calls go into the conversation: the real ones, and aborted ones for the calls that
/// did not finish. Returning drops the stream, which cancels the response.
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

    let first_item = conversation.items.len();

    let outcome = read_response(&mut stream, &mut response, conversation, commands, events).await;

    if outcome.is_err() {
        keep_only_tool_calls(&mut conversation.items, first_item);
    }
    let answers = response.tool_calls.into_answers();
    let had_tool_calls = !answers.is_empty();
    conversation.items.extend(answers);
    outcome?;

    Ok(Response {
        usage: response.usage,
        had_tool_calls,
    })
}

/// A response that did not complete keeps only its tool calls, which get answers. The rest of
/// it is partial and is dropped, so the next request does not carry half an answer.
fn keep_only_tool_calls(items: &mut Vec<ResponseItem>, first_item: usize) {
    let response_items = items.split_off(first_item);
    items.extend(
        response_items
            .into_iter()
            .filter(|item| matches!(item, ResponseItem::ToolCall { .. })),
    );
}

async fn read_response(
    stream: &mut ModelEventStream,
    response: &mut StreamingResponse,
    conversation: &mut Conversation,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    events: &mpsc::UnboundedSender<Event>,
) -> Result<(), Stop> {
    loop {
        let wake = wait_for_model_or_tool(stream, &mut response.tool_calls, commands).await;
        match wake {
            Wake::Interrupted(stop) => return Err(stop),
            Wake::ToolFinished(finished) => response.tool_calls.finish(finished)?,
            Wake::Model(event) => {
                let event = event.ok_or(ProviderError::StreamClosed)??;
                if handle_model_event(event, response, conversation, events).is_break() {
                    break;
                }
            }
        }
    }

    wait_for_tool_calls(&mut response.tool_calls, commands).await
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
            Some(finished) = tool_calls.next_finished() => tool_calls.finish(finished)?,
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
