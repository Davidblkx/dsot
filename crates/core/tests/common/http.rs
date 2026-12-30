//! A web server on localhost whose answers are chosen by a function.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use serde_json::Value;

#[derive(Debug, Clone)]
pub struct Request {
    /// Path and query, decoded.
    pub target: String,
    /// Lines like `name: value` with a lowercase name.
    pub headers: Vec<String>,
    pub body: String,
}

pub struct Response {
    status: u16,
    headers: &'static str,
    body: String,
}

impl Response {
    pub fn json(body: &Value) -> Self {
        Self::status(200, body)
    }

    pub fn status(status: u16, body: &Value) -> Self {
        Self {
            status,
            headers: "",
            body: body.to_string(),
        }
    }

    /// Lines ending with `\r\n`.
    pub fn with_headers(self, headers: &'static str) -> Self {
        Self { headers, ..self }
    }
}

pub struct MockHttp {
    pub url: String,
    requests: Arc<Mutex<Vec<Request>>>,
}

impl MockHttp {
    /// `answer` gets each request and the number of those before it.
    pub fn start(answer: impl Fn(&Request, usize) -> Response + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let log = requests.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let Some(request) = read(&stream) else {
                    continue;
                };
                let count = log.lock().unwrap().len();
                log.lock().unwrap().push(request.clone());
                let Response {
                    status,
                    headers,
                    body,
                } = answer(&request, count);
                // The client may hang up at any time.
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} Status\r\nconnection: close\r\n{headers}\
                     content-length: {}\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        Self { url, requests }
    }

    pub fn requests(&self) -> Vec<Request> {
        self.requests.lock().unwrap().clone()
    }

    pub fn targets(&self) -> Vec<String> {
        self.requests().into_iter().map(|r| r.target).collect()
    }
}

fn read(stream: &TcpStream) -> Option<Request> {
    let mut reader = BufReader::new(stream);
    let mut lines = reader.by_ref().lines().map_while(Result::ok);
    let first = lines.next()?;
    let target = decode(first.split(' ').nth(1)?);
    let headers = lines.take_while(|line| !line.is_empty()).map(|line| {
        let (name, value) = line.split_once(':').unwrap_or((&line, ""));
        format!("{}: {}", name.to_lowercase(), value.trim())
    });
    let headers: Vec<String> = headers.collect();
    // Closing the connection with something unread would reset it.
    let length = headers
        .iter()
        .find_map(|line| line.strip_prefix("content-length: "));
    let mut body = vec![0; length.map_or(0, |length| length.parse().unwrap())];
    reader.read_exact(&mut body).ok()?;
    Some(Request {
        target,
        headers,
        body: String::from_utf8(body).unwrap(),
    })
}

fn decode(target: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = target.bytes();
    while let Some(byte) = rest.next() {
        bytes.push(match byte {
            b'+' => b' ',
            b'%' => {
                let hex = [rest.next().unwrap(), rest.next().unwrap()];
                u8::from_str_radix(std::str::from_utf8(&hex).unwrap(), 16).unwrap()
            }
            other => other,
        });
    }
    String::from_utf8(bytes).unwrap()
}
