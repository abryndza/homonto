use std::collections::VecDeque;
use std::mem::take;
use std::panic::resume_unwind;

use serde_json::Value;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::JoinSet;

use crate::agent::AgentEvent;
use crate::provider::Input;
use crate::tool::{ToolExecution, ToolResult, tools_factory};

const ABORTED: &str = "aborted before the tool finished";

/// Runs the tools the model calls, batch after batch, and reports them to the front end. It holds
/// the calls of one response: `take_answers` ends them and makes room for the next response.
pub(super) struct ToolsOrchestrator {
    events: UnboundedSender<AgentEvent>,
    /// In the order the model made them.
    calls: Vec<Call>,
    /// Each task gives back the index of its call in `calls`.
    running: JoinSet<(usize, ToolResult)>,
    /// The batch that runs is one call that is not concurrency-safe.
    runs_alone: bool,
    /// The calls of the next batches with their indexes in `calls`, in order.
    waiting: VecDeque<(usize, Box<dyn ToolExecution>)>,
}

struct Call {
    id: String,
    /// `None` while the tool waits or runs.
    answer: Option<String>,
}

impl ToolsOrchestrator {
    pub(super) fn new(events: UnboundedSender<AgentEvent>) -> Self {
        Self {
            events,
            calls: Vec::new(),
            running: JoinSet::new(),
            runs_alone: false,
            waiting: VecDeque::new(),
        }
    }

    /// Starts the tool, or queues it until the batches before it finish. Never waits. A call that
    /// can't run gets its error as the answer at once.
    pub(super) fn enqueue(&mut self, call_id: String, name: &str, arguments: &Value) {
        match tools_factory::create(name, arguments) {
            Ok(execution) => self.enqueue_execution(call_id, execution),
            Err(error) => {
                let index = self.add(call_id);
                self.report_start(index, format!("{name} {arguments}"));
                self.finish(index, Err(error));
            }
        }
    }

    /// Waits until a tool finishes and starts the next batch if it was the last of its own. `None`
    /// when no call is left. Dropping the future loses nothing. A panic in a tool is a bug in our
    /// code, so it goes on in the caller.
    pub(super) async fn next_finished(&mut self) -> Option<()> {
        match self.running.join_next().await? {
            Ok((index, result)) => self.finish(index, result),
            // Never a cancelled task: those are dropped together with the set.
            Err(error) => resume_unwind(error.into_panic()),
        }
        self.start_ready();
        Some(())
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
    fn enqueue_execution(&mut self, call_id: String, execution: Box<dyn ToolExecution>) {
        let index = self.add(call_id);
        self.waiting.push_back((index, execution));
        self.start_ready();
    }

    /// Returns the index of the call in `calls`.
    fn add(&mut self, call_id: String) -> usize {
        self.calls.push(Call {
            id: call_id,
            answer: None,
        });
        self.calls.len() - 1
    }

    /// Starts the first waiting calls that fit in the batch that runs. When none runs, they make a
    /// new batch.
    fn start_ready(&mut self) {
        while let Some((index, execution)) = self.pop_ready() {
            self.runs_alone = !execution.is_concurrency_safe();
            self.report_start(index, execution.describe());
            self.running
                .spawn(async move { (index, execution.execute().await) });
        }
    }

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

    fn report_start(&self, index: usize, description: String) {
        if let Some(call) = self.calls.get(index) {
            self.send(AgentEvent::ToolCallStarted {
                call_id: call.id.clone(),
                description,
            });
        }
    }

    fn finish(&mut self, index: usize, result: ToolResult) {
        // Always there: `take_answers` drops the tasks together with their calls.
        let Some(call) = self.calls.get_mut(index) else {
            return;
        };
        call.answer = Some(match &result {
            Ok(output) => output.0.clone(),
            Err(error) => error.to_string(),
        });

        let call_id = call.id.clone();
        self.send(AgentEvent::ToolCallFinished { call_id, result });
    }

    fn send(&self, event: AgentEvent) {
        // The front end may have gone away; the agent loop then ends on its next command.
        drop(self.events.send(event));
    }
}

#[cfg(test)]
mod tests {
    use std::iter::from_fn;
    use std::time::Duration;

    use async_trait::async_trait;
    use serde_json::json;
    use tokio::sync::mpsc::{self, UnboundedReceiver};
    use tokio::time::{Instant, sleep};

    use super::*;
    use crate::agent::tests::support::describe;
    use crate::tool::ToolOutput;

    #[tokio::test]
    async fn answers_keep_the_order_of_the_calls() {
        let (mut tools, _events) = orchestrator();
        tools.enqueue_execution("slow".to_owned(), wait(50));
        tools.enqueue_execution("quick".to_owned(), wait(10));

        finish_all(&mut tools).await;

        assert_eq!(answers(&mut tools), ["slow: waited 50", "quick: waited 10"]);
    }

    #[tokio::test]
    async fn the_front_end_hears_of_every_start_and_of_each_end_as_it_comes() {
        let (mut tools, mut events) = orchestrator();
        tools.enqueue_execution("slow".to_owned(), wait(50));
        tools.enqueue_execution("quick".to_owned(), wait(10));

        finish_all(&mut tools).await;

        assert_eq!(
            lines(&mut events),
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
        let (mut tools, _events) = orchestrator();
        let start = Instant::now();
        tools.enqueue_execution("a".to_owned(), wait(50));
        tools.enqueue_execution("b".to_owned(), wait(50));

        finish_all(&mut tools).await;

        assert!(start.elapsed() < Duration::from_millis(100));
    }

    #[tokio::test]
    async fn a_call_that_is_not_concurrency_safe_runs_alone() {
        let (mut tools, mut events) = orchestrator();
        tools.enqueue_execution("read 1".to_owned(), wait(50));
        tools.enqueue_execution("read 2".to_owned(), wait(10));
        tools.enqueue_execution("write 1".to_owned(), wait_alone(20));
        tools.enqueue_execution("write 2".to_owned(), wait_alone(10));
        tools.enqueue_execution("read 3".to_owned(), wait(20));
        tools.enqueue_execution("read 4".to_owned(), wait(10));

        finish_all(&mut tools).await;

        assert_eq!(
            lines(&mut events),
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
        let (mut tools, mut events) = orchestrator();
        tools.enqueue_execution("read 1".to_owned(), wait(10));
        tools.enqueue_execution("write".to_owned(), wait_alone(10));
        tools.enqueue_execution("read 2".to_owned(), wait(10));

        assert_eq!(lines(&mut events), ["read 1 started: wait 10"]);
    }

    #[tokio::test]
    async fn a_call_that_still_waits_never_starts_after_the_answers_are_taken() {
        let (mut tools, mut events) = orchestrator();
        tools.enqueue_execution("read".to_owned(), wait(50));
        tools.enqueue_execution("write".to_owned(), wait_alone(10));

        assert_eq!(
            answers(&mut tools),
            [format!("read: {ABORTED}"), format!("write: {ABORTED}")]
        );

        finish_all(&mut tools).await;
        assert_eq!(lines(&mut events), ["read started: wait 50"]);
    }

    #[tokio::test]
    async fn a_call_that_cannot_run_is_reported_and_answered_with_the_error() {
        let (mut tools, mut events) = orchestrator();

        tools.enqueue("a".to_owned(), "fly", &json!({"to": "moon"}));

        assert_eq!(
            lines(&mut events),
            [
                r#"a started: fly {"to":"moon"}"#,
                "a failed: unknown tool: fly",
            ]
        );
        assert_eq!(answers(&mut tools), ["a: unknown tool: fly"]);
    }

    #[tokio::test]
    async fn taking_the_answers_aborts_the_calls_that_still_run() {
        let (mut tools, mut events) = orchestrator();
        tools.enqueue_execution("quick".to_owned(), wait(10));
        tools.enqueue_execution("slow".to_owned(), wait(50));
        tools.next_finished().await;

        assert_eq!(
            answers(&mut tools),
            ["quick: waited 10", &format!("slow: {ABORTED}")]
        );

        assert_eq!(tools.next_finished().await, None);
        assert!(!lines(&mut events).contains(&"slow finished: waited 50".to_owned()));
    }

    #[tokio::test]
    async fn the_next_response_starts_without_the_old_calls() {
        let (mut tools, _events) = orchestrator();
        tools.enqueue_execution("old".to_owned(), wait(10));
        tools.take_answers();

        tools.enqueue_execution("new".to_owned(), wait(10));
        finish_all(&mut tools).await;

        assert_eq!(answers(&mut tools), ["new: waited 10"]);
    }

    #[tokio::test]
    async fn a_panic_in_a_tool_goes_on_in_the_task_that_waits_for_it() {
        let (mut tools, _events) = orchestrator();
        tools.enqueue_execution("a".to_owned(), Box::new(Broken));

        let waiting = tokio::spawn(async move { tools.next_finished().await });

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
    fn orchestrator() -> (ToolsOrchestrator, UnboundedReceiver<AgentEvent>) {
        tokio::time::pause();
        #[expect(
            clippy::disallowed_methods,
            reason = "the agent loop has an unbounded events channel too"
        )]
        let (sender, events) = mpsc::unbounded_channel();
        (ToolsOrchestrator::new(sender), events)
    }

    async fn finish_all(tools: &mut ToolsOrchestrator) {
        while tools.next_finished().await.is_some() {}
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

    /// The events sent so far, as short lines.
    fn lines(events: &mut UnboundedReceiver<AgentEvent>) -> Vec<String> {
        from_fn(|| events.try_recv().ok())
            .map(|event| describe(&event))
            .collect()
    }
}
