use std::io::{self, Read, Write};
use std::net::TcpStream;

use serde::Serialize;

use crate::net::protocol::ClientMsg;

pub struct LineReader {
    buf: Vec<u8>,
}

impl LineReader {
    pub fn new() -> Self {
        Self { buf: Vec::new() }
    }

    pub fn read_line(&mut self, stream: &mut TcpStream) -> io::Result<Option<String>> {
        let mut tmp = [0u8; 4096];
        loop {
            if let Some(pos) = self.buf.iter().position(|&b| b == b'\n') {
                let line = String::from_utf8_lossy(&self.buf[..pos]).trim().to_string();
                self.buf.drain(..=pos);
                return Ok(Some(line));
            }
            match stream.read(&mut tmp) {
                Ok(0) => {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "connection closed",
                    ))
                }
                Ok(n) => self.buf.extend_from_slice(&tmp[..n]),
                Err(ref e)
                    if e.kind() == io::ErrorKind::WouldBlock || e.kind() == io::ErrorKind::TimedOut =>
                {
                    return Ok(None)
                }
                Err(e) => return Err(e),
            }
        }
    }
}

pub fn is_timeout(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
    )
}

pub fn write_msg<T: Serialize>(stream: &mut TcpStream, msg: &T) -> io::Result<()> {
    let mut json = serde_json::to_string(msg)?;
    json.push('\n');
    stream.write_all(json.as_bytes())?;
    stream.flush()
}

pub fn parse_client_msg(line: &str) -> Result<ClientMsg, serde_json::Error> {
    serde_json::from_str(line)
}