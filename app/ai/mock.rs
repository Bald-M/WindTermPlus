//! A scripted loopback HTTP service. Tests never contact a real provider.
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    time::Duration,
};

pub(crate) struct Request {
    pub line: String,
    pub api_key: Option<String>,
    pub version: Option<String>,
    pub authorization: Option<String>,
    pub body: String,
}

pub(crate) enum Answer {
    Json(u16, String),
    /// Keep the connection open without a reply.
    Hang,
    Slow(Duration, String),
}

pub(crate) fn content(text: &str) -> String {
    serde_json::json!({"choices":[{"message":{"content": text}}]}).to_string()
}

pub(crate) struct Mock {
    pub url: String,
    pub requests: Arc<Mutex<Vec<Request>>>,
}

fn serve(
    stream: TcpStream,
    log: &Mutex<Vec<Request>>,
    answer: &(dyn Fn(&Request) -> Answer + Send + Sync),
) -> Option<()> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut request = Request {
        line: line.trim().into(),
        authorization: None,
        api_key: None,
        version: None,
        body: String::new(),
    };
    let mut length = 0;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).ok()?;
        let Some((name, value)) = header.trim().split_once(':') else {
            break;
        };
        match name.to_ascii_lowercase().as_str() {
            "content-length" => length = value.trim().parse().ok()?,
            "x-api-key" => request.api_key = Some(value.trim().into()),
            "anthropic-version" => request.version = Some(value.trim().into()),
            "authorization" => request.authorization = Some(value.trim().into()),
            _ => (),
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    request.body = String::from_utf8(body).ok()?;
    let answer = answer(&request);
    log.lock().unwrap().push(request);
    let (status, body) = match answer {
        Answer::Json(status, body) => (status, body),
        Answer::Slow(delay, body) => {
            std::thread::sleep(delay);
            (200, body)
        }
        Answer::Hang => {
            // Returns as soon as the client gives up on the connection.
            let _ = reader.read(&mut [0; 1]);
            return None;
        }
    };
    let mut stream = stream;
    write!(
        stream,
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .ok()
}

impl Mock {
    pub fn start(answer: impl Fn(&Request) -> Answer + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let log = requests.clone();
        let answer = Arc::new(answer);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (log, answer) = (log.clone(), answer.clone());
                std::thread::spawn(move || serve(stream, &log, &*answer));
            }
        });
        Self { url, requests }
    }

    pub fn count(&self) -> usize {
        self.requests.lock().unwrap().len()
    }
}
