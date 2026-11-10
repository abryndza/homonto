//! The agent: a task that lives for the whole session, owns the `Conversation` and runs turns.

mod tool_calls;

use std::sync::Arc;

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

/// Everything between a user message and the final answer: send a request, read the response,
/// and ask the model again after a response with tool calls, up to `max_turn_requests` times.
/// A failed or cancelled turn keeps what happened, and every tool call it left without an
/// answer gets an aborted answer. Returning drops the stream, which cancels the response.
async fn run_turn(
    provider: &dyn Provider,
    config: &Config,
    conversation: &mut Conversation,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    events: &mpsc::UnboundedSender<Event>,
) -> TurnEnd {
    let mut usage = Usage::default();

    let stop = 'requests: {
        for _ in 1..=config.max_turn_requests {
            let mut stream = match connect(provider, conversation, commands).await {
                Ok(stream) => stream,
                Err(stop) => break 'requests stop,
            };
            let mut response = StreamingResponse {
                usage: Usage::default(),
                tool_calls: ToolCalls::new(config, events.clone()),
                done: false,
            };
            let first_item = conversation.items.len();

            let outcome =
                read_response(&mut stream, &mut response, conversation, commands, events).await;

            let had_tool_calls = finish_response(
                response.tool_calls,
                conversation,
                first_item,
                outcome.is_err(),
            );
            if let Err(stop) = outcome {
                break 'requests stop;
            }
            usage += response.usage;

            if !had_tool_calls {
                // A closed receiver means the front end is gone; the agent ends with its
                // command sender.
                let _ = events.send(Event::TurnDone { usage });
                return TurnEnd::Finished;
            }
        }

        // The answers of the last response are in the conversation, so it stays valid.
        Stop::Failed(TurnError::TooManyRequests {
            limit: config.max_turn_requests,
        })
    };

    match stop {
        Stop::Cancelled => {
            let _ = events.send(Event::TurnCancelled);
            TurnEnd::Finished
        }
        Stop::CommandsClosed => TurnEnd::CommandsClosed,
        Stop::Failed(error) => {
            let _ = events.send(Event::TurnFailed(error));
            TurnEnd::Finished
        }
    }
}

/// The state of a response while it streams.
struct StreamingResponse {
    usage: Usage,
    tool_calls: ToolCalls,
    /// The model sent `Done`. The tool calls may still run.
    done: bool,
}

/// What the loop of a response reacts to. Commands are not here: a cancel ends the wait with
/// a `Stop`, and a user message during a turn is ignored.
enum Input {
    Model(ModelEvent),
    ToolFinished(Finished),
}

/// Sends the request. A cancel while it connects ends the turn.
async fn connect(
    provider: &dyn Provider,
    conversation: &Conversation,
    commands: &mut mpsc::UnboundedReceiver<Command>,
) -> Result<ModelEventStream, Stop> {
    tokio::select! {
        stop = interrupted(commands) => Err(stop),
        stream = provider.stream(conversation) => Ok(stream?),
    }
}

/// However a response ends, the answers of its tool calls go into the conversation: the real
/// ones, and aborted ones for the calls that did not finish. A response that failed keeps only
/// its tool calls. Returns whether the response had tool calls.
fn finish_response(
    tool_calls: ToolCalls,
    conversation: &mut Conversation,
    first_item: usize,
    failed: bool,
) -> bool {
    if failed {
        keep_only_tool_calls(&mut conversation.items, first_item);
    }
    let answers = tool_calls.into_answers();
    let had_tool_calls = !answers.is_empty();
    conversation.items.extend(answers);

    had_tool_calls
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

/// The loop of one response: every event that can happen is handled in the `match` below.
/// It ends when the model is done and all its tool calls have ended.
async fn read_response(
    stream: &mut ModelEventStream,
    response: &mut StreamingResponse,
    conversation: &mut Conversation,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    events: &mpsc::UnboundedSender<Event>,
) -> Result<(), Stop> {
    while !response.done || response.tool_calls.is_running() {
        match next_input(stream, response, commands).await? {
            Input::Model(ModelEvent::TextChunk(text)) => {
                let _ = events.send(Event::TextChunk(text));
            }
            Input::Model(ModelEvent::ItemCompleted(item)) => {
                if let ResponseItem::ToolCall {
                    call_id,
                    name,
                    arguments,
                    ..
                } = &item
                {
                    response.tool_calls.start(call_id.clone(), name, arguments);
                }
                conversation.items.push(item);
            }
            Input::Model(ModelEvent::Done { response_id, usage }) => {
                conversation.record_stored_response(response_id);
                response.usage = usage;
                response.done = true;
            }
            Input::ToolFinished(finished) => response.tool_calls.finish(finished)?,
        }
    }

    Ok(())
}

/// Waits for the next thing to react to. The stream is not read after `Done`.
async fn next_input(
    stream: &mut ModelEventStream,
    response: &mut StreamingResponse,
    commands: &mut mpsc::UnboundedReceiver<Command>,
) -> Result<Input, Stop> {
    tokio::select! {
        stop = interrupted(commands) => Err(stop),
        event = stream.recv(), if !response.done => {
            let event = event.ok_or(ProviderError::StreamClosed)??;
            Ok(Input::Model(event))
        }
        Some(finished) = response.tool_calls.next_finished() => Ok(Input::ToolFinished(finished)),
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
