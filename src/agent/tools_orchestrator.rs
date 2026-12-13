use std::mem::take;
use std::panic::resume_unwind;

use serde_json::Value;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::JoinSet;

use crate::agent::AgentEvent;
use crate::provider::Input;
use crate::tool::{ToolExecution, ToolResult, tools_factory};

const ABORTED: &str = "aborted before the tool finished";

/// Runs the tools the model calls, all at once, and reports them to the front end. It holds the
/// calls of one response: `take_answers` ends them and makes room for the next response.
pub(super) struct ToolsOrchestrator {
    events: UnboundedSender<AgentEvent>,
    /// In the order the model made them.
    calls: Vec<Call>,
    /// Each task gives back the index of its call in `calls`.
    running: JoinSet<(usize, ToolResult)>,
}

struct Call {
    id: String,
    /// `None` while the tool runs.
    answer: Option<String>,
}

impl ToolsOrchestrator {
    pub(super) fn new(events: UnboundedSender<AgentEvent>) -> Self {
        Self {
            events,
            calls: Vec::new(),
            running: JoinSet::new(),
        }
    }

    /// Doesn't wait for the tool. A call that can't run gets its error as the answer at once.
    pub(super) fn start(&mut self, call_id: String, name: &str, arguments: &Value) {
        match tools_factory::create(name, arguments) {
            Ok(execution) => self.run(call_id, execution),
            Err(error) => {
                let index = self.add(call_id, format!("{name} {arguments}"));
                self.finish(index, Err(error));
            }
        }
    }

    /// Waits until a tool finishes. `None` when none is running. Dropping the future loses
    /// nothing. A panic in a tool is a bug in our code, so it goes on in the caller.
    pub(super) async fn next_finished(&mut self) -> Option<()> {
        match self.running.join_next().await? {
            Ok((index, result)) => self.finish(index, result),
            // Never a cancelled task: those are dropped together with the set.
            Err(error) => resume_unwind(error.into_panic()),
        }
        Some(())
    }

    /// One answer for each call, in the order of the calls. Tools that still run are aborted.
    pub(super) fn take_answers(&mut self) -> Vec<Input> {
        self.running = JoinSet::new(); // dropping the old set aborts its tasks

        take(&mut self.calls)
            .into_iter()
            .map(|call| Input::ToolAnswer {
                call_id: call.id,
                text: call.answer.unwrap_or_else(|| ABORTED.to_owned()),
            })
            .collect()
    }

    /// Apart from `start`, so that tests can run their own tools.
    fn run(&mut self, call_id: String, execution: Box<dyn ToolExecution>) {
        let index = self.add(call_id, execution.describe());
        self.running
            .spawn(async move { (index, execution.execute().await) });
    }

    /// Returns the index of the call in `calls`.
    fn add(&mut self, call_id: String, description: String) -> usize {
        self.calls.push(Call {
            id: call_id.clone(),
            answer: None,
        });
        self.send(AgentEvent::ToolCallStarted {
            call_id,
            description,
        });
        self.calls.len() - 1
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
        tools.run("slow".to_owned(), wait(50));
        tools.run("quick".to_owned(), wait(10));

        finish_all(&mut tools).await;

        assert_eq!(answers(&mut tools), ["slow: waited 50", "quick: waited 10"]);
    }

    #[tokio::test]
    async fn the_front_end_hears_of_every_start_and_of_each_end_as_it_comes() {
        let (mut tools, mut events) = orchestrator();
        tools.run("slow".to_owned(), wait(50));
        tools.run("quick".to_owned(), wait(10));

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
    async fn calls_run_at_the_same_time() {
        let (mut tools, _events) = orchestrator();
        let start = Instant::now();
        tools.run("a".to_owned(), wait(50));
        tools.run("b".to_owned(), wait(50));

        finish_all(&mut tools).await;

        assert!(start.elapsed() < Duration::from_millis(100));
    }

    #[tokio::test]
    async fn a_call_that_cannot_run_is_reported_and_answered_with_the_error() {
        let (mut tools, mut events) = orchestrator();

        tools.start("a".to_owned(), "fly", &json!({"to": "moon"}));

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
        tools.run("quick".to_owned(), wait(10));
        tools.run("slow".to_owned(), wait(50));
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
        tools.run("old".to_owned(), wait(10));
        tools.take_answers();

        tools.run("new".to_owned(), wait(10));
        finish_all(&mut tools).await;

        assert_eq!(answers(&mut tools), ["new: waited 10"]);
    }

    #[tokio::test]
    async fn a_panic_in_a_tool_goes_on_in_the_task_that_waits_for_it() {
        let (mut tools, _events) = orchestrator();
        tools.run("a".to_owned(), Box::new(Broken));

        let waiting = tokio::spawn(async move { tools.next_finished().await });

        assert!(waiting.await.is_err_and(|error| error.is_panic()));
    }

    /// Finishes after the given number of milliseconds.
    struct Wait(u64);

    #[async_trait]
    impl ToolExecution for Wait {
        fn describe(&self) -> String {
            format!("wait {}", self.0)
        }

        async fn execute(self: Box<Self>) -> ToolResult {
            sleep(Duration::from_millis(self.0)).await;
            Ok(ToolOutput(format!("waited {}", self.0)))
        }
    }

    struct Broken;

    #[async_trait]
    impl ToolExecution for Broken {
        fn describe(&self) -> String {
            "broken".to_owned()
        }

        async fn execute(self: Box<Self>) -> ToolResult {
            panic!("a bug in the tool")
        }
    }

    fn wait(milliseconds: u64) -> Box<dyn ToolExecution> {
        Box::new(Wait(milliseconds))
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
