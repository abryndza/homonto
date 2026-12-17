use serde_json::Value;
use tokio::sync::mpsc::{self, Receiver, Sender, UnboundedReceiver};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tokio::time::{Duration, timeout};

use crate::agent::mock_provider::{MockProvider, Request, Requests, Response, Step};
use crate::agent::mock_tools::{self, MockPolicy};
use crate::agent::{AgentEvent, AgentLoop, Answer, Command, PermissionRequest, Permissions};
use crate::provider::{ConversationItem, ModelEvent, Usage};

/// An agent loop running in a task, with the mock provider behind it.
pub(super) struct Agent {
    commands: Sender<Command>,
    events: UnboundedReceiver<AgentEvent>,
    permission_requests: Receiver<PermissionRequest>,
    requests: Requests,
    task: JoinHandle<()>,
}

/// Pauses the clock: it moves on only when the agent loop and the mock provider have nothing
/// left to do. So the timeouts below fire only when the loop is really stuck.
pub(super) fn start(responses: Vec<Response>) -> Agent {
    tokio::time::pause();
    let (provider, requests) = MockProvider::new(responses);
    let (commands, command_rx) = mpsc::channel(32);
    #[expect(
        clippy::disallowed_methods,
        reason = "the events channel is unbounded so the network never waits for the front end"
    )]
    let (event_tx, events) = mpsc::unbounded_channel();
    let (request_tx, permission_requests) = mpsc::channel(1);
    let permissions = Permissions {
        policy: Box::new(MockPolicy),
        requests: request_tx,
    };
    let agent_loop = AgentLoop::new(
        Box::new(provider),
        mock_tools::create,
        permissions,
        command_rx,
        event_tx,
    );
    let task = tokio::spawn(agent_loop.run());
    Agent {
        commands,
        events,
        permission_requests,
        requests,
        task,
    }
}

impl Agent {
    pub(super) async fn send(&self, command: Command) {
        self.commands.send(command).await.expect("run has ended");
    }

    /// Drops the command sender, waits for `run` to end and returns what is left of the events.
    pub(super) async fn stop(self) -> UnboundedReceiver<AgentEvent> {
        drop(self.commands);
        timeout(Duration::from_secs(5), self.task)
            .await
            .expect("run did not end")
            .expect("run panicked");
        self.events
    }

    async fn next_event(&mut self) -> AgentEvent {
        timeout(Duration::from_secs(5), self.events.recv())
            .await
            .expect("no event arrived")
            .expect("run has ended")
    }

    /// Waits until a tool asks for permission. Dropping the sender without an answer refuses it.
    pub(super) async fn next_question(&mut self) -> oneshot::Sender<Answer> {
        timeout(Duration::from_secs(5), self.permission_requests.recv())
            .await
            .expect("no tool asked")
            .expect("run has ended")
            .reply
    }

    /// The next event as a short line.
    pub(super) async fn next_line(&mut self) -> String {
        describe(&self.next_event().await)
    }

    /// The next `count` events as short lines.
    pub(super) async fn next_lines(&mut self, count: usize) -> Vec<String> {
        let mut lines = Vec::new();
        for _ in 0..count {
            lines.push(self.next_line().await);
        }
        lines
    }

    /// The events as short lines, up to the one that ends the turn.
    pub(super) async fn events_until_turn_ends(&mut self) -> Vec<String> {
        let mut lines = Vec::new();
        loop {
            let event = self.next_event().await;
            lines.push(describe(&event));
            if matches!(
                event,
                AgentEvent::TurnDone | AgentEvent::TurnCancelled | AgentEvent::TurnFailed(_)
            ) {
                return lines;
            }
        }
    }

    pub(super) fn requests(&self) -> Vec<Request> {
        self.requests
            .lock()
            .expect("a test thread panicked")
            .clone()
    }
}

pub(in crate::agent) fn describe(event: &AgentEvent) -> String {
    match event {
        AgentEvent::TextChunk(text) => format!("text {text}"),
        AgentEvent::TextCompleted(text) => format!("text completed {text}"),
        AgentEvent::ReasoningSummaryPartStarted => "reasoning part".to_owned(),
        AgentEvent::ReasoningSummaryChunk(text) => format!("reasoning {text}"),
        AgentEvent::UserMessageSent(text) => format!("sent {text}"),
        AgentEvent::UserMessageQueued(text) => format!("queued {text}"),
        AgentEvent::QueuedMessagesSent => "queue sent".to_owned(),
        AgentEvent::ToolCallStarted {
            call_id,
            description,
        } => format!("{call_id} started: {description}"),
        AgentEvent::ToolCallFinished {
            call_id,
            result: Ok(output),
        } => format!("{call_id} finished: {}", output.0),
        AgentEvent::ToolCallFinished {
            call_id,
            result: Err(error),
        } => format!("{call_id} failed: {error}"),
        AgentEvent::Usage(usage) => format!("usage {}", usage.output_tokens),
        AgentEvent::TurnDone => "turn done".to_owned(),
        AgentEvent::TurnCancelled => "turn cancelled".to_owned(),
        AgentEvent::TurnFailed(error) => format!("turn failed {error:?}"),
    }
}

pub(super) fn event(event: ModelEvent) -> Step {
    Step::Event(Ok(event))
}

pub(super) fn usage(output_tokens: u64) -> Usage {
    Usage {
        output_tokens,
        ..Usage::default()
    }
}

/// The model calls one of the `mock_tools`.
pub(super) fn tool_call(call_id: &str, name: &str, arguments: Value) -> Step {
    event(ModelEvent::ItemCompleted(ConversationItem::ToolCall {
        call_id: call_id.to_owned(),
        name: name.to_owned(),
        arguments,
    }))
}

/// A response that ends with no usage worth looking at.
pub(super) fn completed() -> Step {
    event(ModelEvent::Completed {
        usage: Usage::default(),
    })
}

/// The conversation the model got with the newest request.
pub(super) fn last_conversation(agent: &Agent) -> Vec<ConversationItem> {
    let request = agent.requests().pop().expect("no requests");
    request.conversation
}

pub(super) fn user(text: &str) -> ConversationItem {
    ConversationItem::User {
        text: text.to_owned(),
    }
}

pub(super) fn call(call_id: &str, name: &str, arguments: Value) -> ConversationItem {
    ConversationItem::ToolCall {
        call_id: call_id.to_owned(),
        name: name.to_owned(),
        arguments,
    }
}

pub(super) fn answer(call_id: &str, text: &str) -> ConversationItem {
    ConversationItem::ToolAnswer {
        call_id: call_id.to_owned(),
        text: text.to_owned(),
    }
}
