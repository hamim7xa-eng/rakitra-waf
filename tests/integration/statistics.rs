// SPDX-License-Identifier: AGPL-3.0-only
//! Numbers over time, and what happens right now (OP-11).

use std::io::Read;
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::harness::{TRAVERSAL_RULE, Waf, eventually};

const ATTACK: &str = "/search?q=../../../etc/passwd";

fn start() -> Waf {
    Waf::launch(|setup| {
        format!(
            "apps:
- {{name: shop, domains: [shop.test], upstreams: ['{0}'], mode: block}}
- {{name: blog, domains: [blog.test], upstreams: ['{0}'], mode: 'off'}}
{TRAVERSAL_RULE}",
            setup.upstream
        )
    })
}

/// Waits until this many requests were counted.
fn counted(waf: &Waf, arguments: &[&str], requests: u64) -> Value {
    let mut found = Value::Null;
    let written = eventually(|| {
        found = waf.ask(&[&["stats"], arguments].concat());
        found["totals"]["requests"] == requests
    });
    assert!(written, "{found} {}", waf.logs());
    found
}

#[test]
fn every_request_is_counted_and_the_numbers_stay() {
    let mut waf = start();
    for _ in 0..3 {
        waf.get("shop.test", "/", "");
        // Also without protection.
        waf.get("blog.test", ATTACK, "");
    }
    assert!(waf.get("shop.test", ATTACK, "").contains(" 403 "));
    let all = counted(&waf, &[], 7);
    assert_eq!(all["totals"]["blocked"], 1);
    assert_eq!(all["totals"]["client_errors"], 0);
    assert_eq!(all["previous"], Value::Null);
    assert_eq!(all["categories"][0]["name"], "path_traversal");
    assert_eq!(all["paths"][0]["path"], "/search");
    let latency = |of: &str| all["totals"][of]["p99"].as_f64().unwrap();
    assert!(latency("inspection") > 0.0);
    assert!(latency("total") > latency("inspection"));
    let points = all["series"].as_array().unwrap();
    let sum: u64 = points
        .iter()
        .filter_map(|point| point["requests"].as_u64())
        .sum();
    assert_eq!(sum, 7);

    waf.restart();
    let one = counted(&waf, &["--app", "shop", "--since", "30d"], 4);
    assert_eq!(one["apps"].as_array().unwrap().len(), 1);
    let apps = waf.ask(&["app", "list"]);
    let shop = apps
        .as_array()
        .unwrap()
        .iter()
        .find(|app| app["name"] == "shop");
    assert_eq!(shop.unwrap()["blocked"], 1);

    let events = waf.ask(&["events", "list", "--category", "path_traversal"]);
    assert_eq!(events.as_array().unwrap().len(), 1);
    let events = waf.ask(&["events", "list", "--category", "xss"]);
    assert_eq!(events.as_array().unwrap().len(), 0);
    let text = waf.cli(&["stats"]);
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(text.contains("Attack categories"), "{text}");
}

#[test]
fn live_numbers_do_not_keep_the_server_from_stopping() {
    let mut waf = start();
    let mut stream = UnixStream::connect(waf.socket()).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    std::io::Write::write_all(
        &mut stream,
        b"GET /api/v1/statistics/live?app=shop HTTP/1.1\r\nHost: localhost\r\n\r\n",
    )
    .unwrap();
    let mut text = String::new();
    let mut read = |until: &str| {
        let mut part = [0; 4096];
        while !text.contains(until) {
            let length = stream.read(&mut part).unwrap();
            assert!(length > 0, "{text}");
            text.push_str(std::str::from_utf8(&part[..length]).unwrap());
        }
    };
    read("text/event-stream");
    read("\"requests\":0");
    waf.get("blog.test", "/", "");
    waf.get("shop.test", ATTACK, "");
    read("\"requests\":1,\"blocked\":1");
    let begin = Instant::now();
    waf.stop();
    // Pingora itself waits for one second, and then for its runtimes.
    assert!(
        begin.elapsed() < Duration::from_secs(9),
        "{:?}",
        begin.elapsed()
    );
    let mut rest = Vec::new();
    stream.read_to_end(&mut rest).unwrap();
}

fn api(waf: &Waf, path: &str) -> Value {
    let mut stream = UnixStream::connect(waf.socket()).unwrap();
    let request = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    std::io::Write::write_all(&mut stream, request.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    let (_, body) = answer.split_once("\r\n\r\n").unwrap();
    serde_json::from_str(body).unwrap()
}

#[test]
fn visitors_are_counted_by_what_they_send() {
    let waf = start();
    waf.get(
        "shop.test",
        "/products?token=secret",
        "User-Agent: curl/8.9\r\nReferer: https://news.test/a?b=c\r\n",
    );
    assert!(waf.get("shop.test", ATTACK, "").contains(" 403 "));
    let mut found = Value::Null;
    // They are written every 10 seconds.
    let written = eventually(|| {
        found = api(&waf, "/api/v1/statistics/audience?app=shop");
        found["statuses"]
            .as_array()
            .is_some_and(|all| all.len() == 2)
    });
    assert!(written, "{found} {}", waf.logs());
    assert_eq!(found["addresses"], 1);
    assert_eq!(found["attackers"], 1);
    assert_eq!(found["country_database"], false);
    assert_eq!(found["pages"][0]["path"], "/products");
    assert_eq!(found["referrers"][0]["name"], "news.test");
    assert!(found["browsers"].to_string().contains("curl"), "{found}");
    assert!(!found.to_string().contains("secret"), "{found}");
}
