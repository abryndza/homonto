use tokio::sync::mpsc::{self, Sender, UnboundedReceiver};
use tokio::task::JoinHandle;
use tokio::time::{Duration, timeout};

use crate::agent::mock_provider::{MockProvider, Request, Requests, Response, Step};
use crate::agent::{AgentEvent, AgentLoop, Command};
use crate::provider::{ConversationItem, ModelEvent, Usage};

/// An agent loop running in a task, with the mock provider behind it.
pub(super) struct Agent {
    commands: Sender<Command>,
    events: UnboundedReceiver<AgentEvent>,
    requests: Requests,
    task: JoinHandle<()>,
}

/// Pauses the clock: it moves on only when the agent loop and the mock provider have nothing
/// left to do. So `assert_no_event` is sure the loop handled everything sent so far, and the
/// timeouts below fire only when the loop is really stuck.
pub(super) fn start(responses: Vec<Response>) -> Agent {
    tokio::time::pause();
    let (provider, requests) = MockProvider::new(responses);
    let (commands, command_rx) = mpsc::channel(32);
    #[expect(
        clippy::disallowed_methods,
        reason = "the events channel is unbounded so the network never waits for the front end"
    )]
    let (event_tx, events) = mpsc::unbounded_channel();
    let task = tokio::spawn(AgentLoop::new(Box::new(provider), command_rx, event_tx).run());
    Agent {
        commands,
        events,
        requests,
        task,
    }
}

impl Agent {
    pub(super) async fn send(&self, command: Command) {
        self.commands.send(command).await.expect("run has ended");
    }

    /// Sends the message that starts a turn and checks that the agent loop confirms it.
    pub(super) async fn start_turn(&mut self, message: &str) {
        self.send(Command::UserMessage(message.to_owned())).await;
        assert_eq!(self.next_line().await, format!("sent {:?}", [message]));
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

    /// Relies on the clock `start` paused: the loop has handled everything sent so far before
    /// this returns.
    pub(super) async fn assert_no_event(&mut self) {
        let event = timeout(Duration::from_millis(50), self.events.recv()).await;
        assert!(event.is_err(), "an event arrived: {event:?}");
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

pub(super) fn describe(event: &AgentEvent) -> String {
    match event {
        AgentEvent::TextChunk(text) => format!("text {text}"),
        AgentEvent::ReasoningSummaryPartStarted => "reasoning part".to_owned(),
        AgentEvent::ReasoningSummaryChunk(text) => format!("reasoning {text}"),
        AgentEvent::MessagesSent(messages) => format!("sent {messages:?}"),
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

/// A response that ends with no usage worth looking at.
pub(super) fn completed() -> Step {
    event(ModelEvent::Completed {
        usage: Usage::default(),
    })
}

pub(super) fn user(text: &str) -> ConversationItem {
    ConversationItem::User {
        text: text.to_owned(),
    }
}
