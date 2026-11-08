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
};

#[derive(Clone)]
pub enum Step {
    Send(Vec<u8>),
    Wait(Duration),
}

/// The response to every request: a status line, then the steps, then the connection closes.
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
}

impl FakeOpenAiServer {
    pub async fn start(script: Script) -> io::Result<Self> {
        // Port 0 lets the system pick a free port, so tests can run in parallel.
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let base_url = format!("http://{}", listener.local_addr()?);
        let requests = Arc::new(Mutex::new(Vec::new()));

        tokio::spawn(serve(listener, script, Arc::clone(&requests)));

        Ok(Self { base_url, requests })
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn single_request(&self) -> CapturedRequest {
        let mut requests = self.requests.lock().expect("requests lock");
        assert_eq!(requests.len(), 1, "expected exactly one request");
        requests.remove(0)
    }
}

/// Splits `bytes` into pieces of `size` bytes with `pause` between them.
pub fn in_pieces(bytes: &[u8], size: usize, pause: Duration) -> Vec<Step> {
    bytes
        .chunks(size)
        .flat_map(|piece| [Step::Send(piece.to_vec()), Step::Wait(pause)])
        .collect()
}

async fn serve(listener: TcpListener, script: Script, requests: Arc<Mutex<Vec<CapturedRequest>>>) {
    while let Ok((mut connection, _)) = listener.accept().await {
        let request = read_request(&mut connection)
            .await
            .expect("readable HTTP request");
        requests.lock().expect("requests lock").push(request);

        tokio::spawn(answer(connection, script.clone()));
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

async fn answer(mut connection: TcpStream, script: Script) -> io::Result<()> {
    // No Content-Length: the client reads the body until the connection closes.
    let head = format!(
        "HTTP/1.1 {} \r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n",
        script.status
    );
    connection.write_all(head.as_bytes()).await?;

    for step in script.steps {
        match step {
            Step::Send(bytes) => connection.write_all(&bytes).await?,
            Step::Wait(pause) => tokio::time::sleep(pause).await,
        }
    }

    connection.shutdown().await
}
