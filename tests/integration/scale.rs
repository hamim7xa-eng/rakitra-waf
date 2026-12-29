// SPDX-License-Identifier: AGPL-3.0-only
//! Plugins, and limits that several servers count together.

use std::path::Path;

use crate::harness::{Waf, free_addresses};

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
