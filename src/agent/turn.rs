use futures_util::StreamExt;
use tokio::task::JoinError;
use tokio_util::sync::CancellationToken;

use super::{
    Event, EventSender,
    tool_queue::{self, ToolQueue, ToolResult},
};
use crate::{
    config::{Config, MAX_TURN_REQUESTS_VARIABLE},
    conversation::{Conversation, ResponseItem},
    provider::{
        ModelEvent, ModelEvents, ModelRequest, Provider, ProviderCursor, ProviderError, Usage,
    },
};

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

pub(super) enum Stop {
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

pub(super) struct Turn<'a> {
    pub(super) provider: &'a dyn Provider,
    pub(super) config: &'a Config,
    pub(super) conversation: &'a mut Conversation,
    /// Replaced only when a response completes, so a cancelled or failed response leaves the
    /// cursor of the last completed one, whose items are still in the conversation unchanged.
    pub(super) cursor: &'a mut Option<ProviderCursor>,
    pub(super) cancel: &'a CancellationToken,
    pub(super) events: &'a EventSender,
}

impl Turn<'_> {
    /// Returns the usage of all requests of the turn.
    pub(super) async fn run(self) -> Result<Usage, Stop> {
        let mut usage = Usage::default();

        for _ in 1..=self.config.max_turn_requests() {
            let request = ModelRequest {
                system_prompt: &self.conversation.system_prompt,
                items: &self.conversation.items,
                tools: self.config.tool_specs(),
                cursor: self.cursor.as_ref(),
            };
            let mut stream = connect(self.provider, request, self.cancel).await?;
            let mut response = StreamingResponse {
                usage: Usage::default(),
                cursor: None,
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
            *self.cursor = response.cursor;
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

struct StreamingResponse {
    usage: Usage,
    cursor: Option<ProviderCursor>,
    tool_queue: ToolQueue,
    answers: Vec<ResponseItem>,
    /// The model sent `Done`. The tool calls may still run.
    done: bool,
}

/// A cancel is not here: it ends the wait with a `Stop`.
enum Input {
    Model(ModelEvent),
    ToolAnswer(Result<(String, ToolResult), JoinError>),
}

/// A cancel while it connects ends the turn.
async fn connect(
    provider: &dyn Provider,
    request: ModelRequest<'_>,
    cancel: &CancellationToken,
) -> Result<ModelEvents, Stop> {
    tokio::select! {
        () = cancel.cancelled() => Err(Stop::Cancelled),
        stream = provider.stream(request) => Ok(stream?),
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
    stream: &mut ModelEvents,
    response: &mut StreamingResponse,
    conversation: &mut Conversation,
    cancel: &CancellationToken,
    events: &EventSender,
) -> Result<(), Stop> {
    while !response.done || !response.tool_queue.is_empty() {
        match next_input(stream, response, cancel).await? {
            Input::Model(ModelEvent::TextChunk(text)) => {
                events.emit(Event::TextChunk(text));
            }
            Input::Model(ModelEvent::ReasoningPartStarted) => {
                events.emit(Event::ReasoningPartStarted);
            }
            Input::Model(ModelEvent::ReasoningPartFinished(text)) => {
                events.emit(Event::ReasoningPartFinished(text));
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
            Input::Model(ModelEvent::Done { cursor, usage }) => {
                response.cursor = cursor;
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
    events: &EventSender,
    call_id: &str,
    name: &str,
    arguments: &str,
) {
    let description = tool_queue.push(call_id.to_owned(), name, arguments);
    events.emit(Event::ToolStarted {
        call_id: call_id.to_owned(),
        description,
    });
}

fn finish_tool_call(
    events: &EventSender,
    answered: Result<(String, ToolResult), JoinError>,
) -> Result<ResponseItem, TurnError> {
    // Nothing aborts a call but dropping the queue, so a join error is a panic.
    let (call_id, result) = answered.map_err(|_| TurnError::ToolPanicked)?;
    events.emit(Event::ToolFinished {
        call_id: call_id.clone(),
        result: match &result {
            Ok(output) => Ok(output.text().to_owned()),
            Err(error) => Err(error.to_string()),
        },
    });

    Ok(tool_queue::answer(call_id, &result))
}

/// The stream is not read after `Done`.
async fn next_input(
    stream: &mut ModelEvents,
    response: &mut StreamingResponse,
    cancel: &CancellationToken,
) -> Result<Input, Stop> {
    tokio::select! {
        () = cancel.cancelled() => Err(Stop::Cancelled),
        event = stream.next(), if !response.done => {
            let event = event.ok_or(ProviderError::StreamClosed)??;
            Ok(Input::Model(event))
        }
        Some(answered) = response.tool_queue.next_answer() => Ok(Input::ToolAnswer(answered)),
    }
}
