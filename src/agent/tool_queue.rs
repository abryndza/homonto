//! The tool calls of one response, as a queue in the order of the calls. A call starts as
//! soon as its item is completed, so the calls run while the response streams and at the
//! same time as each other. An entry leaves the queue only with an answer, so no tool call
//! goes into the conversation without one.

use std::{collections::VecDeque, sync::Arc};

use tokio::{
    sync::{Semaphore, mpsc},
    task::{JoinError, JoinSet},
};

use super::{Event, TurnError};
use crate::{
    config::Config,
    conversation::ResponseItem,
    tool::{BuildTool, ToolCall, ToolError, ToolOutput},
};

type ToolResult = Result<ToolOutput, ToolError>;

/// The end of a running call: its position among the calls of the response, its call id
/// and what it returned.
pub(super) type Finished = Result<(usize, String, ToolResult), JoinError>;

pub(super) struct ToolQueue {
    build_tool: BuildTool,
    permits: Arc<Semaphore>,
    /// Dropping the set aborts the calls that still run.
    running: JoinSet<(usize, String, ToolResult)>,
    /// One entry per started call, in the order of the calls.
    calls: VecDeque<Call>,
    events: mpsc::UnboundedSender<Event>,
}

impl ToolQueue {
    pub(super) fn new(config: &Config, events: mpsc::UnboundedSender<Event>) -> Self {
        Self {
            build_tool: config.build_tool().clone(),
            permits: Arc::new(Semaphore::new(config.max_tool_concurrency())),
            running: JoinSet::new(),
            calls: VecDeque::new(),
            events,
        }
    }

    /// Starts the call. A call the program can't run (unknown tool, invalid arguments) is
    /// answered at once with its error.
    pub(super) fn start(&mut self, call_id: String, name: &str, arguments: &str) {
        let position = self.calls.len();
        self.calls.push_back(Call {
            call_id: call_id.clone(),
            answer: None,
        });

        match (self.build_tool)(name, arguments) {
            Ok(tool_call) => {
                self.send_started(&call_id, tool_call.describe());
                self.spawn(position, call_id, tool_call);
            }
            Err(error) => {
                self.send_started(&call_id, describe_unbuilt(name, arguments));
                self.record(position, call_id, Err(error));
            }
        }
    }

    fn spawn(&mut self, position: usize, call_id: String, tool_call: Box<dyn ToolCall>) {
        // TEMPORARY: no tool is unsafe yet, so this cannot fire. It must be replaced by batch
        // scheduling (consecutive concurrency-safe calls run together, any other call alone)
        // together with the first tool that changes anything.
        assert!(
            tool_call.is_concurrency_safe(),
            "scheduling of calls that are not concurrency-safe is not implemented"
        );

        let permits = self.permits.clone();
        self.running.spawn(async move {
            // The semaphore is never closed, so waiting for a permit cannot fail.
            let _permit = permits.acquire_owned().await;
            (position, call_id, tool_call.run().await)
        });
    }

    pub(super) fn is_running(&self) -> bool {
        !self.running.is_empty()
    }

    /// Waits for the next running call to end. Returns `None` if no call is running.
    pub(super) async fn next_finished(&mut self) -> Option<Finished> {
        self.running.join_next().await
    }

    /// Records the ended call. A panic in a tool is a bug in the program, not an answer for the
    /// model: it fails the turn, and the call stays without an answer.
    pub(super) fn finish(&mut self, finished: Finished) -> Result<(), TurnError> {
        // Nothing aborts a call but dropping the set, so a join error is a panic.
        let (position, call_id, result) = finished.map_err(|_| TurnError::ToolPanicked)?;
        self.record(position, call_id, result);

        Ok(())
    }

    fn send_started(&self, call_id: &str, description: String) {
        let _ = self.events.send(Event::ToolStarted {
            call_id: call_id.to_owned(),
            description,
        });
    }

    /// Tells the front end that the call ended, and keeps its answer.
    fn record(&mut self, position: usize, call_id: String, result: ToolResult) {
        let _ = self.events.send(Event::ToolFinished {
            call_id: call_id.clone(),
            result: match &result {
                Ok(output) => Ok(output.text().to_owned()),
                Err(error) => Err(error.to_string()),
            },
        });
        self.calls[position].answer = Some(answer(call_id, result));
    }

    /// Empties the queue: the answers in the order of the calls. Drops the calls that still
    /// run, and gives each of them an aborted answer.
    pub(super) fn into_answers(self) -> Vec<ResponseItem> {
        self.calls
            .into_iter()
            .map(|call| call.answer.unwrap_or_else(|| aborted_answer(call.call_id)))
            .collect()
    }
}

struct Call {
    call_id: String,
    /// `None` until the call ends.
    answer: Option<ResponseItem>,
}

fn aborted_answer(call_id: String) -> ResponseItem {
    ResponseItem::ToolAnswer {
        call_id,
        text: "aborted: the call did not finish".to_owned(),
        is_error: true,
    }
}

fn answer(call_id: String, result: ToolResult) -> ResponseItem {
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

/// The most characters of the arguments shown for a call that cannot be built.
const SHOWN_ARGUMENT_CHARS: usize = 80;

fn describe_unbuilt(name: &str, arguments: &str) -> String {
    let shown: String = arguments.chars().take(SHOWN_ARGUMENT_CHARS).collect();
    let cut = if arguments.chars().count() > SHOWN_ARGUMENT_CHARS {
        "..."
    } else {
        ""
    };
    format!("{name} {shown}{cut}")
}
