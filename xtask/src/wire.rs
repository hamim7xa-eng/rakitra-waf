// SPDX-License-Identifier: AGPL-3.0-only
//! Measurements through a running proxy: a client for raw requests, and an application behind it.

use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result};

const TIMEOUT: Duration = Duration::from_secs(10);

/// Sends one request on a connection of its own. Returns the status, or `None` when the
/// connection ended without a response.
pub fn send(address: &str, request: &[u8]) -> Result<Option<u16>> {
    let mut stream =
        TcpStream::connect(address).with_context(|| format!("cannot connect to {address}"))?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    // The proxy may answer and close before it has read everything.
    let _ = stream.write_all(request);
    let mut start = [0u8; 12];
    if stream.read_exact(&mut start).is_err() {
        return Ok(None);
    }
    Ok(std::str::from_utf8(&start[9..])
        .ok()
        .and_then(|status| status.parse().ok()))
}

/// An application that answers 200 to everything, after it has read the whole request.
pub fn upstream(address: &str) -> Result<()> {
    let listener =
        TcpListener::bind(address).with_context(|| format!("cannot listen on {address}"))?;
    for stream in listener.incoming() {
        let mut stream = stream?;
        thread::spawn(move || {
            let _ = answer(&mut stream);
        });
    }
    Ok(())
}

fn answer(stream: &mut TcpStream) -> std::io::Result<()> {
    stream.set_read_timeout(Some(TIMEOUT))?;
    let mut received = Vec::new();
    let mut buffer = [0u8; 16 * 1024];
    while !is_complete(&received) {
        let count = stream.read(&mut buffer)?;
        if count == 0 {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        received.extend_from_slice(&buffer[..count]);
    }
    stream.write_all(
        b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 3\r\nConnection: close\r\n\r\nok\n",
    )
}

fn is_complete(received: &[u8]) -> bool {
    let Some(end) = received.windows(4).position(|bytes| bytes == b"\r\n\r\n") else {
        return false;
    };
    let head = String::from_utf8_lossy(&received[..end]).to_ascii_lowercase();
    let body = &received[end + 4..];
    if head.contains("\r\ntransfer-encoding:") {
        return body.ends_with(b"0\r\n\r\n");
    }
    let length = head
        .split("\r\n")
        .find_map(|line| line.strip_prefix("content-length:"))
        .and_then(|length| length.trim().parse().ok())
        .unwrap_or(0);
    body.len() >= length
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_when_a_request_is_complete() {
        assert!(is_complete(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n"));
        assert!(!is_complete(b"GET / HTTP/1.1\r\nHost: x\r\n"));
        let post = b"POST / HTTP/1.1\r\nContent-Length: 3\r\n\r\nabc";
        assert!(is_complete(post));
        assert!(!is_complete(&post[..post.len() - 1]));
        let chunked = b"POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n1\r\na\r\n0\r\n\r\n";
        assert!(is_complete(chunked));
        assert!(!is_complete(&chunked[..chunked.len() - 5]));
    }
}
