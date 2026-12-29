//! A small HTTP server for the balancer and the panel: one request per connection, then it is closed or becomes a websocket.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::time::Duration;

use super::each;
use super::live::{self, Socket};

const BODY_MOST: usize = 1 << 20; // the biggest thing is a news picture
const LINE_MOST: u64 = 16384;
const TIMEOUT: Duration = Duration::from_secs(10);
const AT_ONCE: usize = 64; // connections

pub struct Request {
    pub method: String,
    pub path: String,
    pub query: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// The server address they came to it by.
    pub address: SocketAddr,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
    }
}

/// A picture: JPEG or PNG.
pub fn picture(body: Option<Vec<u8>>) -> Reply {
    match body {
        Some(body) => Reply::Page { code: 200, kind: if body.starts_with(&JPEG) { "image/jpeg" } else { "image/png" }, body },
        None => Reply::Page { code: 404, kind: "text/plain", body: vec![] },
    }
}
pub const JPEG: [u8; 3] = [0xff, 0xd8, 0xff];
pub const PNG: [u8; 4] = [0x89, b'P', b'N', b'G'];

pub enum Reply {
    Page { code: u16, kind: &'static str, body: Vec<u8> },
    /// From here on we talk over websocket.
    Live(Box<dyn FnOnce(Socket) + Send>),
}

fn read(stream: &TcpStream) -> io::Result<Request> {
    let bad = |text: &str| io::Error::new(io::ErrorKind::InvalidData, text.to_owned());
    let mut input = BufReader::new(stream.take(LINE_MOST + BODY_MOST as u64));
    let mut line = String::new();
    input.read_line(&mut line)?;
    let mut words = line.split_whitespace();
    let (Some(method), Some(target)) = (words.next(), words.next()) else { return Err(bad("not HTTP")) };
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let (method, path, query) = (method.to_owned(), path.to_owned(), query.to_owned());
    let mut headers = vec![];
    loop {
        line.clear();
        if input.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((key, value)) = line.split_once(':') {
            headers.push((key.trim().to_owned(), value.trim().to_owned()));
        }
    }
    let mut request = Request { method, path, query, headers, body: vec![], address: stream.local_addr()? };
    let size = request.header("Content-Length").and_then(|size| size.parse().ok()).unwrap_or(0);
    if size > BODY_MOST {
        return Err(bad("the request is too big"));
    }
    request.body.resize(size, 0);
    input.read_exact(&mut request.body)?;
    Ok(request)
}

fn write(mut stream: &TcpStream, code: u16, kind: &str, body: &[u8]) -> io::Result<()> {
    let name = match code {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        _ => "Not Found",
    };
    let head = format!("HTTP/1.1 {} {name}\r\nContent-Type: {}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
                        X-Frame-Options: DENY\r\nConnection: close\r\n\r\n", code, kind, body.len());
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)
}

fn respond(mut stream: TcpStream, answer: &impl Fn(&Request) -> Reply) -> io::Result<()> {
    let request = read(&stream)?;
    match (answer(&request), request.header("Sec-WebSocket-Key")) {
        (Reply::Page { code, kind, body }, _) => write(&stream, code, kind, &body),
        (Reply::Live(talk), Some(key)) => {
            let head = "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ";
            stream.write_all(format!("{head}{}\r\n\r\n", live::sign(key)).as_bytes())?;
            talk(Socket::open(stream)?);
            Ok(())
        }
        (Reply::Live(_), None) => write(&stream, 400, "text/plain", "A web socket answers here".as_bytes()),
    }
}

/// Answers requests while the server is alive.
pub fn serve(listener: TcpListener, answer: impl Fn(&Request) -> Reply + Send + Sync + 'static) {
    each(listener, AT_ONCE, move |stream| {
        let _ = stream.set_read_timeout(Some(TIMEOUT));
        let _ = stream.set_write_timeout(Some(TIMEOUT));
        let _ = respond(stream, &answer);
    });
}
