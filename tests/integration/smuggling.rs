// SPDX-License-Identifier: AGPL-3.0-only
//! Request smuggling: whatever a client sends, a request hidden in it must not reach the
//! application, and ambiguous requests are refused.

use std::io::{Read, Write};

use openssl::ssl::SslStream;

use crate::certificates::{Authority, Client};
use crate::harness::{Waf, connect, exchange};

const HIDDEN: &str = "GET /smuggled HTTP/1.1\r\nHost: shop.test\r\n\r\n";

fn assert_nothing_smuggled(waf: &Waf, case: &str, response: &str) {
    let received = waf.upstream_received().concat();
    assert!(
        !received.contains("smuggled"),
        "{case}: upstream received {received:?}"
    );
    assert!(!response.contains("/smuggled"), "{case}: {response}");
}

#[test]
fn ambiguous_http1_requests_are_refused() {
    let waf = Waf::start("block");
    let headers = [
        // CL.TE and TE.CL
        "Content-Length: 4\r\nTransfer-Encoding:\r\n chunked",
        // TE.TE
        "Transfer-Encoding: chunked\r\nTransfer-Encoding: identity",
        "Transfer-Encoding: identity\r\nTransfer-Encoding: chunked",
        "Transfer-Encoding: chunked, identity",
        "Transfer-Encoding: identity, chunked",
        "Transfer-Encoding: xchunked",
        "Transfer-Encoding: \"chunked\"",
        "Transfer-Encoding : chunked",
        "Transfer-Encoding: \x0bchunked",
        "Transfer_Encoding: chunked",
        // Content-Length
        "Content-Length: 4\r\nContent-Length: 0",
        "Content-Length: 0\r\nContent-Length: 0",
        "Content-Length: 0, 0",
        "Content-Length: +0",
        "Content-Length: -1",
        "Content-Length: 0x0",
        "Content-Length:",
        "Content-Length: 99999999999999999999999999",
        "Content_Length: 4",
        // Malformed headers
        "X: a\0b",
        "X: a\rTransfer-Encoding: chunked",
        "NoColon",
    ];
    for case in headers {
        let request =
            format!("POST /a HTTP/1.1\r\nHost: shop.test\r\n{case}\r\n\r\n0\r\n\r\n{HIDDEN}");
        let response = exchange(connect(waf.proxy), request.as_bytes());
        assert!(response.starts_with("HTTP/1.1 400"), "{case:?}: {response}");
        assert_nothing_smuggled(&waf, case, &response);
    }
    for case in [
        "POST /a HTTP/1.0\r\nHost: shop.test\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n",
        "GET http://other.test/a HTTP/1.1\r\nHost: shop.test\r\n\r\n",
        "GET /a HTTP/1.1\r\n\r\n",
    ] {
        let response = exchange(connect(waf.proxy), format!("{case}{HIDDEN}").as_bytes());
        assert!(response.starts_with("HTTP/1.1 400"), "{case:?}: {response}");
        assert_nothing_smuggled(&waf, case, &response);
    }
    assert_eq!(waf.upstream_requests(), 0);
}

/// Pingora repairs these before Rakitra WAF sees them: `Transfer-Encoding` wins, as RFC 9112
/// requires, and the connection is closed. The application must get one unambiguous request.
#[test]
fn conflicting_lengths_are_resolved_before_forwarding() {
    for headers in [
        "Content-Length: 4\r\nTransfer-Encoding: chunked",
        "Transfer-Encoding: chunked\r\nContent-Length: 4",
    ] {
        let waf = Waf::start("block");
        let request =
            format!("POST /a HTTP/1.1\r\nHost: shop.test\r\n{headers}\r\n\r\n0\r\n\r\n{HIDDEN}");
        let response = exchange(connect(waf.proxy), request.as_bytes());
        assert_nothing_smuggled(&waf, headers, &response);
        assert_eq!(response.matches("HTTP/1.1 200 OK").count(), 1, "{response}");
        let received = waf.upstream_received();
        assert_eq!(received.len(), 1, "{received:?}");
        assert!(
            !received[0].to_lowercase().contains("content-length"),
            "{received:?}"
        );
    }
}

#[test]
fn spaces_in_the_path_are_encoded() {
    let waf = Waf::start("block");
    let request = b"GET /a b HTTP/1.1\r\nHost: shop.test\r\nConnection: close\r\n\r\n";
    exchange(connect(waf.proxy), request);
    let received = waf.upstream_received().concat();
    assert!(
        received.starts_with("GET /a%20b HTTP/1.1\r\n"),
        "{received}"
    );
}

/// Here the headers are fine, so the request may already be on its way when the body turns out
/// to be broken.
#[test]
fn broken_chunks_do_not_hide_requests() {
    let waf = Waf::start("block");
    for case in [
        "zz\r\n",
        "-1\r\n",
        "0x5\r\nhello\r\n",
        "ffffffffffffffffff\r\n",
        "5\r\nhelloXX",
    ] {
        let request = format!(
            "POST /a HTTP/1.1\r\nHost: shop.test\r\nTransfer-Encoding: chunked\r\n\r\n{case}{HIDDEN}"
        );
        let response = exchange(connect(waf.proxy), request.as_bytes());
        assert!(!response.contains(" 200 OK"), "{case:?}: {response}");
        assert_nothing_smuggled(&waf, case, &response);
    }
}

#[test]
fn a_correct_body_arrives_as_body() {
    let waf = Waf::start("block");
    for (headers, body) in [
        ("Content-Length: 5", "halo!"),
        ("Transfer-Encoding: chunked", "5;x=y\r\nhalo!\r\n0\r\n\r\n"),
    ] {
        let request = format!(
            "POST /a HTTP/1.1\r\nHost: shop.test\r\nConnection: close\r\n{headers}\r\n\r\n{body}"
        );
        let response = exchange(connect(waf.proxy), request.as_bytes());
        assert!(
            response.starts_with("HTTP/1.1 200"),
            "{headers}: {response}"
        );
    }
    let received = waf.upstream_received();
    assert_eq!(received.len(), 2);
    assert!(
        received.iter().all(|request| request.contains("halo!")),
        "{received:?}"
    );
}

/// Just enough HTTP/2 to send what a well-behaved client library refuses to send.
pub struct RawHttp2(pub SslStream<std::net::TcpStream>);

impl RawHttp2 {
    fn send(&mut self, kind: u8, flags: u8, stream: u32, payload: &[u8]) {
        let length = u32::try_from(payload.len()).unwrap().to_be_bytes();
        let mut frame = vec![length[1], length[2], length[3], kind, flags];
        frame.extend_from_slice(&stream.to_be_bytes());
        frame.extend_from_slice(payload);
        // The server may have closed the connection already.
        let _ = self.0.write_all(&frame);
    }

    /// Sends one request and returns whether it was answered with status 200.
    pub fn request(&mut self, headers: &[(&str, &str)], body: &str) -> bool {
        const DATA: u8 = 0;
        const HEADERS: u8 = 1;
        const RST_STREAM: u8 = 3;
        const SETTINGS: u8 = 4;
        const GOAWAY: u8 = 7;
        const END_STREAM: u8 = 1;
        const END_HEADERS: u8 = 4;
        /// Entry 8 of the HPACK static table: `:status: 200`.
        const STATUS_200: u8 = 0x88;

        let mut block = Vec::new();
        for (name, value) in headers {
            // Literal header field without indexing and without Huffman coding.
            block.push(0);
            for text in [name, value] {
                block.push(u8::try_from(text.len()).unwrap());
                block.extend_from_slice(text.as_bytes());
            }
        }
        self.0
            .write_all(b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n")
            .unwrap();
        self.send(SETTINGS, 0, 0, &[]);
        self.send(HEADERS, END_HEADERS, 1, &block);
        self.send(DATA, END_STREAM, 1, body.as_bytes());
        loop {
            let mut head = [0; 9];
            if self.0.read_exact(&mut head).is_err() {
                return false;
            }
            let length = u32::from_be_bytes([0, head[0], head[1], head[2]]);
            let mut payload = vec![0; usize::try_from(length).unwrap()];
            self.0.read_exact(&mut payload).unwrap();
            match head[3] {
                HEADERS => return payload.first() == Some(&STATUS_200),
                RST_STREAM | GOAWAY => return false,
                _ => {}
            }
        }
    }
}

#[test]
fn http2_requests_cannot_smuggle_http1_requests() {
    let authority = Authority::new();
    let waf = Waf::launch(|setup| {
        let (certificate, key) = authority.issue(&setup.directory, "shop", &["shop.test"]);
        format!(
            "apps: [{{name: shop, domains: [shop.test], upstreams: ['{}'], \
             tls: {{certificate: '{}', key: '{}'}}}}]",
            setup.upstream,
            certificate.display(),
            key.display()
        )
    });
    let send = |extra: &[(&str, &str)], path: &str, body: &str| {
        let client = Client {
            http2: true,
            ..Client::default()
        };
        let stream = authority.connect(waf.tls, "shop.test", client).unwrap();
        assert_eq!(stream.ssl().selected_alpn_protocol(), Some(&b"h2"[..]));
        let mut headers = vec![
            (":method", "POST"),
            (":scheme", "https"),
            (":path", path),
            (":authority", "shop.test"),
        ];
        headers.extend_from_slice(extra);
        RawHttp2(stream).request(&headers, body)
    };

    assert!(
        send(&[], "/a", "halo!"),
        "an ordinary request failed: {}",
        waf.logs()
    );
    assert!(waf.upstream_received().concat().contains("halo!"));

    let hidden_value = format!("a\r\n\r\n{HIDDEN}");
    let hidden_path = format!("/a HTTP/1.1\r\nHost: shop.test\r\n\r\n{HIDDEN}");
    let chunked = format!("0\r\n\r\n{HIDDEN}");
    for (extra, path, body) in [
        // H2.CL
        (&[("content-length", "0")][..], "/a", HIDDEN),
        (
            &[("content-length", "3"), ("content-length", "0")],
            "/a",
            HIDDEN,
        ),
        // H2.TE
        (&[("transfer-encoding", "chunked")], "/a", &chunked),
        (
            &[
                ("connection", "transfer-encoding"),
                ("transfer-encoding", "chunked"),
            ],
            "/a",
            &chunked,
        ),
        // Line breaks inside names and values
        (&[("x", &hidden_value)], "/a", ""),
        (&[("x: a\r\ntransfer-encoding", "chunked")], "/a", &chunked),
        (&[], &hidden_path, ""),
        (&[("host", "other.test")], "/a", HIDDEN),
    ] {
        let answered = send(extra, path, body);
        assert!(!answered, "accepted {extra:?} {path:?}");
        assert_nothing_smuggled(&waf, &format!("{extra:?} {path:?}"), "");
    }
}
