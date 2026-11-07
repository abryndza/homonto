//! Fake OpenAI HTTP server for integration tests.
//!
//! Built on a tokio TCP listener bound to `127.0.0.1:0` (the system picks a free
//! port). A [`Script`] gives an HTTP status and a list of [`Step`]s ("send bytes" /
//! "wait"); after the last step the connection closes. The response has
//! `Content-Type: text/event-stream`, `Connection: close` and no `Content-Length`.
//! Each request's headers and JSON body are recorded.
#![allow(dead_code)] // each test crate uses only part of the helpers

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

/// One step of a scripted response.
#[derive(Debug, Clone)]
pub enum Step {
    /// Write these bytes to the connection and flush.
    Send(Vec<u8>),
    /// Do nothing for this long.
    Wait(Duration),
}

/// Cuts `bytes` into pieces of `piece_len` bytes with a pause after each piece.
pub fn pieces(bytes: &[u8], piece_len: usize, pause: Duration) -> Vec<Step> {
    bytes
        .chunks(piece_len)
        .flat_map(|piece| [Step::Send(piece.to_vec()), Step::Wait(pause)])
        .collect()
}

/// What the server answers to every request.
#[derive(Debug, Clone)]
pub struct Script {
    pub status: u16,
    /// Pause after reading the request, before the status line is written.
    pub head_delay: Duration,
    pub steps: Vec<Step>,
}

impl Script {
    /// Status 200 with the given steps.
    pub fn ok(steps: Vec<Step>) -> Self {
        Self {
            status: 200,
            head_delay: Duration::ZERO,
            steps,
        }
    }

    /// Status `status` with the given body bytes.
    pub fn status(status: u16, body: &[u8]) -> Self {
        Self {
            status,
            head_delay: Duration::ZERO,
            steps: vec![Step::Send(body.to_vec())],
        }
    }

    /// Accepts the request, then waits `delay` before answering anything.
    pub fn delayed_head(delay: Duration) -> Self {
        Self {
            head_delay: delay,
            ..Self::ok(Vec::new())
        }
    }
}

/// A request the server received.
#[derive(Debug, Clone)]
pub struct RecordedRequest {
    pub method: String,
    pub path: String,
    /// Header names are lowercased.
    pub headers: Vec<(String, String)>,
    pub body: serde_json::Value,
}

impl RecordedRequest {
    /// Value of the header with this (case-insensitive) name.
    pub fn header(&self, name: &str) -> Option<&str> {
        let name = name.to_ascii_lowercase();
        self.headers
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.as_str())
    }
}

/// A running fake server. The listener task stops when this value is dropped.
pub struct FakeOpenAi {
    base_url: String,
    requests: Arc<Mutex<Vec<RecordedRequest>>>,
    closed: Arc<AtomicUsize>,
    task: JoinHandle<()>,
}

impl FakeOpenAi {
    /// Binds `127.0.0.1:0` and starts answering every request with `script`.
    pub async fn start(script: Script) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let base_url = format!("http://{}", listener.local_addr().expect("local addr"));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let recorded = Arc::clone(&requests);
        let closed = Arc::new(AtomicUsize::new(0));
        let closed_counter = Arc::clone(&closed);
        let task = tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    return;
                };
                tokio::spawn(serve(
                    stream,
                    script.clone(),
                    Arc::clone(&recorded),
                    Arc::clone(&closed_counter),
                ));
            }
        });
        Self {
            base_url,
            requests,
            closed,
            task,
        }
    }

    /// Number of connections the client has closed so far (seen as EOF or a read error).
    pub fn closed_connections(&self) -> usize {
        self.closed.load(Ordering::SeqCst)
    }

    /// Waits until at least `count` connections were closed by the client.
    /// Returns `false` if that did not happen within `timeout`.
    pub async fn wait_for_closed_connections(&self, count: usize, timeout: Duration) -> bool {
        let deadline = tokio::time::Instant::now() + timeout;
        while self.closed_connections() < count {
            if tokio::time::Instant::now() >= deadline {
                return false;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        true
    }

    /// Base URL to put in the provider config, e.g. `http://127.0.0.1:41234`.
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Requests received so far, in arrival order.
    pub fn requests(&self) -> Vec<RecordedRequest> {
        self.requests.lock().expect("lock").clone()
    }
}

impl Drop for FakeOpenAi {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn serve(
    mut stream: TcpStream,
    script: Script,
    recorded: Arc<Mutex<Vec<RecordedRequest>>>,
    closed: Arc<AtomicUsize>,
) {
    let _ = stream.set_nodelay(true);
    let Some(request) = read_request(&mut stream).await else {
        return;
    };
    recorded.lock().expect("lock").push(request);

    // After the request, the client sends nothing more: any read result (EOF or error)
    // means it closed the connection.
    let (mut read_half, mut stream) = stream.into_split();
    tokio::spawn(async move {
        let mut buf = [0u8; 256];
        while matches!(read_half.read(&mut buf).await, Ok(n) if n > 0) {}
        closed.fetch_add(1, Ordering::SeqCst);
    });

    tokio::time::sleep(script.head_delay).await;
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n",
        script.status,
        reason(script.status)
    );
    if stream.write_all(head.as_bytes()).await.is_err() || stream.flush().await.is_err() {
        return;
    }
    for step in script.steps {
        match step {
            Step::Send(bytes) => {
                if stream.write_all(&bytes).await.is_err() || stream.flush().await.is_err() {
                    return;
                }
            }
            Step::Wait(duration) => tokio::time::sleep(duration).await,
        }
    }
    let _ = stream.shutdown().await;
}

async fn read_request(stream: &mut TcpStream) -> Option<RecordedRequest> {
    let mut buf = Vec::new();
    let head_end = loop {
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
        let mut tmp = [0u8; 4096];
        let n = stream.read(&mut tmp).await.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&tmp[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
    let mut lines = head.split("\r\n");
    let mut request_line = lines.next()?.split(' ');
    let method = request_line.next()?.to_string();
    let path = request_line.next()?.to_string();
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(n, v)| (n.trim().to_ascii_lowercase(), v.trim().to_string()))
        .collect();
    let content_length: usize = headers
        .iter()
        .find(|(n, _)| n == "content-length")
        .and_then(|(_, v)| v.parse().ok())
        .unwrap_or(0);

    let body_start = head_end + 4;
    while buf.len() < body_start + content_length {
        let mut tmp = [0u8; 4096];
        let n = stream.read(&mut tmp).await.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&tmp[..n]);
    }
    let body = serde_json::from_slice(&buf[body_start..body_start + content_length]).ok()?;
    Some(RecordedRequest {
        method,
        path,
        headers,
        body,
    })
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "Status",
    }
}
