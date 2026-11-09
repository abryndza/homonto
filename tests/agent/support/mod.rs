//! A `FakeProvider` and helpers for testing the agent without a terminal or HTTP.

use std::{
    collections::VecDeque,
    error::Error,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use async_trait::async_trait;
use serde_json::json;
use tokio::sync::mpsc;

use harness::{
    agent::{Agent, Command, Event, spawn},
    conversation::{Conversation, ResponseItem},
    provider::{ModelEvent, ModelEventStream, Provider, ProviderError, Usage},
};

pub type TestResult = Result<(), Box<dyn Error>>;

/// What the provider received in one call.
#[derive(Debug, PartialEq, Eq)]
pub struct Request {
    pub items: Vec<ResponseItem>,
    pub unstored_items: Vec<ResponseItem>,
    pub stored_response_id: Option<String>,
}

/// What one provider call gives: an error before streaming, or a stream of events and errors.
type Reply = Result<Vec<Result<ModelEvent, ProviderError>>, ProviderError>;

/// Replays one prepared answer per call and records what it received.
#[derive(Default)]
pub struct FakeProvider {
    replies: Mutex<VecDeque<Reply>>,
    requests: Mutex<Vec<Request>>,
    stalled: Mutex<Option<mpsc::Sender<Result<ModelEvent, ProviderError>>>>,
    stalls_first_answer: bool,
    never_connects: bool,
}

impl FakeProvider {
    pub fn answering(answers: Vec<Vec<ModelEvent>>) -> Arc<Self> {
        let replies = answers
            .into_iter()
            .map(|answer| Ok(answer.into_iter().map(Ok).collect()))
            .collect();
        Self::replying(replies)
    }

    pub fn replying(replies: Vec<Reply>) -> Arc<Self> {
        Arc::new(Self {
            replies: Mutex::new(replies.into()),
            ..Self::default()
        })
    }

    /// The first answer stops after its events and stays open until the agent drops the stream.
    pub fn stalling_first(answers: Vec<Vec<ModelEvent>>) -> Arc<Self> {
        let replies: Vec<Reply> = answers
            .into_iter()
            .map(|answer| Ok(answer.into_iter().map(Ok).collect()))
            .collect();
        Arc::new(Self {
            replies: Mutex::new(replies.into()),
            stalls_first_answer: true,
            ..Self::default()
        })
    }

    /// The call never returns, like a request that waits for the server.
    pub fn never_connecting() -> Arc<Self> {
        Arc::new(Self {
            never_connects: true,
            ..Self::default()
        })
    }

    /// Resolves when the agent has dropped the stalled stream.
    pub async fn stalled_stream_dropped(&self) {
        let sender = self
            .stalled
            .lock()
            .expect("stalled lock poisoned")
            .clone()
            .expect("the first answer was requested");
        sender.closed().await;
    }

    pub fn requests(&self) -> std::sync::MutexGuard<'_, Vec<Request>> {
        self.requests.lock().expect("requests lock poisoned")
    }
}

#[async_trait]
impl Provider for FakeProvider {
    async fn stream(&self, conversation: &Conversation) -> Result<ModelEventStream, ProviderError> {
        self.requests().push(Request {
            items: conversation.items.clone(),
            unstored_items: conversation.unstored_items().cloned().collect(),
            stored_response_id: conversation.stored_response_id().map(str::to_owned),
        });
        if self.never_connects {
            std::future::pending::<()>().await;
        }
        let answer = self
            .replies
            .lock()
            .expect("replies lock poisoned")
            .pop_front()
            .ok_or_else(|| ProviderError::Other("no prepared answer".to_owned()))??;

        let (sender, receiver) = mpsc::channel(answer.len().max(1));
        for event in answer {
            sender
                .try_send(event)
                .expect("channel sized for the answer");
        }
        if self.stalls_first_answer && self.requests().len() == 1 {
            *self.stalled.lock().expect("stalled lock poisoned") = Some(sender);
        }
        Ok(receiver)
    }
}

pub fn start_agent(provider: &Arc<FakeProvider>) -> Agent {
    spawn(provider.clone(), "You are a helpful assistant.".to_owned())
}

pub fn send(agent: &Agent, text: &str) {
    agent
        .commands
        .send(Command::UserMessage(text.to_owned()))
        .expect("agent is running");
}

pub fn cancel(agent: &Agent) {
    agent
        .commands
        .send(Command::Cancel)
        .expect("agent is running");
}

/// Reads events up to and including `TurnDone`, `TurnFailed` or `TurnCancelled`.
pub async fn events_of_turn(agent: &mut Agent) -> Vec<Event> {
    let mut events = Vec::new();
    while let Some(event) = next_event(agent).await {
        let finished = matches!(
            event,
            Event::TurnDone { .. } | Event::TurnFailed(_) | Event::TurnCancelled
        );
        events.push(event);
        if finished {
            break;
        }
    }
    events
}

pub async fn next_event(agent: &mut Agent) -> Option<Event> {
    tokio::time::timeout(Duration::from_secs(1), agent.events.recv())
        .await
        .expect("the agent sent an event within a second")
}

pub fn user(text: &str) -> ResponseItem {
    ResponseItem::User {
        text: text.to_owned(),
    }
}

pub fn assistant(text: &str) -> ResponseItem {
    ResponseItem::Assistant {
        id: None,
        text: text.to_owned(),
    }
}

pub fn reasoning(encrypted: &str) -> ResponseItem {
    ResponseItem::Reasoning {
        id: None,
        encrypted: encrypted.to_owned(),
    }
}

/// A `read` call for the whole file at `path`.
pub fn read_call(call_id: &str, path: &Path) -> ResponseItem {
    tool_call(call_id, "read", &read_arguments(path))
}

pub fn read_arguments(path: &Path) -> String {
    json!({ "path": path, "offset": null, "limit": null }).to_string()
}

pub fn tool_call(call_id: &str, name: &str, arguments: &str) -> ResponseItem {
    ResponseItem::ToolCall {
        id: None,
        call_id: call_id.to_owned(),
        name: name.to_owned(),
        arguments: arguments.to_owned(),
    }
}

pub fn tool_answer(call_id: &str, text: &str, is_error: bool) -> ResponseItem {
    ResponseItem::ToolAnswer {
        call_id: call_id.to_owned(),
        text: text.to_owned(),
        is_error,
    }
}

/// A response that ends with the tool `calls`.
pub fn calling(calls: Vec<ResponseItem>, response_id: &str) -> Vec<ModelEvent> {
    let mut events: Vec<ModelEvent> = calls.into_iter().map(ModelEvent::ItemCompleted).collect();
    events.push(done(response_id));
    events
}

/// Writes a file with a name only the calling test uses, so tests can run in parallel.
pub fn file_with(name: &str, content: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, content).expect("writable scratch dir");
    path
}

pub fn usage() -> Usage {
    Usage {
        input_tokens: 10,
        output_tokens: 5,
        reasoning_tokens: 0,
    }
}

/// An answer streamed in `chunks`, with its completed item and a final `Done`.
pub fn answer(chunks: &[&str], response_id: &str) -> Vec<ModelEvent> {
    let mut events: Vec<ModelEvent> = chunks
        .iter()
        .map(|chunk| ModelEvent::TextChunk((*chunk).to_owned()))
        .collect();
    events.push(ModelEvent::ItemCompleted(assistant(&chunks.concat())));
    events.push(done(response_id));
    events
}

pub fn done(response_id: &str) -> ModelEvent {
    ModelEvent::Done {
        response_id: response_id.to_owned(),
        usage: usage(),
    }
}
