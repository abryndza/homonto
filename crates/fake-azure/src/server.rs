//! The HTTP server and its lifetime: start, serve, stop.

use std::{
    io, net,
    sync::{Arc, Mutex, PoisonError, mpsc},
    time::Duration,
    vec,
};

use axum::{
    Router,
    body::{Body, Bytes},
    extract::State,
    http::{HeaderMap, StatusCode, header::CONTENT_TYPE},
    response::{IntoResponse, Response},
    routing::post,
};
use futures_util::stream;
use tokio::{net::TcpListener, runtime::Runtime, sync::oneshot, task::JoinHandle};

use crate::{
    body::{self, Action},
    scenario::{Reply, Scenario},
};

/// The only key the server accepts in the `api-key` header.
pub const API_KEY: &str = "fake-key";

const RESPONSES_PATH: &str = "/openai/v1/responses";

/// How long `Drop` waits for the server to close its port.
const STOP_TIMEOUT: Duration = Duration::from_secs(1);

pub struct FakeAzure {
    url: String,
    // `Option`s only so `Drop` and `wait` can take them out.
    runtime: Option<Runtime>,
    shutdown: Option<oneshot::Sender<()>>,
    server: Option<JoinHandle<io::Result<()>>>,
    stopped: mpsc::Receiver<()>,
}

impl FakeAzure {
    /// Starts the server on a free port.
    pub fn start(scenario: Scenario) -> io::Result<Self> {
        Self::start_on(scenario, 0)
    }

    /// Starts the server on `port` of 127.0.0.1; port 0 picks a free one.
    pub fn start_on(scenario: Scenario, port: u16) -> io::Result<Self> {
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

        let (shutdown, shutdown_signal) = oneshot::channel::<()>();
        let (stopped_signal, stopped) = mpsc::sync_channel(1);

        let server = runtime.spawn(async move {
            let result = axum::serve(listener, router(scenario))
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

type SharedScenario = Arc<Mutex<Scenario>>;

fn router(scenario: Scenario) -> Router {
    Router::new()
        .route(RESPONSES_PATH, post(responses))
        .with_state(Arc::new(Mutex::new(scenario)))
}

async fn responses(State(scenario): State<SharedScenario>, headers: HeaderMap) -> Response {
    if headers.get("api-key").is_none_or(|key| key != API_KEY) {
        return StatusCode::UNAUTHORIZED.into_response();
    }

    // Nothing panics while the lock is held, so a poisoned lock still holds a whole scenario.
    let mut scenario = scenario.lock().unwrap_or_else(PoisonError::into_inner);
    match scenario.next_reply() {
        Some(reply) => reply_response(reply),
        None => exhausted_response(scenario.served()),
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
            let body = Body::from_stream(stream::unfold(actions.into_iter(), next_chunk));
            (status, [(CONTENT_TYPE, "text/event-stream")], body).into_response()
        }
        Reply::Json { status, body } => {
            (status, [(CONTENT_TYPE, "application/json")], body).into_response()
        }
    }
}

/// Runs the actions up to the next chunk. An error makes hyper break the connection.
async fn next_chunk(
    mut actions: vec::IntoIter<Action>,
) -> Option<(io::Result<Bytes>, vec::IntoIter<Action>)> {
    loop {
        match actions.next()? {
            Action::Send(bytes) => return Some((Ok(bytes), actions)),
            Action::Wait(delay) => tokio::time::sleep(delay).await,
            Action::Disconnect => {
                // Without a pause hyper sees the error before it writes the bytes it holds,
                // headers included, and the client gets nothing. Returning `Pending` once
                // lets hyper flush them first.
                tokio::task::yield_now().await;
                let error = io::Error::other("the scenario disconnects");
                return Some((Err(error), actions));
            }
        }
    }
}

fn exhausted_response(served: usize) -> Response {
    let message = format!("fake-azure: scenario exhausted after {served} replies");
    (StatusCode::INTERNAL_SERVER_ERROR, message).into_response()
}
