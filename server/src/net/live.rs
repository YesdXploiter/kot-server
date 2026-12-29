//! Websocket: text messages both ways, for as long as the connection lives.

use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::Duration;

use ring::digest::{SHA1_FOR_LEGACY_USE_ONLY, digest};

const MAGIC: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"; // the standard says to sign the handshake with it
const MESSAGE_MOST: usize = 65536;

// Frame kinds
const TEXT: u8 = 1;
const CLOSE: u8 = 8;
const PING: u8 = 9;
const PONG: u8 = 10;

fn base64(bytes: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    bytes.chunks(3).flat_map(|three| {
        let bits = (0..3).fold(0u32, |bits, n| bits << 8 | u32::from(three.get(n).copied().unwrap_or(0)));
        (0..4).map(move |n| if n > three.len() { '=' } else { SIGNS[(bits >> (18 - 6 * n) & 63) as usize] as char })
    }).collect()
}

/// The reply to the browser's key.
pub fn sign(key: &str) -> String {
    base64(digest(&SHA1_FOR_LEGACY_USE_ONLY, format!("{key}{MAGIC}").as_bytes()).as_ref())
}

fn write(mut stream: &TcpStream, kind: u8, body: &[u8]) -> io::Result<()> {
    let mut frame = vec![0x80 | kind];
    match body.len() {
        size @ ..126 => frame.push(size as u8),
        size @ ..65536 => frame.extend([&[126], &(size as u16).to_be_bytes()[..]].concat()),
        size => frame.extend([&[127], &(size as u64).to_be_bytes()[..]].concat()),
    }
    frame.extend(body);
    stream.write_all(&frame)
}

fn read(mut stream: &TcpStream) -> io::Result<(u8, Vec<u8>)> {
    let bad = |text: &str| io::Error::new(io::ErrorKind::InvalidData, text.to_owned());
    let mut take = |size: usize| {
        let mut bytes = vec![0; size];
        stream.read_exact(&mut bytes).map(|()| bytes)
    };
    let head = take(2)?;
    if head[0] & 0x80 == 0 || head[1] & 0x80 == 0 {
        return Err(bad("the message is split or has no mask"));
    }
    let size = match head[1] & 127 {
        126 => take(2)?.iter().fold(0, |size, byte| size << 8 | usize::from(*byte)),
        127 => return Err(bad("the message is too big")),
        size => usize::from(size),
    };
    if size > MESSAGE_MOST {
        return Err(bad("the message is too big"));
    }
    let mask = take(4)?;
    let body = take(size)?.iter().zip(mask.iter().cycle()).map(|(byte, mask)| byte ^ mask).collect();
    Ok((head[0] & 15, body))
}

pub struct Socket {
    stream: TcpStream,
    heard: Receiver<String>,
}

impl Socket {
    /// The connection after the handshake. A separate thread listens to it.
    pub fn open(stream: TcpStream) -> io::Result<Socket> {
        stream.set_read_timeout(None)?;
        let (ear, (tell, heard)) = (stream.try_clone()?, channel());
        thread::spawn(move || {
            while let Ok((kind, body)) = read(&ear) {
                let going = match kind {
                    TEXT => String::from_utf8(body).is_ok_and(|text| tell.send(text).is_ok()),
                    PING => write(&ear, PONG, &body).is_ok(),
                    kind => kind != CLOSE,
                };
                if !going {
                    break;
                }
            }
        });
        Ok(Socket { stream, heard })
    }

    /// Waits for a message no longer than `wait`. An error means the page was closed on the other side.
    pub fn hear(&self, wait: Duration) -> io::Result<Option<String>> {
        match self.heard.recv_timeout(wait) {
            Ok(text) => Ok(Some(text)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(io::ErrorKind::ConnectionAborted.into()),
        }
    }

    pub fn say(&self, text: &str) -> io::Result<()> {
        write(&self.stream, TEXT, text.as_bytes())
    }
}

impl Drop for Socket {
    fn drop(&mut self) {
        let _ = self.stream.shutdown(Shutdown::Both);
    }
}
