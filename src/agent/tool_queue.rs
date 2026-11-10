//! The tool calls of one response, as a queue in the order of the calls. A call starts as
//! soon as its item is completed, so the calls run while the response streams. The agent loop
//! waits only for the first call in the queue and takes it off with its answer, so answers
//! leave in the order of the calls and every entry leaves with an answer.

use std::{collections::VecDeque, sync::Arc};

use tokio::{
    sync::{RwLock, oneshot},
    task::JoinError,
};
use tokio_util::task::AbortOnDropHandle;

use crate::{
    config::Config,
    conversation::ResponseItem,
    tool::{BuildTool, ToolCall, ToolError, ToolOutput},
};

pub(super) type ToolResult = Result<ToolOutput, ToolError>;

/// The most readers a tokio `RwLock` allows.
const MAX_READERS: u32 = u32::MAX >> 3;

pub(super) struct ToolQueue {
    build_tool: BuildTool,
    /// A concurrency-safe call runs under a read lock, with at most `max_tool_concurrency()`
    /// of them at once. Any other call takes the write lock and runs alone.
    lock: Arc<RwLock<()>>,
    /// Resolves when the last started call has its lock. The next call asks for the lock only
    /// then, so the calls get the lock in the order of the calls.
    last_locked: Option<oneshot::Receiver<()>>,
    calls: VecDeque<Call>,
}

struct Call {
    call_id: String,
    state: CallState,
}

enum CallState {
    /// Dropping the handle aborts the call.
    Running(AbortOnDropHandle<ToolResult>),
    /// A call the program can't run (unknown tool, invalid arguments) is answered at once
    /// with its error.
    Answered(ToolResult),
}

impl ToolQueue {
    pub(super) fn new(config: &Config) -> Self {
        let max_readers = u32::try_from(config.max_tool_concurrency())
            .unwrap_or(MAX_READERS)
            .min(MAX_READERS);
        Self {
            build_tool: config.build_tool().clone(),
            lock: Arc::new(RwLock::with_max_readers((), max_readers)),
            last_locked: None,
            calls: VecDeque::new(),
        }
    }

    /// Puts the call at the end of the queue and starts it. Returns what it does, for the user.
    pub(super) fn start(&mut self, call_id: String, name: &str, arguments: &str) -> String {
        let (state, description) = match (self.build_tool)(name, arguments) {
            Ok(tool_call) => {
                let description = tool_call.describe();
                (CallState::Running(self.spawn(tool_call)), description)
            }
            Err(error) => (
                CallState::Answered(Err(error)),
                describe_unbuilt(name, arguments),
            ),
        };
        self.calls.push_back(Call { call_id, state });

        description
    }

    fn spawn(&mut self, tool_call: Box<dyn ToolCall>) -> AbortOnDropHandle<ToolResult> {
        let (locked, last_locked) = oneshot::channel();
        let previous = self.last_locked.replace(last_locked);
        let lock = self.lock.clone();

        AbortOnDropHandle::new(tokio::spawn(async move {
            // A dropped sender means the call before has ended, so this one is next anyway.
            if let Some(previous) = previous {
                let _ = previous.await;
            }
            run_locked(tool_call, &lock, locked).await
        }))
    }

    pub(super) fn is_empty(&self) -> bool {
        self.calls.is_empty()
    }

    /// Waits for the first call in the queue and takes it off with its call id and result.
    /// Returns `None` if the queue is empty. A panic in the tool is a bug in the program, not
    /// an answer for the model: the call stays in the queue, without an answer.
    ///
    /// Cancel-safe: the call leaves the queue only after the wait has ended.
    pub(super) async fn next_answer(&mut self) -> Option<Result<(String, ToolResult), JoinError>> {
        let first = self.calls.front_mut()?;
        if let CallState::Running(handle) = &mut first.state {
            match handle.await {
                Ok(result) => first.state = CallState::Answered(result),
                Err(error) => return Some(Err(error)),
            }
        }

        let call = self.calls.pop_front()?;
        let CallState::Answered(result) = call.state else {
            unreachable!("the first call was answered above");
        };
        Some(Ok((call.call_id, result)))
    }

    /// Empties the queue: every call left gets an aborted answer, in the order of the calls.
    /// Drops the calls that still run.
    pub(super) fn into_aborted_answers(self) -> Vec<ResponseItem> {
        self.calls
            .into_iter()
            .map(|call| aborted_answer(call.call_id))
            .collect()
    }
}

/// Runs the call under its lock, and says through `locked` when it has the lock.
async fn run_locked(
    tool_call: Box<dyn ToolCall>,
    lock: &RwLock<()>,
    locked: oneshot::Sender<()>,
) -> ToolResult {
    if tool_call.is_concurrency_safe() {
        let _shared = lock.read().await;
        let _ = locked.send(());
        tool_call.run().await
    } else {
        let _alone = lock.write().await;
        let _ = locked.send(());
        tool_call.run().await
    }
}

fn aborted_answer(call_id: String) -> ResponseItem {
    ResponseItem::ToolAnswer {
        call_id,
        text: "aborted: the call did not finish".to_owned(),
        is_error: true,
    }
}

pub(super) fn answer(call_id: String, result: &ToolResult) -> ResponseItem {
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
