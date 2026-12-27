// SPDX-License-Identifier: AGPL-3.0-only
//! Plugins, limits that several servers count together, and suggestions by a model.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::Path;

use crate::harness::{Waf, eventually, free_addresses};

const PLUGIN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/plugins/marker.wat"
);

#[test]
fn a_plugin_refuses_what_it_recognises() {
    assert!(Path::new(PLUGIN).exists());
    let waf = Waf::launch(|setup| {
        format!(
            "apps:
- {{name: shop, domains: [shop.test], upstreams: ['{}'], mode: block}}
plugins: [{{name: penanda, file: '{PLUGIN}', mode: block, action: block}}]",
            setup.upstream
        )
    });
    let ordinary = waf.get("shop.test", "/products", "");
    assert!(ordinary.starts_with("HTTP/1.1 200"), "{ordinary}");
    for (target, headers) in [
        ("/rakitra-test-plugin", ""),
        ("/", "X-Test: rakitra-test-plugin\r\n"),
    ] {
        let response = waf.get("shop.test", target, headers);
        assert!(response.starts_with("HTTP/1.1 403"), "{response}");
    }
}

fn limited(redis: &str, name: &str) -> Waf {
    Waf::launch(|setup| {
        let file = setup.directory.join("redis");
        std::fs::write(&file, redis).unwrap();
        format!(
            "apps:
- name: shop
  domains: [shop.test]
  upstreams: ['{}']
  mode: block
  rate_limits: [{{name: {name}, requests: 4, seconds: 60, mode: block}}]
shared_limits: {{redis_file: '{}'}}",
            setup.upstream,
            file.display()
        )
    })
}

fn statuses(servers: &[&Waf], count: usize) -> Vec<String> {
    (0..count)
        .map(|n| {
            let response = servers[n % servers.len()].get("shop.test", "/", "");
            response.split(' ').nth(1).unwrap_or_default().to_owned()
        })
        .collect()
}

#[test]
fn a_limit_still_counts_when_the_shared_store_is_gone() {
    let [gone] = free_addresses();
    let waf = limited(&format!("redis://{gone}"), "no-redis");
    assert_eq!(
        statuses(&[&waf], 6),
        ["200", "200", "200", "200", "429", "429"]
    );
}

/// `RAKITRA_WAF_TEST_REDIS=redis://:password@127.0.0.1:6379 cargo test -p rakitra-waf -- --ignored`
#[test]
#[ignore = "needs a Redis or Valkey server"]
fn two_servers_count_one_limit_together() {
    let redis = std::env::var("RAKITRA_WAF_TEST_REDIS").unwrap();
    let name = format!("bersama-{}", std::process::id());
    let (first, second) = (limited(&redis, &name), limited(&redis, &name));
    assert_eq!(
        statuses(&[&first, &second], 6),
        ["200", "200", "200", "200", "429", "429"]
    );
}

/// Answers every request like a chat completions server that proposes one rule.
fn model() -> std::net::SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = BufReader::new(stream.unwrap());
            let mut length = 0;
            let mut line = String::new();
            while stream.read_line(&mut line).unwrap_or(0) > 2 {
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
                line.clear();
            }
            stream.read_exact(&mut vec![0; length]).unwrap();
            let rules = serde_json::json!({ "rules": [{
                "name": "Close secret files", "reason": "test", "match": "all",
                "conditions": [{ "field": "path", "operator": "starts_with",
                                 "value": "/secret", "ignore_case": true }]
            }]});
            let body = serde_json::json!({
                "choices": [{ "message": { "content": rules.to_string() } }]
            })
            .to_string();
            let _ = write!(
                stream.get_mut(),
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    address
}

#[test]
fn a_suggestion_is_tried_and_waits_for_approval() {
    let model = model();
    let waf = Waf::launch(|setup| {
        format!(
            "apps:
- {{name: shop, domains: [shop.test], upstreams: ['{}'], mode: block}}
rules: [{{id: traversal-001, name: x, detector: path_traversal, mode: block}}]
ai: {{enabled: true, provider: local, model: tiruan, endpoint: 'http://{model}/v1/chat/completions'}}",
            setup.upstream
        )
    });
    for n in 0..40 {
        waf.get("shop.test", &format!("/products/{n}"), "");
    }
    waf.get("shop.test", "/secret/key", "");
    let mut last = None;
    let recorded = eventually(|| {
        let output = waf.cli(&["suggest", "ask", "--json"]);
        let answer: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap_or_default();
        let examined = answer["items"][0]["replay"]["examined"].as_u64();
        last = Some(output);
        examined >= Some(41)
    });
    assert!(recorded, "{last:?}");
    let waiting = waf.ask(&["suggest", "list"]);
    let item = &waiting["items"][0];
    assert_eq!(item["passed"], true, "{waiting}");
    assert_eq!(item["rule"]["mode"], "detect", "{waiting}");
    // Nothing is in use before someone approves it.
    let id = item["rule"]["id"].as_str().unwrap().to_owned();
    assert!(!waf.ask(&["rule", "list"]).to_string().contains(&id));
    let number = item["id"].to_string();
    let output = waf.cli(&["suggest", "approve", &number]);
    assert!(output.status.success(), "{output:?}");
    assert!(waf.ask(&["rule", "list"]).to_string().contains(&id));
    let response = waf.get("shop.test", "/secret/key", "");
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
}

/// The acceptance criterion of M7: a database on another server that is down stops nothing.
#[test]
fn traffic_is_inspected_while_the_database_is_down() {
    let [gone] = free_addresses();
    let waf = Waf::launch(|setup| {
        let file = setup.directory.join("postgres");
        std::fs::write(&file, format!("postgres://u:p@{gone}/waf")).unwrap();
        format!(
            "apps:
- {{name: shop, domains: [shop.test], upstreams: ['{}'], mode: block}}
storage: {{path: '{}', postgres_file: '{}'}}
{}",
            setup.upstream,
            setup.directory.join("data/waf.db").display(),
            file.display(),
            crate::harness::TRAVERSAL_RULE
        )
    });
    let ordinary = waf.get("shop.test", "/products", "");
    assert!(ordinary.starts_with("HTTP/1.1 200"), "{ordinary}");
    let attack = waf.get("shop.test", "/a/../../etc/passwd", "");
    assert!(attack.starts_with("HTTP/1.1 403"), "{attack}");
}
