use std::{
    collections::{HashMap, VecDeque},
    error::Error,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use async_trait::async_trait;
use futures_util::{Stream, StreamExt, stream};
use serde_json::json;
use tokio::{
    sync::{Notify, mpsc},
    task::JoinHandle,
};
use tokio_util::sync::CancellationToken;

use harness::{
    agent::{Agent, Event},
    config::Config,
    conversation::{Conversation, ResponseItem},
    provider::{ModelEvent, ModelEvents, Provider, ProviderError, Usage},
    tool::{self, BuildTool, ToolCall, ToolError, ToolOutput},
};

pub type TestResult = Result<(), Box<dyn Error>>;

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
    async fn stream(&self, conversation: &Conversation) -> Result<ModelEvents, ProviderError> {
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

        let events = stream::iter(answer);
        if self.stalls_first_answer && self.requests().len() == 1 {
            let (sender, receiver) = mpsc::channel(1);
            *self.stalled.lock().expect("stalled lock poisoned") = Some(sender);
            return Ok(events.chain(stalled(receiver)).boxed());
        }
        Ok(events.boxed())
    }
}

/// Never yields, and stays open until it is dropped; the drop closes `receiver`, which the
/// test can wait for through its sender.
fn stalled(
    receiver: mpsc::Receiver<Result<ModelEvent, ProviderError>>,
) -> impl Stream<Item = Result<ModelEvent, ProviderError>> {
    stream::unfold(receiver, |mut receiver| async move {
        let event = receiver.recv().await?;
        Some((event, receiver))
    })
}

// The default limits of the program.
const MAX_TOOL_CONCURRENCY: usize = 10;
const MAX_TURN_REQUESTS: usize = 25;

pub fn start_agent(provider: &Arc<FakeProvider>) -> TestAgent {
    TestAgent::new(config(
        provider,
        MAX_TOOL_CONCURRENCY,
        MAX_TURN_REQUESTS,
        Arc::new(tool::build),
    ))
}

pub fn start_agent_with_waiting_tools(
    provider: &Arc<FakeProvider>,
    tools: &WaitingTools,
    max_tool_concurrency: usize,
) -> TestAgent {
    TestAgent::new(config(
        provider,
        max_tool_concurrency,
        MAX_TURN_REQUESTS,
        tools.build_tool(),
    ))
}

pub fn start_agent_with_request_limit(
    provider: &Arc<FakeProvider>,
    tools: &WaitingTools,
    max_turn_requests: usize,
) -> TestAgent {
    TestAgent::new(config(
        provider,
        MAX_TOOL_CONCURRENCY,
        max_turn_requests,
        tools.build_tool(),
    ))
}

fn config(
    provider: &Arc<FakeProvider>,
    max_tool_concurrency: usize,
    max_turn_requests: usize,
    build_tool: BuildTool,
) -> Arc<Config> {
    Arc::new(Config::new(
        provider.clone(),
        "You are a helpful assistant.".to_owned(),
        max_tool_concurrency,
        max_turn_requests,
        build_tool,
    ))
}

/// The tools `wait` and `wait_alone`, which the fake provider can call: they run until the
/// test releases their label (the arguments of the call), and answer with that label.
/// `wait_alone` is not concurrency-safe.
pub struct WaitingTools {
    shared: Arc<Shared>,
    started: mpsc::UnboundedReceiver<String>,
}

#[derive(Default)]
struct Shared {
    gates: Mutex<HashMap<String, Arc<Notify>>>,
    running: AtomicUsize,
    most_running: AtomicUsize,
    started: Option<mpsc::UnboundedSender<String>>,
}

impl Shared {
    fn gate(&self, label: &str) -> Arc<Notify> {
        let mut gates = self.gates.lock().expect("gates lock poisoned");
        gates.entry(label.to_owned()).or_default().clone()
    }
}

impl WaitingTools {
    pub fn new() -> Self {
        let (sender, started) = mpsc::unbounded_channel();
        let shared = Arc::new(Shared {
            started: Some(sender),
            ..Shared::default()
        });
        Self { shared, started }
    }

    fn build_tool(&self) -> BuildTool {
        let shared = self.shared.clone();
        Arc::new(move |name, arguments| match name {
            "wait" => Ok(Box::new(Waiting {
                label: arguments.to_owned(),
                concurrency_safe: true,
                shared: shared.clone(),
            })),
            "wait_alone" => Ok(Box::new(Waiting {
                label: arguments.to_owned(),
                concurrency_safe: false,
                shared: shared.clone(),
            })),
            "panic" => Ok(Box::new(Panicking)),
            _ => tool::build(name, arguments),
        })
    }

    pub async fn next_started(&mut self) -> String {
        tokio::time::timeout(Duration::from_secs(1), self.started.recv())
            .await
            .expect("a tool call started within a second")
            .expect("the tools are alive")
    }

    /// Whether a call starts running within a short time.
    pub async fn starts_another(&mut self) -> bool {
        tokio::time::timeout(Duration::from_millis(100), self.started.recv())
            .await
            .is_ok()
    }

    pub fn release(&self, label: &str) {
        self.shared.gate(label).notify_one();
    }

    pub fn most_running_at_once(&self) -> usize {
        self.shared.most_running.load(Ordering::SeqCst)
    }
}

struct Waiting {
    label: String,
    concurrency_safe: bool,
    shared: Arc<Shared>,
}

#[async_trait]
impl ToolCall for Waiting {
    fn is_concurrency_safe(&self) -> bool {
        self.concurrency_safe
    }

    fn describe(&self) -> String {
        format!("wait {}", self.label)
    }

    async fn run(self: Box<Self>) -> Result<ToolOutput, ToolError> {
        let running = self.shared.running.fetch_add(1, Ordering::SeqCst) + 1;
        self.shared
            .most_running
            .fetch_max(running, Ordering::SeqCst);
        if let Some(started) = &self.shared.started {
            #[expect(
                clippy::let_underscore_must_use,
                reason = "a test may drop `WaitingTools` while its calls still run"
            )]
            let _ = started.send(self.label.clone());
        }

        self.shared.gate(&self.label).notified().await;

        self.shared.running.fetch_sub(1, Ordering::SeqCst);
        Ok(ToolOutput::new(self.label.clone()))
    }
}

struct Panicking;

#[async_trait]
impl ToolCall for Panicking {
    fn is_concurrency_safe(&self) -> bool {
        true
    }

    fn describe(&self) -> String {
        "panic".to_owned()
    }

    async fn run(self: Box<Self>) -> Result<ToolOutput, ToolError> {
        panic!("the panicking tool ran");
    }
}

pub fn panic_call(call_id: &str) -> ResponseItem {
    tool_call(call_id, "panic", "")
}

pub fn wait_call(call_id: &str, label: &str) -> ResponseItem {
    tool_call(call_id, "wait", label)
}

pub fn wait_alone_call(call_id: &str, label: &str) -> ResponseItem {
    tool_call(call_id, "wait_alone", label)
}

/// An agent without a task, for calling `run_turn` directly, and the receiver of its events.
pub fn new_agent(provider: &Arc<FakeProvider>) -> (Agent, mpsc::UnboundedReceiver<Event>) {
    let (events, receiver) = mpsc::unbounded_channel();
    let config = config(
        provider,
        MAX_TOOL_CONCURRENCY,
        MAX_TURN_REQUESTS,
        Arc::new(tool::build),
    );
    (Agent::new(config, events), receiver)
}

/// Runs the turns of an `Agent` one after another on tasks, the way a front end does.
pub struct TestAgent {
    /// The task of the last turn. It gives the agent back when the turn ends.
    last_turn: Option<JoinHandle<Agent>>,
    cancel: CancellationToken,
    events: mpsc::UnboundedReceiver<Event>,
}

impl TestAgent {
    fn new(config: Arc<Config>) -> Self {
        let (event_sender, events) = mpsc::unbounded_channel();
        let agent = Agent::new(config, event_sender);
        Self {
            last_turn: Some(tokio::spawn(async move { agent })),
            cancel: CancellationToken::new(),
            events,
        }
    }

    /// Drops the running turn, like a front end that quits during it.
    pub fn drop_turn(mut self) {
        if let Some(turn) = self.last_turn.take() {
            turn.abort();
        }
    }
}

/// Starts a turn after the one before has ended.
pub fn send(agent: &mut TestAgent, text: &str) {
    let previous = agent.last_turn.take().expect("the last turn is kept");
    let cancel = CancellationToken::new();
    agent.cancel = cancel.clone();
    let text = text.to_owned();
    agent.last_turn = Some(tokio::spawn(async move {
        let mut agent = previous.await.expect("the turn before did not panic");
        agent.run_turn(text, cancel).await;
        agent
    }));
}

pub fn cancel(agent: &mut TestAgent) {
    agent.cancel.cancel();
}

/// Reads events up to and including `TurnDone`, `TurnFailed` or `TurnCancelled`.
pub async fn events_of_turn(agent: &mut TestAgent) -> Vec<Event> {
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

pub async fn next_event(agent: &mut TestAgent) -> Option<Event> {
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
        summary: Vec::new(),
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
