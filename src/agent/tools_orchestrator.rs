use std::collections::VecDeque;
use std::mem::take;
use std::panic::resume_unwind;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::JoinSet;
use tokio::time::timeout;

use crate::agent::{AgentEvent, Permissions};
use crate::permission::Decision;
use crate::provider::Input;
use crate::tool::{Output, PreparedExecution, ToolError, ToolExecution, ToolResult};

const ABORTED: &str = "aborted before the tool finished";

/// Makes a tool call ready to run from the name of the tool and the arguments.
pub type CreateTool = fn(&str, &Value) -> Result<Box<dyn ToolExecution>, ToolError>;

/// Runs the tools the model calls, batch after batch, and reports them to the front end. It holds
/// the calls of one response: `take_answers` ends them and makes room for the next response.
pub(super) struct ToolsOrchestrator {
    create_tool: CreateTool,
    /// Shared with the tasks of the tools.
    permissions: Arc<Permissions>,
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

/// What a finished call means for its response.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Finished {
    Answered,
    /// The user refused it. The caller ends the response, so no waiting call should start.
    Refused,
}

struct Call {
    id: String,
    /// `None` while the tool waits or runs.
    answer: Option<String>,
}

impl ToolsOrchestrator {
    pub(super) fn new(
        create_tool: CreateTool,
        permissions: Permissions,
        events: UnboundedSender<AgentEvent>,
    ) -> Self {
        Self {
            create_tool,
            permissions: Arc::new(permissions),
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
        let index = self.add(call_id);
        match (self.create_tool)(name, arguments) {
            Ok(execution) => {
                self.waiting.push_back((index, execution));
                self.start_ready();
            }
            Err(error) => {
                self.report_start(index, format!("{name} {arguments}"));
                self.finish(index, Err(error));
            }
        }
    }

    /// Waits until a tool finishes and starts the next batch if it was the last of its own. `None`
    /// when no call is left. Dropping the future loses nothing. A panic in a tool is a bug in our
    /// code, so it goes on in the caller.
    pub(super) async fn next_finished(&mut self) -> Option<Finished> {
        let (index, result) = match self.running.join_next().await? {
            Ok(finished) => finished,
            // Never a cancelled task: those are dropped together with the set.
            Err(error) => resume_unwind(error.into_panic()),
        };
        let is_refused = result == Err(ToolError::Refused);
        self.finish(index, result);

        if is_refused {
            return Some(Finished::Refused);
        }
        self.start_ready();
        Some(Finished::Answered)
    }

    /// Whether a call is left, so `next_finished` has something to wait for.
    pub(super) fn is_running(&self) -> bool {
        !self.running.is_empty() // calls wait only while others run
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
            let permissions = Arc::clone(&self.permissions);
            self.running
                .spawn(async move { (index, run_tool(execution, &permissions).await) });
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

async fn run_tool(execution: Box<dyn ToolExecution>, permissions: &Permissions) -> ToolResult {
    let limit = execution.timeout();
    let description = execution.describe();
    let Ok(prepared) = timeout(limit, execution.prepare()).await else {
        return Err(ToolError::timed_out(limit, Output::default()).await);
    };
    let prepared = prepared?;

    // The user may take as long as they need, so the question is outside the time limit.
    match permissions.policy.evaluate(&*prepared) {
        Decision::Allow => {}
        Decision::Ask => permissions.ask(description, prepared.preview()).await?,
        Decision::Deny => return Err(ToolError::Denied),
    }

    execute(prepared, limit).await
}

async fn execute(prepared: Box<dyn PreparedExecution>, limit: Duration) -> ToolResult {
    let mut output = Output::default();

    match timeout(limit, prepared.execute(&mut output)).await {
        Ok(Ok(())) => Ok(output.finish().await),
        Ok(Err(error)) => Err(error),
        Err(_elapsed) => Err(ToolError::timed_out(limit, output).await),
    }
}

#[cfg(test)]
mod tests {
    use std::iter::from_fn;
    use std::time::Duration;

    use serde_json::json;
    use tokio::sync::mpsc::{self, Receiver, UnboundedReceiver};
    use tokio::time::{Instant, sleep, timeout};

    use super::*;
    use crate::agent::mock_tools::{self, MockPolicy};
    use crate::agent::tests::support::describe;
    use crate::agent::{Answer, PermissionRequest};

    #[tokio::test]
    async fn answers_keep_the_order_of_the_calls() {
        let (mut tools, _events) = orchestrator();
        tools.enqueue("slow".to_owned(), "wait", &json!(50));
        tools.enqueue("quick".to_owned(), "wait", &json!(10));

        finish_all(&mut tools).await;

        assert_eq!(answers(&mut tools), ["slow: waited 50", "quick: waited 10"]);
    }

    #[tokio::test]
    async fn the_front_end_hears_of_every_start_and_of_each_end_as_it_comes() {
        let (mut tools, mut events) = orchestrator();
        tools.enqueue("slow".to_owned(), "wait", &json!(50));
        tools.enqueue("quick".to_owned(), "wait", &json!(10));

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
        tools.enqueue("a".to_owned(), "wait", &json!(50));
        tools.enqueue("b".to_owned(), "wait", &json!(50));

        finish_all(&mut tools).await;

        assert!(start.elapsed() < Duration::from_millis(100));
    }

    #[tokio::test]
    async fn a_call_that_is_not_concurrency_safe_runs_alone() {
        let (mut tools, mut events) = orchestrator();
        tools.enqueue("read 1".to_owned(), "wait", &json!(50));
        tools.enqueue("read 2".to_owned(), "wait", &json!(10));
        tools.enqueue("write 1".to_owned(), "wait_alone", &json!(20));
        tools.enqueue("write 2".to_owned(), "wait_alone", &json!(10));
        tools.enqueue("read 3".to_owned(), "wait", &json!(20));
        tools.enqueue("read 4".to_owned(), "wait", &json!(10));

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
        tools.enqueue("read 1".to_owned(), "wait", &json!(10));
        tools.enqueue("write".to_owned(), "wait_alone", &json!(10));
        tools.enqueue("read 2".to_owned(), "wait", &json!(10));

        assert_eq!(lines(&mut events), ["read 1 started: wait 10"]);
    }

    #[tokio::test]
    async fn a_call_that_still_waits_never_starts_after_the_answers_are_taken() {
        let (mut tools, mut events) = orchestrator();
        tools.enqueue("read".to_owned(), "wait", &json!(50));
        tools.enqueue("write".to_owned(), "wait_alone", &json!(10));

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
        tools.enqueue("quick".to_owned(), "wait", &json!(10));
        tools.enqueue("slow".to_owned(), "wait", &json!(50));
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
        tools.enqueue("old".to_owned(), "wait", &json!(10));
        tools.take_answers();

        tools.enqueue("new".to_owned(), "wait", &json!(10));
        finish_all(&mut tools).await;

        assert_eq!(answers(&mut tools), ["new: waited 10"]);
    }

    #[tokio::test]
    async fn a_panic_in_a_tool_goes_on_in_the_task_that_waits_for_it() {
        let (mut tools, _events) = orchestrator();
        tools.enqueue("a".to_owned(), "broken", &json!({}));

        let waiting = tokio::spawn(async move { tools.next_finished().await });

        assert!(waiting.await.is_err_and(|error| error.is_panic()));
    }

    #[tokio::test]
    async fn an_approved_call_runs() {
        let (mut tools, _events, mut requests) = asking_orchestrator();
        tools.enqueue("a".to_owned(), "ask", &json!(10));

        answer_next(&mut requests, Answer::Approved).await;
        finish_all(&mut tools).await;

        assert_eq!(answers(&mut tools), ["a: waited 10"]);
    }

    #[tokio::test]
    async fn a_refused_call_does_not_run() {
        let (mut tools, _events, mut requests) = asking_orchestrator();
        tools.enqueue("a".to_owned(), "ask", &json!(10));

        answer_next(&mut requests, Answer::Refused).await;

        assert_eq!(tools.next_finished().await, Some(Finished::Refused));
        assert_eq!(answers(&mut tools), [format!("a: {}", ToolError::Refused)]);
    }

    #[tokio::test]
    async fn a_question_without_an_answer_is_a_refusal() {
        let (mut tools, _events, mut requests) = asking_orchestrator();
        tools.enqueue("a".to_owned(), "ask", &json!(10));

        drop(next_request(&mut requests).await);

        assert_eq!(tools.next_finished().await, Some(Finished::Refused));
    }

    #[tokio::test]
    async fn a_request_nobody_can_receive_is_a_refusal() {
        let (mut tools, _events, requests) = asking_orchestrator();
        drop(requests);
        tools.enqueue("a".to_owned(), "ask", &json!(10));

        assert_eq!(tools.next_finished().await, Some(Finished::Refused));
    }

    #[tokio::test]
    async fn no_call_starts_after_a_refusal() {
        let (mut tools, mut events, mut requests) = asking_orchestrator();
        tools.enqueue("a".to_owned(), "ask_alone", &json!(10));
        tools.enqueue("b".to_owned(), "wait", &json!(10));

        answer_next(&mut requests, Answer::Refused).await;
        finish_all(&mut tools).await;

        assert_eq!(
            lines(&mut events),
            [
                "a started: wait 10".to_owned(),
                format!("a failed: {}", ToolError::Refused),
            ]
        );
    }

    #[tokio::test]
    async fn a_denied_call_is_answered_without_a_question() {
        let (mut tools, _events, mut requests) = asking_orchestrator();
        tools.enqueue("a".to_owned(), "denied", &json!(10));

        finish_all(&mut tools).await;

        assert_eq!(answers(&mut tools), [format!("a: {}", ToolError::Denied)]);
        assert!(requests.try_recv().is_err());
    }

    #[tokio::test]
    async fn a_call_that_cannot_be_prepared_is_answered_without_a_question() {
        let (mut tools, _events, mut requests) = asking_orchestrator();
        tools.enqueue("a".to_owned(), "failing_prepare", &json!({}));

        finish_all(&mut tools).await;

        assert_eq!(answers(&mut tools), ["a: nothing to prepare"]);
        assert!(requests.try_recv().is_err());
    }

    #[tokio::test]
    async fn a_question_waits_for_the_calls_before_it() {
        let (mut tools, _events, mut requests) = asking_orchestrator();
        tools.enqueue("a".to_owned(), "wait", &json!(50));
        tools.enqueue("b".to_owned(), "ask_alone", &json!(10));

        sleep(Duration::from_millis(40)).await;
        assert!(requests.try_recv().is_err());

        tools.next_finished().await;
        assert_eq!(next_request(&mut requests).await.description, "wait 10");
    }

    #[tokio::test]
    async fn an_approved_call_runs_while_the_next_one_still_asks() {
        let (mut tools, mut events, mut requests) = asking_orchestrator();
        tools.enqueue("a".to_owned(), "ask", &json!(10));
        tools.enqueue("b".to_owned(), "ask", &json!(10));

        answer_next(&mut requests, Answer::Approved).await;
        let _unanswered = next_request(&mut requests).await;
        tools.next_finished().await;

        assert_eq!(
            lines(&mut events),
            [
                "a started: wait 10",
                "b started: wait 10",
                "a finished: waited 10",
            ]
        );
    }

    #[tokio::test]
    async fn taking_the_answers_withdraws_the_question() {
        let (mut tools, _events, mut requests) = asking_orchestrator();
        tools.enqueue("a".to_owned(), "ask", &json!(10));
        let mut request = next_request(&mut requests).await;

        tools.take_answers();

        let closed = timeout(Duration::from_secs(5), request.reply.closed()).await;
        assert!(closed.is_ok());
    }

    #[tokio::test]
    async fn a_call_that_runs_out_of_time_gives_what_the_tool_wrote_with_a_note() {
        let (mut tools, mut events) = orchestrator();
        tools.enqueue("a".to_owned(), "stall", &json!({}));

        finish_all(&mut tools).await;

        assert_eq!(
            answers(&mut tools),
            ["a: written before the stop\n[timed out after 60 s]"]
        );
        assert_eq!(
            lines(&mut events).last().map(String::as_str),
            Some("a failed: written before the stop\n[timed out after 60 s]")
        );
    }

    #[tokio::test]
    async fn a_call_that_runs_out_of_time_in_prepare_gives_only_the_note() {
        let (mut tools, _events) = orchestrator();
        tools.enqueue("a".to_owned(), "stall_prepare", &json!({}));

        finish_all(&mut tools).await;

        assert_eq!(answers(&mut tools), ["a: [timed out after 60 s]"]);
    }

    #[tokio::test]
    async fn the_limit_is_for_prepare_and_for_execute_separately() {
        let (mut tools, _events) = orchestrator();
        tools.enqueue("a".to_owned(), "slow_steps", &json!(40_000));

        finish_all(&mut tools).await;

        assert_eq!(answers(&mut tools), ["a: both steps done"]);
    }

    #[tokio::test]
    async fn the_time_the_user_takes_to_answer_is_not_counted() {
        let (mut tools, _events, mut requests) = asking_orchestrator();
        tools.enqueue("a".to_owned(), "ask", &json!(10));

        let request = next_request(&mut requests).await;
        sleep(Duration::from_secs(600)).await;
        request.reply.send(Answer::Approved).expect("nobody waits");
        finish_all(&mut tools).await;

        assert_eq!(answers(&mut tools), ["a: waited 10"]);
    }

    #[tokio::test]
    async fn a_call_that_fails_gives_only_the_error() {
        let (mut tools, _events) = orchestrator();
        tools.enqueue("a".to_owned(), "fail_after_writing", &json!({}));

        finish_all(&mut tools).await;

        assert_eq!(answers(&mut tools), ["a: the tool failed"]);
    }

    /// For tools that don't ask.
    fn orchestrator() -> (ToolsOrchestrator, UnboundedReceiver<AgentEvent>) {
        let (tools, events, _requests) = asking_orchestrator();
        (tools, events)
    }

    /// Pauses the clock, so the waits take no real time.
    fn asking_orchestrator() -> (
        ToolsOrchestrator,
        UnboundedReceiver<AgentEvent>,
        Receiver<PermissionRequest>,
    ) {
        tokio::time::pause();
        #[expect(
            clippy::disallowed_methods,
            reason = "the agent loop has an unbounded events channel too"
        )]
        let (sender, events) = mpsc::unbounded_channel();
        let (request_sender, requests) = mpsc::channel(1);
        let permissions = Permissions {
            policy: Box::new(MockPolicy),
            requests: request_sender,
        };
        let tools = ToolsOrchestrator::new(mock_tools::create, permissions, sender);
        (tools, events, requests)
    }

    async fn next_request(requests: &mut Receiver<PermissionRequest>) -> PermissionRequest {
        timeout(Duration::from_secs(5), requests.recv())
            .await
            .expect("no tool asked")
            .expect("the orchestrator is gone")
    }

    async fn answer_next(requests: &mut Receiver<PermissionRequest>, answer: Answer) {
        let request = next_request(requests).await;
        request.reply.send(answer).expect("nobody waits");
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
