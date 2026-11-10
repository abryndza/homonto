//! The agent: owns the `Conversation` and runs turns. `spawn` runs it on its own task.

mod tool_queue;

use std::sync::Arc;

use tokio::{
    sync::mpsc,
    task::{JoinError, JoinHandle},
};
use tokio_util::sync::{CancellationToken, DropGuard};

use crate::{
    config::{Config, MAX_TURN_REQUESTS_VARIABLE},
    conversation::{Conversation, ResponseItem},
    provider::{ModelEvent, ModelEventStream, Provider, ProviderError, Usage},
};
use tool_queue::{ToolQueue, ToolResult};

/// What the front end asks of the agent.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    /// Starts a turn. During a turn it steers: the turn is cancelled first.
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

        // A closed receiver means the front end is gone, and the agent ends with it.
        let (outcome, event) = match turn.run().await {
            Ok(usage) => (TurnOutcome::Done, Event::TurnDone { usage }),
            Err(Stop::Cancelled) => (TurnOutcome::Cancelled, Event::TurnCancelled),
            Err(Stop::Failed(error)) => (TurnOutcome::Failed, Event::TurnFailed(error)),
        };
        let _ = self.events.send(event);
        outcome
    }
}

/// The ends of an agent that runs on its own task. Dropping the handle cancels the running
/// turn and ends the task.
pub struct AgentHandle {
    messages: mpsc::UnboundedSender<(String, CancellationToken)>,
    /// Cancels the turn of the last message when dropped.
    turn: Option<DropGuard>,
    pub events: mpsc::UnboundedReceiver<Event>,
    task: JoinHandle<()>,
}

impl AgentHandle {
    /// Starts a turn with the message. A turn that still runs is cancelled first (steer): the
    /// new turn starts after it has cleaned up.
    /// Fails if the task has ended.
    pub fn send(&mut self, user_message: String) -> Result<(), AgentStopped> {
        let cancel = CancellationToken::new();
        // Replacing the guard cancels the turn before.
        self.turn = Some(cancel.clone().drop_guard());
        self.messages
            .send((user_message, cancel))
            .map_err(|_| AgentStopped)
    }

    /// Cancels the running turn. Does nothing between turns.
    pub fn cancel(&mut self) {
        self.turn = None;
    }

    pub fn apply(&mut self, command: Command) -> Result<(), AgentStopped> {
        match command {
            Command::UserMessage(text) => self.send(text),
            Command::Cancel => {
                self.cancel();
                Ok(())
            }
        }
    }

    /// Cancels the running turn and gives the task, which ends after the turn.
    pub fn close(self) -> JoinHandle<()> {
        self.task
    }
}

/// The task of the agent has ended, so it takes no more messages.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("the agent has stopped")]
pub struct AgentStopped;

pub fn spawn(config: Arc<Config>) -> AgentHandle {
    let (messages, mut message_receiver) = mpsc::unbounded_channel::<(String, CancellationToken)>();
    let (event_sender, events) = mpsc::unbounded_channel();
    let mut agent = Agent::new(config, event_sender);
    let task = tokio::spawn(async move {
        while let Some((user_message, cancel)) = message_receiver.recv().await {
            agent.run_turn(user_message, cancel).await;
        }
    });

    AgentHandle {
        messages,
        turn: None,
        events,
        task,
    }
}

/// Why a turn stops before it is done.
enum Stop {
    Cancelled,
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

/// What one turn works with.
struct Turn<'a> {
    provider: &'a dyn Provider,
    config: &'a Config,
    conversation: &'a mut Conversation,
    cancel: &'a CancellationToken,
    events: &'a mpsc::UnboundedSender<Event>,
}

impl Turn<'_> {
    /// Returns the usage of all requests of the turn.
    async fn run(self) -> Result<Usage, Stop> {
        let mut usage = Usage::default();

        for _ in 1..=self.config.max_turn_requests() {
            let mut stream = connect(self.provider, self.conversation, self.cancel).await?;
            let mut response = StreamingResponse {
                usage: Usage::default(),
                tool_queue: ToolQueue::new(self.config),
                answers: Vec::new(),
                done: false,
            };
            let first_item = self.conversation.items.len();

            let outcome = read_response(
                &mut stream,
                &mut response,
                self.conversation,
                self.cancel,
                self.events,
            )
            .await;

            let had_tool_calls = finish_response(
                response.tool_queue,
                response.answers,
                self.conversation,
                first_item,
                outcome.is_err(),
            );
            outcome?;
            usage += response.usage;

            if !had_tool_calls {
                return Ok(usage);
            }
        }

        // The answers of the last response are in the conversation, so it stays valid.
        Err(Stop::Failed(TurnError::TooManyRequests {
            limit: self.config.max_turn_requests(),
        }))
    }
}

/// The state of a response while it streams.
struct StreamingResponse {
    usage: Usage,
    tool_queue: ToolQueue,
    /// The answers taken off the queue, in the order of the calls.
    answers: Vec<ResponseItem>,
    /// The model sent `Done`. The tool calls may still run.
    done: bool,
}

/// What the loop of a response reacts to. A cancel is not here: it ends the wait with a `Stop`.
enum Input {
    Model(ModelEvent),
    /// The first call in the queue has ended and left it.
    ToolAnswer(Result<(String, ToolResult), JoinError>),
}

/// Sends the request. A cancel while it connects ends the turn.
async fn connect(
    provider: &dyn Provider,
    conversation: &Conversation,
    cancel: &CancellationToken,
) -> Result<ModelEventStream, Stop> {
    tokio::select! {
        () = cancel.cancelled() => Err(Stop::Cancelled),
        stream = provider.stream(conversation) => Ok(stream?),
    }
}

/// However a response ends, the answers of its tool calls go into the conversation: the ones
/// taken off the queue, and aborted ones for the calls left in it. A response that failed
/// keeps only its tool calls. Returns whether the response had tool calls.
fn finish_response(
    tool_queue: ToolQueue,
    answers: Vec<ResponseItem>,
    conversation: &mut Conversation,
    first_item: usize,
    failed: bool,
) -> bool {
    if failed {
        keep_only_tool_calls(&mut conversation.items, first_item);
    }
    let had_tool_calls = !answers.is_empty() || !tool_queue.is_empty();
    conversation.items.extend(answers);
    conversation.items.extend(tool_queue.into_aborted_answers());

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
/// It ends when the model is done and all its tool calls have left the queue. Tool events
/// reach the front end only from here.
async fn read_response(
    stream: &mut ModelEventStream,
    response: &mut StreamingResponse,
    conversation: &mut Conversation,
    cancel: &CancellationToken,
    events: &mpsc::UnboundedSender<Event>,
) -> Result<(), Stop> {
    while !response.done || !response.tool_queue.is_empty() {
        match next_input(stream, response, cancel).await? {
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
                    start_tool_call(&mut response.tool_queue, events, call_id, name, arguments);
                }
                conversation.items.push(item);
            }
            Input::Model(ModelEvent::Done { response_id, usage }) => {
                conversation.record_stored_response(response_id);
                response.usage = usage;
                response.done = true;
            }
            Input::ToolAnswer(answered) => {
                let answer = finish_tool_call(events, answered)?;
                response.answers.push(answer);
            }
        }
    }

    Ok(())
}

fn start_tool_call(
    tool_queue: &mut ToolQueue,
    events: &mpsc::UnboundedSender<Event>,
    call_id: &str,
    name: &str,
    arguments: &str,
) {
    let description = tool_queue.start(call_id.to_owned(), name, arguments);
    let _ = events.send(Event::ToolStarted {
        call_id: call_id.to_owned(),
        description,
    });
}

/// Tells the front end that the call ended, and gives its answer for the conversation.
fn finish_tool_call(
    events: &mpsc::UnboundedSender<Event>,
    answered: Result<(String, ToolResult), JoinError>,
) -> Result<ResponseItem, TurnError> {
    // Nothing aborts a call but dropping the queue, so a join error is a panic.
    let (call_id, result) = answered.map_err(|_| TurnError::ToolPanicked)?;
    let _ = events.send(Event::ToolFinished {
        call_id: call_id.clone(),
        result: match &result {
            Ok(output) => Ok(output.text().to_owned()),
            Err(error) => Err(error.to_string()),
        },
    });

    Ok(tool_queue::answer(call_id, &result))
}

/// Waits for the next thing to react to. The stream is not read after `Done`.
async fn next_input(
    stream: &mut ModelEventStream,
    response: &mut StreamingResponse,
    cancel: &CancellationToken,
) -> Result<Input, Stop> {
    tokio::select! {
        () = cancel.cancelled() => Err(Stop::Cancelled),
        event = stream.recv(), if !response.done => {
            let event = event.ok_or(ProviderError::StreamClosed)??;
            Ok(Input::Model(event))
        }
        Some(answered) = response.tool_queue.next_answer() => Ok(Input::ToolAnswer(answered)),
    }
}
