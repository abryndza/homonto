//! A fake OpenAI HTTP server that answers every request with a scripted SSE response.

use std::{
    collections::HashMap,
    io,
    sync::{Arc, Mutex},
    time::Duration,
};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::Notify,
};

#[derive(Clone)]
pub enum Step {
    Send(Vec<u8>),
    Wait(Duration),
    /// Keeps the connection open until the client closes it; later steps are skipped.
    WaitForClientClose,
    /// Aborts the connection with a TCP reset; later steps are skipped.
    Reset,
}

/// The response to every request: the steps, then the connection closes. The status line
/// and headers go out with the first `Send` (or at the close), so a `Wait` before it
/// delays them.
#[derive(Clone)]
pub struct Script {
    pub status: u16,
    pub steps: Vec<Step>,
}

pub struct CapturedRequest {
    headers: HashMap<String, String>,
    pub body: serde_json::Value,
}

impl CapturedRequest {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).map(String::as_str)
    }
}

pub struct FakeOpenAiServer {
    base_url: String,
    requests: Arc<Mutex<Vec<CapturedRequest>>>,
    client_closed: Arc<Notify>,
}

impl FakeOpenAiServer {
    pub async fn start(script: Script) -> io::Result<Self> {
        Self::start_sequence(vec![script]).await
    }

    /// Answers the nth request with the nth script; the last script answers all later requests.
    pub async fn start_sequence(scripts: Vec<Script>) -> io::Result<Self> {
        assert!(!scripts.is_empty(), "expected at least one script");
        // Port 0 lets the system pick a free port, so tests can run in parallel.
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let base_url = format!("http://{}", listener.local_addr()?);
        let requests = Arc::new(Mutex::new(Vec::new()));
        let client_closed = Arc::new(Notify::new());

        tokio::spawn(serve(
            listener,
            scripts,
            Arc::clone(&requests),
            Arc::clone(&client_closed),
        ));

        Ok(Self {
            base_url,
            requests,
            client_closed,
        })
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Returns once the client has closed a connection during `Step::WaitForClientClose`.
    pub async fn client_closed(&self) {
        self.client_closed.notified().await;
    }

    pub fn single_request(&self) -> CapturedRequest {
        let mut requests = self.take_requests();
        assert_eq!(requests.len(), 1, "expected exactly one request");
        requests.remove(0)
    }

    /// Takes the requests received so far, oldest first; later calls return only newer ones.
    pub fn take_requests(&self) -> Vec<CapturedRequest> {
        std::mem::take(&mut *self.requests.lock().expect("requests lock"))
    }
}

/// A base URL where nothing listens, so connecting to it fails.
pub async fn unused_base_url() -> io::Result<String> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    Ok(format!("http://{}", listener.local_addr()?))
}

/// Splits `bytes` into pieces of `size` bytes with `pause` between them.
pub fn in_pieces(bytes: &[u8], size: usize, pause: Duration) -> Vec<Step> {
    bytes
        .chunks(size)
        .flat_map(|piece| [Step::Send(piece.to_vec()), Step::Wait(pause)])
        .collect()
}

async fn serve(
    listener: TcpListener,
    scripts: Vec<Script>,
    requests: Arc<Mutex<Vec<CapturedRequest>>>,
    client_closed: Arc<Notify>,
) {
    let mut scripts = scripts.into_iter().peekable();
    while let Ok((mut connection, _)) = listener.accept().await {
        let request = read_request(&mut connection)
            .await
            .expect("readable HTTP request");
        requests.lock().expect("requests lock").push(request);

        let script = if scripts.len() > 1 {
            scripts.next().expect("a script")
        } else {
            scripts.peek().expect("a script").clone()
        };
        tokio::spawn(answer(connection, script, Arc::clone(&client_closed)));
    }
}

async fn read_request(connection: &mut TcpStream) -> io::Result<CapturedRequest> {
    let mut bytes = Vec::new();
    let head_length = loop {
        if let Some(position) = bytes.windows(4).position(|window| window == b"\r\n\r\n") {
            break position + 4;
        }
        read_more(connection, &mut bytes).await?;
    };

    let headers = parse_headers(&String::from_utf8_lossy(&bytes[..head_length]));
    let body_length: usize = headers
        .get("content-length")
        .map_or(Ok(0), |length| length.parse())
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    while bytes.len() < head_length + body_length {
        read_more(connection, &mut bytes).await?;
    }

    let body = serde_json::from_slice(&bytes[head_length..])?;
    Ok(CapturedRequest { headers, body })
}

async fn read_more(connection: &mut TcpStream, bytes: &mut Vec<u8>) -> io::Result<()> {
    let mut buffer = [0; 4096];
    let length = connection.read(&mut buffer).await?;
    if length == 0 {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    bytes.extend_from_slice(&buffer[..length]);
    Ok(())
}

fn parse_headers(head: &str) -> HashMap<String, String> {
    head.lines()
        .skip(1)
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_owned()))
        .collect()
}

async fn answer(
    mut connection: TcpStream,
    script: Script,
    client_closed: Arc<Notify>,
) -> io::Result<()> {
    // No Content-Length: the client reads the body until the connection closes.
    let mut head = Some(format!(
        "HTTP/1.1 {} \r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n",
        script.status
    ));

    for step in script.steps {
        match step {
            Step::Send(bytes) => {
                if let Some(head) = head.take() {
                    connection.write_all(head.as_bytes()).await?;
                }
                connection.write_all(&bytes).await?;
            }
            Step::Wait(pause) => tokio::time::sleep(pause).await,
            Step::WaitForClientClose => {
                wait_for_close(&mut connection).await;
                client_closed.notify_one();
                return Ok(());
            }
            Step::Reset => {
                // With a zero linger time, dropping the connection sends a reset instead of a close.
                connection.set_zero_linger()?;
                return Ok(());
            }
        }
    }

    if let Some(head) = head {
        connection.write_all(head.as_bytes()).await?;
    }
    connection.shutdown().await
}

/// Reads until the client closes the connection (end of stream or a reset).
async fn wait_for_close(connection: &mut TcpStream) {
    let mut buffer = [0; 4096];
    while let Ok(length) = connection.read(&mut buffer).await {
        if length == 0 {
            return;
        }
    }
}
