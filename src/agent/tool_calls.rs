//! The tool calls of one response. A call starts as soon as its item is completed, so the
//! calls run while the response streams and at the same time as each other.

use std::sync::Arc;

use tokio::{
    sync::Semaphore,
    task::{JoinError, JoinSet},
};

use super::Config;
use crate::{
    conversation::ResponseItem,
    tool::{BuildTool, ToolCall, ToolError, ToolOutput},
};

/// The end of a running call: its position among the calls of the response and its answer.
pub(super) type Finished = Result<(usize, ResponseItem), JoinError>;

pub(super) struct ToolCalls {
    build_tool: BuildTool,
    permits: Arc<Semaphore>,
    /// Dropping the set aborts the calls that still run.
    running: JoinSet<(usize, ResponseItem)>,
    answers: Vec<(usize, ResponseItem)>,
    started: usize,
}

impl ToolCalls {
    pub(super) fn new(config: &Config) -> Self {
        Self {
            build_tool: config.build_tool.clone(),
            permits: Arc::new(Semaphore::new(config.max_tool_concurrency)),
            running: JoinSet::new(),
            answers: Vec::new(),
            started: 0,
        }
    }

    /// Starts the call. A call the program can't run (unknown tool, invalid arguments) is
    /// answered at once with its error.
    pub(super) fn start(&mut self, call_id: String, name: &str, arguments: &str) {
        let position = self.started;
        self.started += 1;

        match (self.build_tool)(name, arguments) {
            Ok(tool_call) => self.spawn(position, call_id, tool_call),
            Err(error) => self.answers.push((position, answer(call_id, Err(error)))),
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
            (position, answer(call_id, tool_call.run().await))
        });
    }

    pub(super) fn is_running(&self) -> bool {
        !self.running.is_empty()
    }

    /// Waits for the next running call to end. Returns `None` if no call is running.
    pub(super) async fn next_finished(&mut self) -> Option<Finished> {
        self.running.join_next().await
    }

    pub(super) fn finish(&mut self, finished: Finished) {
        match finished {
            Ok(position_and_answer) => self.answers.push(position_and_answer),
            // A panic in a tool is a bug in the program, not an answer for the model.
            // Nothing aborts a call but dropping the set, so the error is a panic.
            Err(error) => std::panic::resume_unwind(error.into_panic()),
        }
    }

    /// The answers in the order of the calls. Call this after no call is running.
    pub(super) fn into_answers(mut self) -> Vec<ResponseItem> {
        self.answers.sort_by_key(|(position, _)| *position);
        self.answers.into_iter().map(|(_, answer)| answer).collect()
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
