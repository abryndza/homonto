//! A fake Azure `OpenAI` server on localhost, so tests and manual runs of homonto spend no
//! tokens.
//!
//! The server runs on a runtime of its own, so it works the same from a plain `#[test]`, a
//! `#[tokio::test]` and the binary.

use std::{io, net, sync::mpsc, time::Duration};

use axum::{
    Router,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
};
use tokio::{
    net::TcpListener,
    runtime::Runtime,
    sync::oneshot,
    task::{JoinError, JoinHandle},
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
    pub fn start() -> io::Result<Self> {
        Self::start_on(0)
    }

    /// Starts the server on `port` of 127.0.0.1; port 0 picks a free one.
    pub fn start_on(port: u16) -> io::Result<Self> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("fake-azure")
            .enable_io()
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
            let result = axum::serve(listener, router())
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
        runtime.block_on(server).map_err(join_error)?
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

fn router() -> Router {
    Router::new().route(RESPONSES_PATH, post(responses))
}

async fn responses(headers: HeaderMap) -> Response {
    if headers.get("api-key").is_none_or(|key| key != API_KEY) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    (
        StatusCode::NOT_IMPLEMENTED,
        "fake-azure: scenarios are not implemented yet",
    )
        .into_response()
}

fn join_error(error: JoinError) -> io::Error {
    io::Error::other(error)
}
