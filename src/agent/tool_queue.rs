//! The tool calls of one response, in the order of the calls. A call starts as soon as its
//! item is completed, so the calls run while the response streams. The agent loop takes the
//! answers off in the order of the calls, and every call that is not taken off gets an
//! aborted answer.

use std::{collections::VecDeque, future::Future, pin::Pin, sync::Arc};

use futures_util::{StreamExt, future::ready, stream::FuturesOrdered};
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

type CallFuture = Pin<Box<dyn Future<Output = Result<ToolResult, JoinError>> + Send>>;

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
    /// Dropping it aborts the calls.
    in_flight: FuturesOrdered<CallFuture>,
    /// The call ids of the calls not taken off yet, in the same order.
    call_ids: VecDeque<String>,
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
            in_flight: FuturesOrdered::new(),
            call_ids: VecDeque::new(),
        }
    }

    /// Puts the call at the end of the queue and starts it. Returns what it does, for the user.
    /// A call the program can't run (unknown tool, invalid arguments) is answered at once
    /// with its error, without a task.
    pub(super) fn push(&mut self, call_id: String, name: &str, arguments: &str) -> String {
        let (description, future): (String, CallFuture) = match (self.build_tool)(name, arguments) {
            Ok(tool_call) => (tool_call.describe(), Box::pin(self.spawn(tool_call))),
            Err(error) => (
                describe_unbuilt(name, arguments),
                Box::pin(ready(Ok(Err(error)))),
            ),
        };
        self.call_ids.push_back(call_id);
        self.in_flight.push_back(future);

        description
    }

    fn spawn(&mut self, tool_call: Box<dyn ToolCall>) -> AbortOnDropHandle<ToolResult> {
        let (locked, last_locked) = oneshot::channel();
        let previous = self.last_locked.replace(last_locked);
        let lock = self.lock.clone();

        AbortOnDropHandle::new(tokio::spawn(async move {
            if let Some(previous) = previous {
                #[expect(
                    clippy::let_underscore_must_use,
                    reason = "a dropped sender means the call before has ended, so this one is next anyway"
                )]
                let _ = previous.await;
            }
            run_locked(tool_call, &lock, locked).await
        }))
    }

    pub(super) fn is_empty(&self) -> bool {
        self.in_flight.is_empty()
    }

    /// Waits for the first call in the queue and takes it off with its call id and result.
    /// Returns `None` if the queue is empty. A panic in the tool is a bug in the program, not
    /// an answer for the model: its call id stays, so the call gets an aborted answer. After a
    /// panic the queue is good only for `into_aborted_answers`.
    ///
    /// Cancel-safe, because `FuturesOrdered::next` is.
    pub(super) async fn next_answer(&mut self) -> Option<Result<(String, ToolResult), JoinError>> {
        match self.in_flight.next().await? {
            Ok(result) => Some(Ok((self.call_ids.pop_front()?, result))),
            Err(panic) => Some(Err(panic)),
        }
    }

    /// Empties the queue: every call left gets an aborted answer, in the order of the calls.
    /// Drops the calls that still run.
    pub(super) fn into_aborted_answers(self) -> Vec<ResponseItem> {
        self.call_ids.into_iter().map(aborted_answer).collect()
    }
}

async fn run_locked(
    tool_call: Box<dyn ToolCall>,
    lock: &RwLock<()>,
    locked: oneshot::Sender<()>,
) -> ToolResult {
    if tool_call.is_concurrency_safe() {
        let _shared = lock.read().await;
        tell_next_call(locked);
        tool_call.run().await
    } else {
        let _alone = lock.write().await;
        tell_next_call(locked);
        tool_call.run().await
    }
}

/// Only dropping the queue drops the receiver, and that aborts every later call.
#[expect(
    clippy::let_underscore_must_use,
    reason = "a failed send means no call waits for this one"
)]
fn tell_next_call(locked: oneshot::Sender<()>) {
    let _ = locked.send(());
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
