//! The HTTP server and its lifetime: start, serve, stop.

use std::{
    io::{self, Write},
    net,
    sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc},
    time::Duration,
};

use async_stream::try_stream;
use axum::{
    Router,
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode, header::CONTENT_TYPE},
    response::Response,
    routing::post,
};
use futures_util::Stream;
use tokio::{net::TcpListener, runtime::Runtime, sync::oneshot, task::JoinHandle};

use crate::{
    body::{self, Action},
    request::Request,
    scenario::{Reply, Scenario},
};

/// The only key the server accepts in the `api-key` header.
pub const API_KEY: &str = "fake-key";

const RESPONSES_PATH: &str = "/openai/v1/responses";

/// The body Azure sends with a 401 for an invalid key (transcript 14 in
/// `docs/api-transcripts.md`). A missing key wasn't recorded; it gets the same body.
const UNAUTHORIZED_BODY: &str = r#"{"error":{"code":"401","message":"Access denied due to invalid subscription key or wrong API endpoint. Make sure to provide a valid key for an active subscription and use a correct regional API endpoint for your resource."}}"#;

/// How long `Drop` waits for the server to close its port.
const STOP_TIMEOUT: Duration = Duration::from_secs(1);

/// Where the server records the requests that pass the key check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Record {
    /// In a list that `FakeAzure::requests` copies; for tests.
    InMemory,
    /// On stdout, one JSON Lines line per request, as each comes; for the binary. Nothing
    /// is kept, so `FakeAzure::requests` stays empty.
    Stdout,
}

pub struct FakeAzure {
    url: String,
    state: Arc<ServerState>,
    // `Option`s only so `Drop` and `wait` can take them out.
    runtime: Option<Runtime>,
    shutdown: Option<oneshot::Sender<()>>,
    server: Option<JoinHandle<io::Result<()>>>,
    stopped: mpsc::Receiver<()>,
}

impl FakeAzure {
    /// Starts the server on a free port, recording requests in memory.
    pub fn start(scenario: Scenario) -> io::Result<Self> {
        Self::start_on(scenario, 0, Record::InMemory)
    }

    /// Starts the server on `port` of 127.0.0.1; port 0 picks a free one.
    pub fn start_on(scenario: Scenario, port: u16, record: Record) -> io::Result<Self> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("fake-azure")
            .enable_io()
            .enable_time()
            .build()?;

        // Bound outside the runtime: `block_on` panics when called from async code, e.g. a
        // `#[tokio::test]`.
        let listener = net::TcpListener::bind(("127.0.0.1", port))?;
        listener.set_nonblocking(true)?;
        let url = format!("http://{}", listener.local_addr()?);
        let listener = {
            let _runtime = runtime.enter();
            TcpListener::from_std(listener)?
        };

        let state = Arc::new(ServerState {
            scenario: Mutex::new(scenario),
            record,
            requests: Mutex::default(),
        });
        let (shutdown, shutdown_signal) = oneshot::channel::<()>();
        let (stopped_signal, stopped) = mpsc::sync_channel(1);

        let router = router(Arc::clone(&state));
        let server = runtime.spawn(async move {
            let result = axum::serve(listener, router)
                .with_graceful_shutdown(async {
                    // A dropped sender stops the server as well as a sent signal.
                    shutdown_signal.await.ok();
                })
                .await;
            // The listener is closed by now. Nobody waits for the signal when the
            // server is not being dropped.
            stopped_signal.send(()).ok();
            result
        });

        Ok(Self {
            url,
            state,
            runtime: Some(runtime),
            shutdown: Some(shutdown),
            server: Some(server),
            stopped,
        })
    }

    /// The base URL, e.g. `http://127.0.0.1:54321`, to put in `AZURE_OPENAI_ENDPOINT`.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// A copy of the requests that passed the key check, in the order they came; empty
    /// unless the server records `Record::InMemory`.
    pub fn requests(&self) -> Vec<Request> {
        self.state.requests().to_vec()
    }

    /// Serves until the server fails; for the binary, which a signal stops. Panics when
    /// called from async code, like `Runtime::block_on`.
    pub fn wait(mut self) -> io::Result<()> {
        let (Some(runtime), Some(server)) = (self.runtime.as_ref(), self.server.take()) else {
            return Ok(());
        };
        runtime.block_on(server).map_err(io::Error::other)?
    }
}

impl Drop for FakeAzure {
    fn drop(&mut self) {
        if let Some(shutdown) = self.shutdown.take() {
            // The server may have stopped already; then there is nothing to signal.
            shutdown.send(()).ok();
        }
        // Blocks only this thread: the server runs on its own runtime. Waiting means the
        // port is closed once `drop` returns. A timeout or an already stopped server is fine:
        // the runtime goes away below anyway.
        self.stopped.recv_timeout(STOP_TIMEOUT).ok();
        if let Some(runtime) = self.runtime.take() {
            // A plain drop of a runtime panics inside async code, e.g. at the end of a
            // `#[tokio::test]`.
            runtime.shutdown_background();
        }
    }
}

struct ServerState {
    scenario: Mutex<Scenario>,
    record: Record,
    /// Stays empty with `Record::Stdout`.
    requests: Mutex<Vec<Request>>,
}

impl ServerState {
    // Nothing panics while either lock is held, so a poisoned lock still guards whole data.

    fn scenario(&self) -> MutexGuard<'_, Scenario> {
        self.scenario.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn requests(&self) -> MutexGuard<'_, Vec<Request>> {
        self.requests.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn router(state: Arc<ServerState>) -> Router {
    Router::new()
        // A long conversation passes axum's default 2 MB body limit; the fake records and
        // answers it like any other.
        .route(
            RESPONSES_PATH,
            post(responses).layer(DefaultBodyLimit::disable()),
        )
        .with_state(state)
}

async fn responses(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if headers.get("api-key").is_none_or(|key| key != API_KEY) {
        return response(
            StatusCode::UNAUTHORIZED,
            "application/json",
            UNAUTHORIZED_BODY.into(),
        );
    }

    let request = Request {
        body: String::from_utf8_lossy(&body).into_owned(),
    };
    match state.record {
        Record::InMemory => state.requests().push(request),
        Record::Stdout => print(&request),
    }

    let mut scenario = state.scenario();
    match scenario.next_reply() {
        Some(reply) => reply_response(reply),
        None => exhausted_response(scenario.served()),
    }
}

/// A blocking write, unlike the rest of the handler: stdout goes to a terminal, a pipe or a
/// file, and the binary serves a single client, so a slow reader can only slow that client.
fn print(request: &Request) {
    // `Stdout` flushes at each newline, so a reader sees every request as it comes.
    if let Err(error) = writeln!(io::stdout().lock(), "{}", request.line()) {
        // The printed requests are only an aid, so the session goes on without them.
        writeln!(io::stderr(), "fake-azure: cannot print a request: {error}").ok();
    }
}

fn reply_response(reply: Reply) -> Response {
    match reply {
        Reply::Stream {
            status,
            steps,
            chunking,
        } => {
            let actions = body::actions(steps, chunking.as_ref());
            let body = Body::from_stream(body_stream(actions));
            response(status, "text/event-stream", body)
        }
        Reply::Json {
            status,
            headers,
            body,
        } => {
            let mut response = response(status, "application/json", body.into());
            response.headers_mut().extend(headers);
            response
        }
    }
}

/// Runs the actions as the body is read. An error makes hyper break the connection.
fn body_stream(actions: Vec<Action>) -> impl Stream<Item = io::Result<Bytes>> {
    try_stream! {
        for action in actions {
            match action {
                Action::Send(bytes) => yield bytes,
                Action::Wait(delay) => tokio::time::sleep(delay).await,
                Action::Disconnect => {
                    // Without a pause hyper sees the error before it writes the bytes it
                    // holds, headers included, and the client gets nothing. Returning
                    // `Pending` once lets hyper flush them first.
                    tokio::task::yield_now().await;
                    Err(io::Error::other("the scenario disconnects"))?;
                }
            }
        }
    }
}

fn exhausted_response(served: usize) -> Response {
    let message = format!("fake-azure: scenario exhausted after {served} replies");
    response(
        StatusCode::INTERNAL_SERVER_ERROR,
        "text/plain; charset=utf-8",
        message.into(),
    )
}

#[expect(
    clippy::expect_used,
    reason = "the builder fails only on a header it cannot convert, and both come typed or static"
)]
fn response(status: StatusCode, content_type: &'static str, body: Body) -> Response {
    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, content_type)
        .body(body)
        .expect("a typed status and a static content type always build a response")
}
