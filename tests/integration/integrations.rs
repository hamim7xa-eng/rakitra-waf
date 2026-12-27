// SPDX-License-Identifier: AGPL-3.0-only
//! Metrics, notifications and syslog, against receivers on this computer (OP-09, OP-10, OP-12).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use openssl::ssl::{SslAcceptor, SslFiletype, SslMethod};
use serde_json::Value;

use crate::certificates::Authority;
use crate::harness::{TRAVERSAL_RULE, Waf, connect, eventually, exchange, free_addresses};

const ATTACK: &str = "/search?q=../../../etc/passwd&token=top-secret";

fn start(more: &str) -> Waf {
    Waf::launch(|setup| {
        format!(
            "apps: [{{name: shop, domains: [shop.test], upstreams: ['{}'], mode: block}}]\n\
             {TRAVERSAL_RULE}\n{more}",
            setup.upstream
        )
    })
}

/// Answers everything the same way, and remembers what was sent.
struct Receiver {
    address: SocketAddr,
    /// The first line of each request, and its body.
    received: Arc<Mutex<Vec<(String, Value)>>>,
    answer: Arc<Mutex<&'static str>>,
}

impl Receiver {
    fn start(answer: &'static str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let received = Arc::<Mutex<Vec<_>>>::default();
        let answer = Arc::new(Mutex::new(answer));
        let (record, say) = (received.clone(), answer.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = BufReader::new(stream.unwrap());
                let mut head = Vec::new();
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    if stream.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    if let Some(value) = line.to_lowercase().strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap();
                    }
                    head.push(line);
                }
                if head.is_empty() {
                    continue;
                }
                let mut body = vec![0; length];
                stream.read_exact(&mut body).unwrap();
                let body = serde_json::from_slice(&body).unwrap();
                let first = head[0].trim().to_owned();
                record.lock().unwrap().push((first, body));
                let answer = *say.lock().unwrap();
                let _ = stream.get_mut().write_all(answer.as_bytes());
            }
        });
        Self {
            address,
            received,
            answer,
        }
    }

    fn received(&self) -> Vec<(String, Value)> {
        self.received.lock().unwrap().clone()
    }
}

const FINE: &str = "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n";

/// The messages that a syslog server gets over one connection.
fn read_messages(stream: impl Read + Send + 'static) -> Arc<Mutex<Vec<String>>> {
    let messages = Arc::<Mutex<Vec<_>>>::default();
    let found = messages.clone();
    std::thread::spawn(move || {
        let mut stream = BufReader::new(stream);
        loop {
            let mut length = Vec::new();
            if stream.read_until(b' ', &mut length).unwrap_or(0) == 0 {
                return;
            }
            let length = String::from_utf8(length).unwrap();
            let mut message = vec![0; length.trim().parse().unwrap()];
            stream.read_exact(&mut message).unwrap();
            let message = String::from_utf8(message).unwrap();
            found.lock().unwrap().push(message);
        }
    });
    messages
}

fn body(message: &str) -> Value {
    serde_json::from_str(message.split_once(" - ").unwrap().1).unwrap()
}

fn scrape(address: SocketAddr, headers: &str) -> String {
    let request = format!("GET /metrics HTTP/1.1\r\nHost: x\r\n{headers}\r\n");
    TcpStream::connect(address).map_or(String::new(), |stream| exchange(stream, request.as_bytes()))
}

#[test]
fn prometheus_reads_the_metrics() {
    let waf = start("");
    let [address] = free_addresses();
    let listen = address.to_string();
    waf.get("shop.test", "/", "");
    waf.get("shop.test", ATTACK, "");
    // Works at once, without a restart.
    let set = waf.ask(&["metrics", "set", "--listen", &listen, "--yes"]);
    assert_eq!(set["plan"]["applied"], true, "{set}");
    let mut text = String::new();
    let counted = eventually(|| {
        text = scrape(address, "");
        text.contains("rakitra_waf_requests_total{app=\"shop\",result=\"blocked\"} 1\n")
    });
    assert!(counted, "{text} {}", waf.logs());
    for line in [
        "rakitra_waf_requests_total{app=\"shop\",result=\"passed\"} 1",
        "rakitra_waf_rule_matches_total{app=\"shop\",rule=\"traversal-001\"} 1",
        "rakitra_waf_request_duration_seconds_count{app=\"shop\"} 2",
        "rakitra_waf_storage_available 1",
        "# TYPE rakitra_waf_inspection_duration_seconds histogram",
    ] {
        assert!(text.contains(line), "no {line} in {text}");
    }
    assert!(text.contains("rakitra_waf_upstream_healthy{app=\"shop\",upstream="));
    // The same through the management socket.
    let output = waf.cli(&["metrics", "show"]);
    let shown = String::from_utf8(output.stdout).unwrap();
    assert!(shown.contains("rakitra_waf_rule_matches_total"), "{shown}");

    let new = waf.ask(&["metrics", "set", "--token", "new", "--yes"]);
    let token = new["token"].as_str().unwrap();
    let mut answer = String::new();
    let guarded = eventually(|| {
        answer = scrape(address, "");
        answer.contains(" 401 ")
    });
    assert!(guarded, "{answer}");
    let right = scrape(address, &format!("Authorization: Bearer {token}\r\n"));
    assert!(right.contains(" 200 OK") && right.contains("rakitra_waf_build_info"));
    let wrong = scrape(address, &format!("Authorization: Bearer {token}x\r\n"));
    assert!(wrong.contains(" 401 ") && !wrong.contains("rakitra_waf"));
    // The token is only in its own file.
    let history = waf.ask(&["config", "history"]);
    let version = history[0]["id"].as_i64().unwrap().to_string();
    let everywhere = format!(
        "{} {} {}",
        waf.ask(&["config", "show", &version]),
        waf.ask(&["metrics", "status"]),
        waf.logs()
    );
    assert!(!everywhere.contains(token), "{everywhere}");

    waf.ask(&["metrics", "off", "--yes"]);
    assert!(eventually(|| TcpStream::connect(address).is_err()));
}

#[test]
fn metrics_are_not_opened_to_others_by_accident() {
    let waf = start("");
    let [address] = free_addresses();
    let listen = format!("0.0.0.0:{}", address.port());
    let refused = |arguments: &[&str], reason: &str| {
        let output =
            waf.cli(&[&["metrics", "set", "--listen", &listen, "--yes"], arguments].concat());
        let error = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(
            !output.status.success() && error.contains(reason),
            "{error}"
        );
    };
    refused(&[], "metrics.token_file");
    refused(&["--token", "new"], "--accept-loosening");
    // A port that is in use is noticed before anything changes.
    let taken = waf.panel.to_string();
    let output = waf.cli(&["metrics", "set", "--listen", &taken, "--yes"]);
    assert!(!output.status.success());
    let folder = waf.path("data/secrets");
    let left = std::fs::read_dir(folder).map_or(0, Iterator::count);
    assert_eq!(left, 0);
}

#[test]
fn people_are_told_about_blocked_requests_and_upstreams() {
    let receiver = Receiver::start(FINE);
    let [down] = free_addresses();
    let waf = Waf::launch(|setup| {
        let url = format!("http://{}/in/secret-webhook\n", receiver.address);
        std::fs::write(setup.directory.join("webhook"), url).unwrap();
        format!(
            "apps:
- {{name: shop, domains: [shop.test], upstreams: ['{}'], mode: block}}
- name: down
  domains: [down.test]
  upstreams: ['{down}']
  health_check: {{interval_seconds: 1, timeout_seconds: 1, failures: 1}}
{TRAVERSAL_RULE}
notifications: {{webhook: {{url_file: '{}'}}, every_block: true}}",
            setup.upstream,
            setup.directory.join("webhook").display()
        )
    });
    waf.get("shop.test", ATTACK, "");
    let mut found = Vec::new();
    let told = eventually(|| {
        found = receiver.received();
        let text = format!("{found:?}");
        text.contains("Blocked in shop") && text.contains("of down is down")
    });
    assert!(told, "{found:?} {}", waf.logs());
    let text = format!("{found:?}");
    assert!(text.contains("POST /in/secret-webhook HTTP/1.1"));
    assert!(text.contains("/search from 127.0.0.1"), "{text}");
    assert!(!text.contains("top-secret") && !text.contains("etc/passwd"));
    assert_eq!(found[0].1["source"], "rakitra-waf");
    assert_eq!(found[0].1["test"], false);

    let alerts = waf.ask(&["notification", "list"]);
    let kinds: Vec<_> = alerts.as_array().unwrap().iter().collect();
    assert!(
        kinds.iter().any(|alert| alert["kind"] == "upstream"),
        "{alerts}"
    );
    let status = waf.ask(&["notification", "status"]);
    let webhook = &status["webhook"];
    let server = format!("http://{}", receiver.address);
    assert_eq!(webhook["server"], server, "{status}");
    assert!(webhook["status"]["last_sent"].is_i64(), "{status}");
    assert!(!format!("{status} {}", waf.logs()).contains("secret-webhook"));
}

#[test]
fn channels_are_set_and_tried() {
    let api = Receiver::start(
        "HTTP/1.1 400 Bad Request\r\nContent-Length: 52\r\n\r\n\
         {\"ok\":false,\"description\":\"chat 123:ABC not found\"}  ",
    );
    let waf = start("");
    std::fs::write(waf.path("token"), "123:ABC\n").unwrap();
    let token = waf.path("token");
    let token = token.to_str().unwrap();
    let telegram = ["notification", "telegram", "--chat", "-100", "--yes"];
    // There is no token yet.
    let output = waf.cli(&telegram);
    let error = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(error.contains("Telegram bot token"), "{error}");
    waf.ask(&[&telegram[..], &["--token-file", token]].concat());
    // Uses a server of its own, as people with a Bot API server do. Nothing leaves this computer.
    let api_address = format!("chat_id: \"-100\"\n    api: http://{}", api.address);
    waf.edit_config("chat_id: \"-100\"", &api_address);
    assert!(waf.cli(&["reload"]).status.success());

    let output = waf.cli(&["notification", "test", "telegram"]);
    let error = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(!output.status.success(), "{output:?}");
    assert!(
        error.contains("HTTP 400") && error.contains("not found"),
        "{error}"
    );
    assert!(!error.contains("123:ABC"), "{error}");
    *api.answer.lock().unwrap() = FINE;
    waf.ask(&["notification", "test", "telegram"]);
    let received = api.received();
    assert_eq!(received[1].0, "POST /bot123:ABC/sendMessage HTTP/1.1");
    assert_eq!(received[1].1["chat_id"], "-100");

    // Another chat with the same token, and other moments.
    waf.ask(&["notification", "telegram", "--chat", "-200", "--yes"]);
    let when = ["--every-block", "true", "--upstreams", "false"];
    waf.ask(&[&["notification", "when", "--yes"], &when[..]].concat());
    let status = waf.ask(&["notification", "status"]);
    assert_eq!(status["telegram"]["chat_id"], "-200", "{status}");
    assert_eq!(status["every_block"], true);
    assert_eq!(status["upstreams"], false);
    waf.ask(&["notification", "test", "telegram"]);
    assert_eq!(api.received()[2].1["chat_id"], "-200");

    waf.ask(&["notification", "off", "telegram", "--yes"]);
    let output = waf.cli(&["notification", "test", "telegram"]);
    let error = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(error.contains("not set up"), "{error}");
    let audit = waf.ask(&["audit"]).to_string();
    assert!(audit.contains("notifications.change") && audit.contains("integrations.test"));
    assert!(!format!("{audit}{}", waf.logs()).contains("123:ABC"));
}

#[test]
fn events_and_the_audit_log_reach_a_siem_over_tls() {
    let [address] = free_addresses();
    let waf = start("");
    let authority = Authority::new();
    let ca = authority.write(&waf.path(""));
    let (certificate, key) = authority.issue(&waf.path(""), "siem", &["localhost"]);
    let mut acceptor = SslAcceptor::mozilla_intermediate_v5(SslMethod::tls_server()).unwrap();
    acceptor.set_certificate_chain_file(&certificate).unwrap();
    acceptor
        .set_private_key_file(&key, SslFiletype::PEM)
        .unwrap();
    let acceptor = acceptor.build();

    let target = format!("localhost:{}", address.port());
    let ca = ca.to_str().unwrap();
    waf.ask(&["syslog", "set", &target, "--ca", ca, "--yes"]);
    // Nobody listens yet. Visitors do not notice, and nothing is lost.
    assert!(waf.get("shop.test", ATTACK, "").contains(" 403 "));
    let mut status = Value::Null;
    let waiting = eventually(|| {
        status = waf.ask(&["syslog", "status"]);
        status["status"]["waiting"].as_u64() >= Some(2) && status["status"]["error"].is_string()
    });
    assert!(waiting, "{status}");

    let listener = TcpListener::bind(address).unwrap();
    let stream = acceptor.accept(listener.accept().unwrap().0).unwrap();
    let messages = read_messages(stream);
    let mut found = Vec::new();
    let complete = eventually(|| {
        found = messages.lock().unwrap().clone();
        let text = found.join("\n");
        text.contains("\"type\":\"event\"") && text.contains("syslog.change")
    });
    assert!(complete, "{found:?} {}", waf.logs());
    let event = found
        .iter()
        .find(|text| text.contains(" event - "))
        .unwrap();
    assert!(event.starts_with("<132>1 20"), "{event}");
    let event = body(event);
    assert_eq!(event["action"], "blocked");
    assert_eq!(event["path"], "/search");
    assert_eq!(event["rules"][0]["id"], "traversal-001");
    assert!(!format!("{found:?}").contains("top-secret"));
    let sent = eventually(|| waf.ask(&["syslog", "status"])["status"]["waiting"] == 0);
    assert!(sent);

    // The test has a connection of its own.
    let trying = std::thread::spawn(move || {
        let stream = acceptor.accept(listener.accept().unwrap().0).unwrap();
        read_messages(stream)
    });
    waf.ask(&["syslog", "test"]);
    let messages = trying.join().unwrap();
    assert!(eventually(|| messages
        .lock()
        .unwrap()
        .join("")
        .contains(" test - ")));
}

#[test]
fn an_unknown_syslog_server_gets_nothing() {
    let waf = start("");
    let authority = Authority::new();
    let (certificate, key) = authority.issue(&waf.path(""), "siem", &["localhost"]);
    let mut acceptor = SslAcceptor::mozilla_intermediate_v5(SslMethod::tls_server()).unwrap();
    acceptor.set_certificate_chain_file(&certificate).unwrap();
    acceptor
        .set_private_key_file(&key, SslFiletype::PEM)
        .unwrap();
    let acceptor = acceptor.build();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let target = format!("localhost:{}", listener.local_addr().unwrap().port());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            assert!(acceptor.accept(stream.unwrap()).is_err());
        }
    });
    waf.ask(&["syslog", "set", &target, "--yes"]);
    let output = waf.cli(&["syslog", "test"]);
    let error = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(
        error.contains("the server certificate was rejected"),
        "{error}"
    );
}

#[test]
fn syslog_reconnects_and_works_without_a_database() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let waf = Waf::launch(|setup| {
        // A folder cannot be opened as a database.
        std::fs::create_dir(setup.directory.join("db")).unwrap();
        format!(
            "storage: {{path: '{}'}}
apps: [{{name: shop, domains: [shop.test], upstreams: ['{}'], mode: block}}]
{TRAVERSAL_RULE}
syslog: {{address: '{address}', protocol: tcp, format: cef}}",
            setup.directory.join("db").display(),
            setup.upstream
        )
    });
    drop(listener.accept().unwrap());
    // The server went away, and is back.
    let messages = read_messages(listener.accept().unwrap().0);
    waf.get("shop.test", ATTACK, "");
    let mut text = String::new();
    let arrived = eventually(|| {
        text = messages.lock().unwrap().join("\n");
        text.contains("|traversal-001|blocked|7|")
    });
    assert!(arrived, "{text} {}", waf.logs());
    assert!(text.contains(" src=127.0.0.1 "), "{text}");
}

#[test]
fn syslog_over_udp() {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    let address = socket.local_addr().unwrap();
    let waf = start(&format!("syslog: {{address: '{address}', protocol: udp}}"));
    waf.get("shop.test", ATTACK, "");
    let mut bytes = [0; 4096];
    let length = socket.recv(&mut bytes).unwrap();
    let message = String::from_utf8_lossy(&bytes[..length]).into_owned();
    // One message for each datagram, without its length.
    assert!(message.starts_with("<132>1 "), "{message}");
    assert_eq!(body(&message)["app"], "shop");
}

#[test]
fn slow_scrapers_do_not_block_others() {
    let [address] = free_addresses();
    let waf = start(&format!("metrics: {{listen: '{address}'}}"));
    assert!(eventually(|| scrape(address, "").contains(" 200 ")));
    let _silent: Vec<_> = (0..8).map(|_| connect(address)).collect();
    assert!(scrape(address, "").contains(" 200 "));
    // The proxy does not depend on it either.
    assert!(waf.get("shop.test", "/", "").contains(" 200 "));
}
