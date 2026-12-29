//! A tiny S3 server on localhost keeping objects in memory.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use dsot_core::config::{S3BackendConfig, Secret, StorageMode};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

#[derive(Debug, Clone)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
}

#[derive(Debug, Default)]
struct State {
    objects: BTreeMap<String, Vec<u8>>,
    requests: Vec<Request>,
    /// Answer everything with this status.
    broken: Option<u16>,
}

#[derive(Debug, Clone)]
pub struct MockS3 {
    pub endpoint: String,
    state: Arc<Mutex<State>>,
}

impl MockS3 {
    /// Serves one bucket called `music`.
    pub async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let state = Arc::new(Mutex::new(State::default()));
        let shared = state.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(serve(stream, shared.clone()));
            }
        });
        Self { endpoint, state }
    }

    pub fn config(&self) -> S3BackendConfig {
        S3BackendConfig {
            endpoint: Some(self.endpoint.clone()),
            path_style: true,
            mode: StorageMode::Managed,
            access_key_id: Some(Secret::new("test-key-id")),
            secret_access_key: Some(Secret::new("test-secret")),
            ..S3BackendConfig::new("music")
        }
    }

    pub fn put(&self, key: &str, content: &[u8]) {
        let mut state = self.state.lock().unwrap();
        state.objects.insert(key.into(), content.into());
    }

    pub fn keys(&self) -> Vec<String> {
        self.state.lock().unwrap().objects.keys().cloned().collect()
    }

    pub fn object(&self, key: &str) -> Option<Vec<u8>> {
        self.state.lock().unwrap().objects.get(key).cloned()
    }

    pub fn requests(&self) -> Vec<Request> {
        self.state.lock().unwrap().requests.clone()
    }

    pub fn count(&self, method: &str) -> usize {
        self.requests()
            .iter()
            .filter(|r| r.method == method)
            .count()
    }

    pub fn fail_with(&self, status: Option<u16>) {
        self.state.lock().unwrap().broken = status;
    }
}

async fn serve(stream: TcpStream, state: Arc<Mutex<State>>) {
    let mut stream = BufReader::new(stream);
    while let Some(request) = read_request(&mut stream).await {
        let is_head = request.method == "HEAD";
        let (status, body) = respond(&mut state.lock().unwrap(), request);
        let head = format!(
            "HTTP/1.1 {status} Status\r\ncontent-length: {}\r\n\r\n",
            body.len()
        );
        let mut response = head.into_bytes();
        if !is_head {
            response.extend(body);
        }
        if stream.get_mut().write_all(&response).await.is_err() {
            return;
        }
    }
}

async fn read_request(stream: &mut BufReader<TcpStream>) -> Option<Request> {
    let mut line = String::new();
    stream.read_line(&mut line).await.ok()?;
    let mut parts = line.split_whitespace();
    let (method, path) = (parts.next()?.to_string(), parts.next()?.to_string());
    let mut headers = BTreeMap::new();
    loop {
        let mut line = String::new();
        stream.read_line(&mut line).await.ok()?;
        let Some((name, value)) = line.trim_end().split_once(':') else {
            break;
        };
        headers.insert(name.to_lowercase(), value.trim().to_string());
    }
    let length = headers
        .get("content-length")
        .map_or(0, |n| n.parse().unwrap());
    let mut body = vec![0; length];
    stream.read_exact(&mut body).await.ok()?;
    Some(Request {
        method,
        path,
        headers,
        body,
    })
}

fn respond(state: &mut State, request: Request) -> (u16, Vec<u8>) {
    state.requests.push(request.clone());
    if let Some(status) = state.broken {
        let error = "<Error><Code>AccessDenied</Code></Error>";
        return (status, error.into());
    }
    let missing = (404, b"<Error><Code>NoSuchKey</Code></Error>".to_vec());
    let Some(key) = request.path.strip_prefix("/music") else {
        return missing;
    };
    let key = key.trim_start_matches('/');
    match request.method.as_str() {
        "HEAD" if key.is_empty() => (200, Vec::new()),
        "PUT" => {
            state.objects.insert(key.into(), request.body);
            (200, Vec::new())
        }
        "DELETE" => {
            state.objects.remove(key);
            (204, Vec::new())
        }
        _ => state.objects.get(key).map_or(missing, |o| (200, o.clone())),
    }
}
