// SPDX-License-Identifier: AGPL-3.0-only
//! What travels in streams and packages: WebSocket and gRPC messages, learned API schemas, threat
//! feeds, and signed virtual patches.

use std::io::{Read, Write};
use std::net::TcpStream;

use openssl::pkey::PKey;

use crate::certificates::{Authority, Client};
use crate::harness::{Upstream, Waf, connect, eventually, exchange};
use crate::smuggling::RawHttp2;

const RULES: &str = "rules:
- {id: traversal-001, name: x, detector: path_traversal, mode: block, score: 5}
- {id: sqli-001, name: y, detector: sql_injection, mode: block, score: 5}";
const ATTACK: &str = "1' UNION SELECT password FROM users--";

fn status(response: &str) -> &str {
    response.split(' ').nth(1).unwrap_or_default()
}

fn post_json(waf: &Waf, target: &str, body: &str) -> String {
    let request = format!(
        "POST {target} HTTP/1.1\r\nHost: shop.test\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    exchange(connect(waf.proxy), request.as_bytes())
}

/// A text message as browsers send it, masked.
fn frame(text: &str) -> Vec<u8> {
    let mask = [1, 2, 3, 4];
    let mut frame = vec![0x81, 0x80 | u8::try_from(text.len()).unwrap()];
    frame.extend(mask);
    let content = text.bytes().zip(mask.iter().cycle());
    frame.extend(content.map(|(byte, key)| byte ^ key));
    frame
}

fn open_websocket(waf: &Waf) -> TcpStream {
    let mut stream = connect(waf.proxy);
    let request = "GET /ws HTTP/1.1\r\nHost: shop.test\r\nConnection: Upgrade\r\n\
                   Upgrade: websocket\r\nSec-WebSocket-Version: 13\r\n\
                   Sec-WebSocket-Extensions: permessage-deflate\r\n\
                   Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n";
    stream.write_all(request.as_bytes()).unwrap();
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte).unwrap();
        head.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&head).into_owned();
    assert!(head.starts_with("HTTP/1.1 101"), "{head}");
    stream
}

#[test]
fn attacks_in_websocket_messages_do_not_pass() {
    let waf = Waf::launch(|setup| {
        format!(
            "apps:\n- {{name: shop, domains: [shop.test], upstreams: ['{}'], mode: block, \
             websocket: true, api: {{websocket: {{max_message_bytes: 100}}}}}}\n{RULES}",
            setup.upstream
        )
    });
    // The upstream sends everything back, so what comes back is what passed.
    let echo = |message: &str| {
        let mut stream = open_websocket(&waf);
        let mut answer = vec![0; frame("hello").len()];
        stream.write_all(&frame("hello")).unwrap();
        stream.read_exact(&mut answer).unwrap();
        assert_eq!(answer, frame("hello"));
        stream.write_all(&frame(message)).unwrap();
        let mut answer = vec![0; frame(message).len()];
        stream.read_exact(&mut answer).is_ok()
    };
    assert!(echo("the price of 2 shirts"));
    assert!(!echo(ATTACK));
    assert!(!echo(&"a".repeat(110)));
    let received = waf.upstream_received().concat().to_lowercase();
    // Compressed messages could not be read, so they are not offered.
    assert!(!received.contains("permessage-deflate"), "{received}");
    let events = || {
        waf.ask(&["events", "list"])
            .to_string()
            .contains("sqli-001")
    };
    assert!(eventually(events));
}

/// One length-delimited field of a protobuf message.
fn field(number: u8, content: &[u8]) -> Vec<u8> {
    let mut field = vec![number << 3 | 2, u8::try_from(content.len()).unwrap()];
    field.extend_from_slice(content);
    field
}

#[test]
fn grpc_calls_and_messages_are_inspected() {
    let authority = Authority::new();
    // `protoc --descriptor_set_out` for: package shop; service Orders { rpc Add ... }
    let method = field(2, &field(1, b"Add"));
    let service = field(6, &[field(1, b"Orders"), method].concat());
    let file = field(1, &[field(2, b"shop"), service].concat());
    let waf = Waf::launch(|setup| {
        let (certificate, key) = authority.issue(&setup.directory, "shop", &["shop.test"]);
        let descriptor = setup.directory.join("shop.pb");
        std::fs::write(&descriptor, &file).unwrap();
        format!(
            "apps:\n- {{name: shop, domains: [shop.test], upstreams: ['{}'], mode: block, \
             threshold: 5, api: {{grpc: {{descriptor: '{}', mode: block}}}}, \
             tls: {{certificate: '{}', key: '{}'}}}}\n{RULES}",
            setup.upstream,
            descriptor.display(),
            certificate.display(),
            key.display()
        )
    });
    let call = |path: &str, text: &str| {
        let client = Client {
            http2: true,
            ..Client::default()
        };
        let stream = authority.connect(waf.tls, "shop.test", client).unwrap();
        let message = field(1, text.as_bytes());
        let mut body = vec![0, 0, 0, 0, u8::try_from(message.len()).unwrap()];
        body.extend(message);
        let headers = [
            (":method", "POST"),
            (":scheme", "https"),
            (":path", path),
            (":authority", "shop.test"),
            ("content-type", "application/grpc"),
        ];
        RawHttp2(stream).request(&headers, std::str::from_utf8(&body).unwrap())
    };
    assert!(call("/shop.Orders/Add", "two shirts"), "{}", waf.logs());
    assert!(!call("/shop.Orders/Add", ATTACK));
    assert!(!call("/shop.Orders/DeleteAll", "two shirts"));
    let received = waf.upstream_received().concat();
    assert!(received.contains("two shirts"), "{received}");
    assert!(!received.contains("UNION"), "{received}");
    assert!(!received.contains("DeleteAll"), "{received}");
}

#[test]
fn a_learned_schema_is_approved_and_then_enforced() {
    let waf = Waf::launch(|setup| {
        format!(
            "apps:\n- {{name: shop, domains: [shop.test], upstreams: ['{}'], mode: block, \
             threshold: 5, api: {{schema: {{learn: true}}}}}}\n{RULES}",
            setup.upstream
        )
    });
    for number in 1..4 {
        let order = format!("{{\"item\":{number},\"note\":\"blue\"}}");
        assert_eq!(status(&post_json(&waf, "/orders", &order)), "200");
    }
    // Refused requests teach nothing.
    let attack = format!("{{\"item\":\"{ATTACK}\"}}");
    assert_eq!(status(&post_json(&waf, "/hidden", &attack)), "403");
    let show = waf.cli(&["schema", "show", "shop"]);
    let learned = String::from_utf8(show.stdout).unwrap();
    assert!(learned.contains("\"/orders\""), "{learned}");
    assert!(!learned.contains("/hidden"), "{learned}");
    assert!(!learned.contains("blue"), "values were kept: {learned}");
    let saved = waf.ask(&["schema", "approve", "shop"]);
    let path = saved["path"].as_str().unwrap();
    let enforced = format!("schema: {{file: '{path}', mode: detect}}");
    waf.edit_config("schema: {learn: true}", &enforced);
    waf.ask(&["reload"]);
    assert_eq!(status(&waf.get("shop.test", "/unknown", "")), "200");
    waf.edit_config("mode: detect}}", "mode: block}}");
    waf.ask(&["reload"]);
    let order = "{\"item\":7,\"note\":\"red\"}";
    assert_eq!(status(&post_json(&waf, "/orders", order)), "200");
    assert_eq!(status(&waf.get("shop.test", "/unknown", "")), "403");
    let wrong = "{\"item\":\"seven\",\"note\":\"red\"}";
    assert_eq!(status(&post_json(&waf, "/orders", wrong)), "403");
}

#[test]
fn addresses_of_a_threat_feed_are_refused_also_without_it() {
    // Networks of the server itself in a broken feed must not lock everyone out.
    let list = "# known attackers\n203.0.113.9\n127.0.0.0/8\n0.0.0.0/0\n";
    let feed = Upstream::serving(vec![("/list".into(), list.into())]);
    let mut waf = Waf::launch(|setup| {
        format!(
            "apps:\n- {{name: shop, domains: [shop.test], upstreams: ['{}'], mode: block, \
             client_ip: {{trusted_proxies: [127.0.0.0/8]}}}}\n\
             feeds: {{threat: [{{name: bad, url: 'http://{}/list', mode: block}}]}}",
            setup.upstream, feed.address
        )
    });
    let from = |waf: &Waf, address: &str| {
        let header = format!("X-Forwarded-For: {address}\r\n");
        status(&waf.get("shop.test", "/", &header)).to_owned()
    };
    assert!(
        eventually(|| from(&waf, "203.0.113.9") == "403"),
        "{}",
        waf.logs()
    );
    assert_eq!(from(&waf, "203.0.113.10"), "200");
    assert_eq!(from(&waf, "127.0.0.1"), "200");
    let feeds = waf.ask(&["feed", "list"]);
    assert_eq!(feeds["threat"][0]["addresses"], 1, "{feeds}");
    // It is kept for when the feed cannot be reached.
    waf.stop();
    waf.edit_config(&format!("http://{}", feed.address), "http://127.0.0.1:1");
    waf.start_again();
    assert_eq!(from(&waf, "203.0.113.9"), "403");
}

#[test]
fn only_signed_patches_are_offered_and_a_person_applies_them() {
    let key = || {
        let group = openssl::ec::EcGroup::from_curve_name(openssl::nid::Nid::X9_62_PRIME256V1);
        let key = openssl::ec::EcKey::generate(&group.unwrap()).unwrap();
        PKey::from_ec_key(key).unwrap()
    };
    let (ours, other) = (key(), key());
    let package = serde_json::json!({"version": 3, "patches": [{
        "id": "cve-2026-0001", "name": "Old upload script", "mode": "block",
        "when": {"field": "path", "starts_with": "/old-upload"}
    }]});
    let sign = |key: &PKey<openssl::pkey::Private>| {
        let private = key.private_key_to_pem_pkcs8().unwrap();
        rakitra_control::sign_patches(&package.to_string(), &private)
            .unwrap()
            .into_bytes()
    };
    let feed = Upstream::serving(vec![
        ("/ours".into(), sign(&ours)),
        ("/other".into(), sign(&other)),
    ]);
    let mut waf = Waf::launch(|setup| {
        let public = setup.directory.join("patches.pub");
        std::fs::write(&public, ours.public_key_to_pem().unwrap()).unwrap();
        format!(
            "apps:\n- {{name: shop, domains: [shop.test], upstreams: ['{}'], mode: block, \
             threshold: 5}}\nfeeds: {{patches: {{url: 'http://{}/other', public_key: '{}'}}}}",
            setup.upstream,
            feed.address,
            public.display()
        )
    });
    let refused = waf.cli(&["feed", "check"]);
    let error = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(error.contains("signature does not match"), "{error}");

    waf.edit_config("/other", "/ours");
    waf.ask(&["reload"]);
    let request = |waf: &Waf| status(&waf.get("shop.test", "/old-upload.php", "")).to_owned();
    let offered = waf.ask(&["feed", "check"]);
    assert_eq!(offered["patches"][0]["id"], "cve-2026-0001", "{offered}");
    assert_eq!(request(&waf), "200");
    // Without --block it only records.
    waf.ask(&["feed", "apply", "cve-2026-0001"]);
    assert_eq!(request(&waf), "200");
    waf.ask(&["feed", "apply", "cve-2026-0001", "--block"]);
    assert_eq!(request(&waf), "403");
    waf.restart();
    assert_eq!(request(&waf), "403");
    waf.ask(&["feed", "remove", "cve-2026-0001"]);
    assert_eq!(request(&waf), "200");
}
