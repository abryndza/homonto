use std::collections::VecDeque;
use std::mem::take;
use std::panic::resume_unwind;

use async_trait::async_trait;
use serde_json::Value;
use tokio::task::JoinSet;

use crate::agent::AgentEvent;
use crate::provider::Input;
use crate::tool::{ToolError, ToolExecution, ToolResult, tools_factory};

const ABORTED: &str = "aborted before the tool finished";

/// Runs the tools the model calls, batch after batch, while the agent loop polls `next_event`. It
/// holds the calls of one response: `take_answers` ends them and makes room for the next response.
pub(super) struct ToolsOrchestrator {
    /// In the order the model made them.
    calls: Vec<Call>,
    /// Each task gives back the index of its call in `calls`.
    running: JoinSet<(usize, ToolResult)>,
    /// The batch that runs is one call that is not concurrency-safe.
    runs_alone: bool,
    /// The calls that did not start yet, with their indexes in `calls`, in order.
    waiting: VecDeque<(usize, Box<dyn ToolExecution>)>,
}

struct Call {
    id: String,
    /// `None` while the tool waits or runs.
    answer: Option<String>,
}

impl ToolsOrchestrator {
    pub(super) fn new() -> Self {
        Self {
            calls: Vec::new(),
            running: JoinSet::new(),
            runs_alone: false,
            waiting: VecDeque::new(),
        }
    }

    /// The tool starts in `next_event`. A call that can't run is queued too, and fails with its
    /// error when its turn comes.
    pub(super) fn enqueue(&mut self, call_id: String, name: &str, arguments: &Value) {
        let execution = tools_factory::create(name, arguments).unwrap_or_else(|error| {
            Box::new(Rejected {
                description: format!("{name} {arguments}"),
                error,
            })
        });
        self.add(call_id, execution);
    }

    /// Starts the next tool if its batch can run, otherwise waits until a tool finishes. `None` when
    /// no call is left. Dropping the future loses nothing. A panic in a tool is a bug in our code,
    /// so it goes on in the caller.
    pub(super) async fn next_event(&mut self) -> Option<AgentEvent> {
        if let Some((index, execution)) = self.pop_ready() {
            return self.start(index, execution);
        }

        match self.running.join_next().await? {
            Ok((index, result)) => self.finish(index, result),
            // Never a cancelled task: those are dropped together with the set.
            Err(error) => resume_unwind(error.into_panic()),
        }
    }

    /// One answer for each call, in the order of the calls. Tools that still run are aborted, and
    /// waiting calls never start.
    pub(super) fn take_answers(&mut self) -> Vec<Input> {
        self.running = JoinSet::new(); // dropping the old set aborts its tasks
        self.waiting.clear();

        take(&mut self.calls)
            .into_iter()
            .map(|call| Input::ToolAnswer {
                call_id: call.id,
                text: call.answer.unwrap_or_else(|| ABORTED.to_owned()),
            })
            .collect()
    }

    /// Apart from `enqueue`, so that tests can run their own tools.
    fn add(&mut self, call_id: String, execution: Box<dyn ToolExecution>) {
        self.waiting.push_back((self.calls.len(), execution));
        self.calls.push(Call {
            id: call_id,
            answer: None,
        });
    }

    /// The first waiting call, if it fits in the batch that runs or no batch runs.
    fn pop_ready(&mut self) -> Option<(usize, Box<dyn ToolExecution>)> {
        let (_, next) = self.waiting.front()?;
        let starts_new_batch = self.running.is_empty();
        let joins_batch = !self.runs_alone && next.is_concurrency_safe();

        if starts_new_batch || joins_batch {
            self.waiting.pop_front()
        } else {
            None
        }
    }

    fn start(&mut self, index: usize, execution: Box<dyn ToolExecution>) -> Option<AgentEvent> {
        let call_id = self.calls.get(index)?.id.clone(); // always there, see `finish`
        let description = execution.describe();

        self.runs_alone = !execution.is_concurrency_safe();
        self.running
            .spawn(async move { (index, execution.execute().await) });

        Some(AgentEvent::ToolCallStarted {
            call_id,
            description,
        })
    }

    fn finish(&mut self, index: usize, result: ToolResult) -> Option<AgentEvent> {
        // Always there: `take_answers` drops the waiting calls and the tasks together with `calls`.
        let call = self.calls.get_mut(index)?;
        call.answer = Some(match &result {
            Ok(output) => output.0.clone(),
            Err(error) => error.to_string(),
        });

        Some(AgentEvent::ToolCallFinished {
            call_id: call.id.clone(),
            result,
        })
    }
}

/// A call that can't run: its error is its result.
struct Rejected {
    description: String,
    error: ToolError,
}

#[async_trait]
impl ToolExecution for Rejected {
    fn describe(&self) -> String {
        self.description.clone()
    }

    fn is_concurrency_safe(&self) -> bool {
        true
    }

    async fn execute(self: Box<Self>) -> ToolResult {
        Err(self.error)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::json;
    use tokio::time::{Instant, sleep};

    use super::*;
    use crate::agent::tests::support::describe;
    use crate::tool::ToolOutput;

    #[tokio::test]
    async fn answers_keep_the_order_of_the_calls() {
        let mut tools = orchestrator();
        tools.add("slow".to_owned(), wait(50));
        tools.add("quick".to_owned(), wait(10));

        finish_all(&mut tools).await;

        assert_eq!(answers(&mut tools), ["slow: waited 50", "quick: waited 10"]);
    }

    #[tokio::test]
    async fn the_front_end_hears_of_every_start_and_of_each_end_as_it_comes() {
        let mut tools = orchestrator();
        tools.add("slow".to_owned(), wait(50));
        tools.add("quick".to_owned(), wait(10));

        assert_eq!(
            finish_all(&mut tools).await,
            [
                "slow started: wait 50",
                "quick started: wait 10",
                "quick finished: waited 10",
                "slow finished: waited 50",
            ]
        );
    }

    #[tokio::test]
    async fn concurrency_safe_calls_run_at_the_same_time() {
        let mut tools = orchestrator();
        let start = Instant::now();
        tools.add("a".to_owned(), wait(50));
        tools.add("b".to_owned(), wait(50));

        finish_all(&mut tools).await;

        assert!(start.elapsed() < Duration::from_millis(100));
    }

    #[tokio::test]
    async fn a_call_that_is_not_concurrency_safe_runs_alone() {
        let mut tools = orchestrator();
        tools.add("read 1".to_owned(), wait(50));
        tools.add("read 2".to_owned(), wait(10));
        tools.add("write 1".to_owned(), wait_alone(20));
        tools.add("write 2".to_owned(), wait_alone(10));
        tools.add("read 3".to_owned(), wait(20));
        tools.add("read 4".to_owned(), wait(10));

        assert_eq!(
            finish_all(&mut tools).await,
            [
                "read 1 started: wait 50",
                "read 2 started: wait 10",
                "read 2 finished: waited 10",
                "read 1 finished: waited 50",
                "write 1 started: wait 20",
                "write 1 finished: waited 20",
                "write 2 started: wait 10",
                "write 2 finished: waited 10",
                "read 3 started: wait 20",
                "read 4 started: wait 10",
                "read 4 finished: waited 10",
                "read 3 finished: waited 20",
            ]
        );
    }

    #[tokio::test]
    async fn a_safe_call_does_not_overtake_a_waiting_one() {
        let mut tools = orchestrator();
        tools.add("read 1".to_owned(), wait(10));
        tools.add("write".to_owned(), wait_alone(10));
        tools.add("read 2".to_owned(), wait(10));

        assert_eq!(
            finish_all(&mut tools).await,
            [
                "read 1 started: wait 10",
                "read 1 finished: waited 10",
                "write started: wait 10",
                "write finished: waited 10",
                "read 2 started: wait 10",
                "read 2 finished: waited 10",
            ]
        );
    }

    #[tokio::test]
    async fn a_call_that_still_waits_never_starts_after_the_answers_are_taken() {
        let mut tools = orchestrator();
        tools.add("read".to_owned(), wait(50));
        tools.add("write".to_owned(), wait_alone(10));

        assert_eq!(
            answers(&mut tools),
            [format!("read: {ABORTED}"), format!("write: {ABORTED}")]
        );

        assert!(tools.next_event().await.is_none());
    }

    #[tokio::test]
    async fn a_call_that_cannot_run_is_reported_and_answered_with_the_error() {
        let mut tools = orchestrator();

        tools.enqueue("a".to_owned(), "fly", &json!({"to": "moon"}));

        assert_eq!(
            finish_all(&mut tools).await,
            [
                r#"a started: fly {"to":"moon"}"#,
                "a failed: unknown tool: fly",
            ]
        );
        assert_eq!(answers(&mut tools), ["a: unknown tool: fly"]);
    }

    #[tokio::test]
    async fn a_call_that_cannot_run_shares_a_batch_with_concurrency_safe_calls() {
        let mut tools = orchestrator();
        tools.add("read".to_owned(), wait(50));
        tools.enqueue("a".to_owned(), "fly", &json!({}));

        assert_eq!(
            finish_all(&mut tools).await,
            [
                "read started: wait 50",
                "a started: fly {}",
                "a failed: unknown tool: fly",
                "read finished: waited 50",
            ]
        );
    }

    #[tokio::test]
    async fn taking_the_answers_aborts_the_calls_that_still_run() {
        let mut tools = orchestrator();
        tools.add("quick".to_owned(), wait(10));
        tools.add("slow".to_owned(), wait(50));
        for _ in 0..3 {
            tools.next_event().await; // both start, `quick` finishes
        }

        assert_eq!(
            answers(&mut tools),
            ["quick: waited 10", &format!("slow: {ABORTED}")]
        );

        assert!(tools.next_event().await.is_none());
    }

    #[tokio::test]
    async fn the_next_response_starts_without_the_old_calls() {
        let mut tools = orchestrator();
        tools.add("old".to_owned(), wait(10));
        tools.take_answers();

        tools.add("new".to_owned(), wait(10));
        finish_all(&mut tools).await;

        assert_eq!(answers(&mut tools), ["new: waited 10"]);
    }

    #[tokio::test]
    async fn a_panic_in_a_tool_goes_on_in_the_task_that_waits_for_it() {
        let mut tools = orchestrator();
        tools.add("a".to_owned(), Box::new(Broken));

        let waiting = tokio::spawn(async move { finish_all(&mut tools).await });

        assert!(waiting.await.is_err_and(|error| error.is_panic()));
    }

    struct Wait {
        milliseconds: u64,
        is_concurrency_safe: bool,
    }

    #[async_trait]
    impl ToolExecution for Wait {
        fn describe(&self) -> String {
            format!("wait {}", self.milliseconds)
        }

        fn is_concurrency_safe(&self) -> bool {
            self.is_concurrency_safe
        }

        async fn execute(self: Box<Self>) -> ToolResult {
            sleep(Duration::from_millis(self.milliseconds)).await;
            Ok(ToolOutput(format!("waited {}", self.milliseconds)))
        }
    }

    struct Broken;

    #[async_trait]
    impl ToolExecution for Broken {
        fn describe(&self) -> String {
            "broken".to_owned()
        }

        fn is_concurrency_safe(&self) -> bool {
            true
        }

        async fn execute(self: Box<Self>) -> ToolResult {
            panic!("a bug in the tool")
        }
    }

    fn wait(milliseconds: u64) -> Box<dyn ToolExecution> {
        Box::new(Wait {
            milliseconds,
            is_concurrency_safe: true,
        })
    }

    fn wait_alone(milliseconds: u64) -> Box<dyn ToolExecution> {
        Box::new(Wait {
            milliseconds,
            is_concurrency_safe: false,
        })
    }

    /// Pauses the clock, so the waits take no real time.
    fn orchestrator() -> ToolsOrchestrator {
        tokio::time::pause();
        ToolsOrchestrator::new()
    }

    /// The events until no call is left, as short lines.
    async fn finish_all(tools: &mut ToolsOrchestrator) -> Vec<String> {
        let mut lines = Vec::new();
        while let Some(event) = tools.next_event().await {
            lines.push(describe(&event));
        }
        lines
    }

    fn answers(tools: &mut ToolsOrchestrator) -> Vec<String> {
        tools
            .take_answers()
            .into_iter()
            .map(|input| match input {
                Input::ToolAnswer { call_id, text } => format!("{call_id}: {text}"),
                Input::UserMessage(text) => panic!("not an answer: {text}"),
            })
            .collect()
    }
}
