// SPDX-License-Identifier: AGPL-3.0-only
//! Bodies, limits, access and responses, through the real proxy.

use std::io::{Read, Write};

use crate::harness::{Waf, connect, exchange};

const RULES: &str = "rules:
- {id: sqli, name: SQL injection, detector: sql_injection, mode: block}
- {id: xss, name: XSS, detector: xss, mode: block}
- {id: upload, name: Upload, detector: upload, mode: block}
- {id: leak, name: Error messages, detector: error_leak, mode: block}
- {id: patch-1, name: Virtual patch, mode: block, action: block, when: {all: [
    {field: path, equals: /submit}, {field: 'param:format', regex: '[^a-z]'}]}}";

fn start(settings: &str) -> Waf {
    Waf::launch(|setup| {
        format!(
            "apps:
- {{name: shop, domains: [shop.test], upstreams: ['{}'], mode: block{settings}}}
{RULES}",
            setup.upstream
        )
    })
}

fn post(waf: &Waf, target: &str, headers: &str, body: &[u8]) -> String {
    let mut request = format!(
        "POST {target} HTTP/1.1\r\nHost: shop.test\r\nConnection: close\r\n\
         Content-Length: {}\r\n{headers}\r\n",
        body.len()
    )
    .into_bytes();
    request.extend_from_slice(body);
    exchange(connect(waf.proxy), &request)
}

fn chunked(waf: &Waf, chunks: &[&[u8]]) -> String {
    let mut request = b"POST /send HTTP/1.1\r\nHost: shop.test\r\nConnection: close\r\n\
        Transfer-Encoding: chunked\r\n\r\n"
        .to_vec();
    for chunk in chunks {
        request.extend_from_slice(format!("{:x}\r\n", chunk.len()).as_bytes());
        request.extend_from_slice(chunk);
        request.extend_from_slice(b"\r\n");
    }
    request.extend_from_slice(b"0\r\n\r\n");
    exchange(connect(waf.proxy), &request)
}

#[test]
fn attacks_in_bodies_do_not_reach_the_application() {
    let waf = start("");
    for (headers, body) in [
        ("", &b"name=1' or '1'='1"[..]),
        (
            "Content-Type: application/json\r\n",
            br#"{"a":{"b":["\u003cscript\u003ealert(1)"]}}"#,
        ),
        (
            "Content-Type: multipart/form-data; boundary=X\r\n",
            b"--X\r\nContent-Disposition: form-data; name=\"f\"; filename=\"a.php\"\r\n\r\n\
              x\r\n--X--\r\n",
        ),
    ] {
        let response = post(&waf, "/send", headers, body);
        assert!(response.starts_with("HTTP/1.1 403"), "{response}");
        assert!(response.contains("RKT-"), "{response}");
    }
    assert_eq!(waf.upstream_requests(), 0);
}

#[test]
fn bodies_of_any_size_arrive_unchanged() {
    let waf = start("");
    // Around the sizes at which reading and repeating changes.
    for size in [1, 1000, 65_535, 65_536, 65_537, 131_072, 700_001] {
        let body: Vec<u8> = (0..size)
            .map(|index| b"abcdefghijklmnopqrstuvwxyz0123456789"[index % 36])
            .collect();
        let before = waf.upstream_requests();
        let response = post(&waf, "/send", "Content-Type: text/plain\r\n", &body);
        assert!(response.starts_with("HTTP/1.1 200"), "{size}: {response}");
        let received = &waf.upstream_received()[before];
        let (_, arrived) = received.split_once("\r\n\r\n").unwrap();
        assert!(
            arrived.as_bytes() == body,
            "{size} bytes sent, {} arrived",
            arrived.len()
        );
    }
}

#[test]
fn chunked_bodies_are_inspected_as_a_whole() {
    let waf = start("");
    let response = chunked(&waf, &[b"name=1' un", b"ion sel", b"ect 1,2"]);
    assert!(response.starts_with("HTTP/1.1 403"), "{response}");
    assert!(response.contains("RKT-"), "{response}");
    let received = waf.upstream_received().concat();
    assert!(!received.contains("ect 1,2"), "{received}");

    let long = vec![b'x'; 100_000];
    let response = chunked(&waf, &[b"name=", &long, b"&b=2"]);
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    let received = waf.upstream_received().concat();
    assert_eq!(received.matches('x').count() / 100_000, 1);
    assert!(received.contains("&b=2"), "the end of the body is missing");
}

#[test]
fn clients_may_wait_before_sending_a_body() {
    let waf = start("");
    let mut stream = connect(waf.proxy);
    stream
        .write_all(
            b"POST /send HTTP/1.1\r\nHost: shop.test\r\nConnection: close\r\n\
              Content-Length: 3\r\nExpect: 100-continue\r\n\r\n",
        )
        .unwrap();
    let mut answer = [0; 25];
    stream.read_exact(&mut answer).unwrap();
    assert_eq!(&answer, b"HTTP/1.1 100 Continue\r\n\r\n");
    let response = exchange(stream, b"a=1");
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    assert!(!response.to_lowercase().contains("expect:"), "{response}");
}

#[test]
fn limits_apply_to_every_kind_of_body() {
    let waf = start(", limits: {body_bytes: 1000, parameters: 3, url_bytes: 100}");
    let long = vec![b'x'; 1001];
    let response = post(&waf, "/send", "", &long);
    assert!(response.starts_with("HTTP/1.1 413"), "{response}");
    let response = chunked(&waf, &[&long[..600], &long[600..]]);
    assert!(response.starts_with("HTTP/1.1 413"), "{response}");
    let response = post(&waf, "/send", "", b"a=1&b=2&c=3&d=4");
    assert!(response.starts_with("HTTP/1.1 400"), "{response}");
    let response = waf.get("shop.test", &format!("/{}", "x".repeat(100)), "");
    assert!(response.starts_with("HTTP/1.1 414"), "{response}");
    let received = waf.upstream_received().concat();
    assert!(!received.contains("xxx"), "{received}");
    assert!(post(&waf, "/send", "", &long[..1000]).starts_with("HTTP/1.1 200"));
}

#[test]
fn detect_mode_forwards_what_it_cannot_inspect() {
    let mut waf = Waf::launch(|setup| {
        format!(
            "apps:
- {{name: shop, domains: [shop.test], upstreams: ['{}'], mode: detect, \
   limits: {{body_bytes: 1000}}}}
{RULES}",
            setup.upstream
        )
    });
    let long = vec![b'x'; 200_000];
    assert!(post(&waf, "/send", "", &long).starts_with("HTTP/1.1 200"));
    let response = chunked(&waf, &[&long[..600], &long[600..]]);
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    let received = waf.upstream_received().concat();
    assert_eq!(received.matches('x').count() / 200_000, 2);
    let logs = waf.stop();
    assert_eq!(logs.matches("limit request:body").count(), 2, "{logs}");
}

#[test]
fn endpoints_can_be_relaxed() {
    let waf = start(", endpoints: [{path: /cms/*, methods: [POST], rules: {xss: detect}}]");
    let body = b"text=<script>x</script>";
    assert!(post(&waf, "/cms/save", "", body).starts_with("HTTP/1.1 200"));
    assert!(post(&waf, "/other", "", body).starts_with("HTTP/1.1 403"));
    assert!(post(&waf, "/cms/../other", "", body).starts_with("HTTP/1.1 403"));
    let sql = b"text=1' or '1'='1";
    assert!(post(&waf, "/cms/save", "", sql).starts_with("HTTP/1.1 403"));
}

#[test]
fn virtual_patches_block_one_parameter() {
    let waf = start("");
    assert!(
        waf.get("shop.test", "/submit?format=pdf", "")
            .starts_with("HTTP/1.1 200")
    );
    assert!(
        waf.get("shop.test", "/submit?format=pdf;id", "")
            .starts_with("HTTP/1.1 403")
    );
    assert!(
        waf.get("shop.test", "/other?format=pdf;id", "")
            .starts_with("HTTP/1.1 200")
    );
}

#[test]
fn addresses_can_be_refused() {
    let waf = start(", access: {deny: [127.0.0.0/8]}");
    let response = waf.get("shop.test", "/", "");
    assert!(response.starts_with("HTTP/1.1 403"), "{response}");
    assert_eq!(waf.upstream_requests(), 0);
    waf.edit_config(
        "{deny: [127.0.0.0/8]}",
        "{default: deny, allow: [127.0.0.1]}",
    );
    assert!(waf.cli(&["reload"]).status.success());
    assert!(waf.get("shop.test", "/", "").starts_with("HTTP/1.1 200"));
}

#[test]
fn error_details_do_not_leave_the_application() {
    let mut waf = start("");
    let response = waf.get("shop.test", "/error", "Accept-Encoding: gzip\r\n");
    assert!(!response.contains("Secret"), "{response}");
    let ordinary = waf.get("shop.test", "/", "Accept-Encoding: gzip\r\n");
    assert!(ordinary.contains("upstream=one"), "{ordinary}");
    assert!(
        ordinary
            .to_lowercase()
            .contains("accept-encoding: identity"),
        "{ordinary}"
    );
    let logs = waf.stop();
    assert!(logs.contains("leak response:error"), "{logs}");
}

#[test]
fn values_in_bodies_are_not_logged() {
    let mut waf = start("");
    let body = br#"{"SECRET key <script>":"SECRET' or 1=1--"}"#;
    assert!(post(&waf, "/send", "", body).starts_with("HTTP/1.1 403"));
    let logs = waf.stop();
    assert!(logs.contains("sqli body:?"), "{logs}");
    assert!(!logs.contains("SECRET"), "{logs}");
}
