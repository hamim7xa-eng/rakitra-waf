// SPDX-License-Identifier: AGPL-3.0-only
//! Milestone M6 without a network: rule sets, protocol limits and schemas, through the same
//! policy the proxy uses.

use rakitra_engine::{Action, Client, Request};
use rakitra_rules::{Config, Snapshot};

fn blocked(extra: &str, path: &str, query: Option<&str>, kind: &str, body: &str) -> bool {
    let yaml = format!("version: 1\nproxy: {{ listen: [\"127.0.0.1:8080\"] }}\n{extra}");
    let config = Config::parse(&yaml).expect("configuration");
    let snapshot = Snapshot::compile(&config).expect("compiles");
    let headers = [("host", &b"a.test"[..]), ("content-type", kind.as_bytes())];
    let request = Request {
        method: if body.is_empty() { "GET" } else { "POST" },
        path: path.as_bytes(),
        query: query.map(str::as_bytes),
        headers: &headers,
        body: body.as_bytes(),
        body_too_large: false,
        client: Client::default(),
    };
    let verdict = snapshot.apps[0].policy.evaluate(&request).expect("verdict");
    verdict.action == Action::Block
}

const APP: &str = "apps:
  - name: a
    domains: [a.test]
    upstreams: [{ address: \"127.0.0.1:9000\" }]
    mode: block
    threshold: 5
";

#[test]
fn graphql_depth_is_limited() {
    let app = format!("{APP}    api: {{ graphql: {{ max_depth: 2, mode: block }} }}\n");
    let json = "application/json";
    assert!(!blocked(
        &app,
        "/graphql",
        None,
        json,
        r#"{"query":"{ a { b } }"}"#
    ));
    assert!(blocked(
        &app,
        "/graphql",
        None,
        json,
        r#"{"query":"{ a { b { c } } }"}"#
    ));
    let cycle = r#"{"query":"query { ...f } fragment f on Q { ...f }"}"#;
    assert!(blocked(&app, "/graphql", None, json, cycle));
    // The query in the address of a POST counts as well.
    let deep = "query=%7Ba%7Bb%7Bc%7D%7D%7D";
    assert!(blocked(&app, "/graphql", Some(deep), json, "{}"));
    let shallow = "query=%7Ba%7D";
    assert!(!blocked(&app, "/graphql", Some(shallow), json, "{}"));
}

#[test]
fn graphql_page_sizes_count_however_they_are_given() {
    let app = format!("{APP}    api: {{ graphql: {{ max_complexity: 50, mode: block }} }}\n");
    let refused = |body: &str| blocked(&app, "/graphql", None, "application/json", body);
    let query = "query($n: Int) { a(first: $n) { b c } }";
    assert!(!refused(&format!(
        r#"{{"query":"{query}","variables":{{"n":2}}}}"#
    )));
    assert!(refused(&format!(
        r#"{{"query":"{query}","variables":{{"n":500}}}}"#
    )));
    assert!(refused(
        r#"{"query":"query($n: Int = 500) { a(first: $n) { b c } }"}"#
    ));
}

#[test]
fn seclang_rules_block_and_report_what_is_not_supported() {
    let folder = std::env::temp_dir().join(format!("rakitra-seclang-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    let file = folder.join("rules.conf");
    std::fs::write(
        &file,
        "SecRule ARGS:q \"@contains attack\" \"id:100,phase:2,deny,t:lowercase\"\n\
         SecRule ARGS \"@inspectFile x\" \"id:101,phase:2,deny\"\n",
    )
    .expect("rules");
    let extra = format!(
        "rule_sets: [{{ id: imported, path: \"{}\", mode: block }}]\n{APP}",
        file.display()
    );
    let kind = "text/plain";
    assert!(blocked(&extra, "/", Some("q=ATTACK"), kind, ""));
    assert!(!blocked(&extra, "/", Some("q=fine"), kind, ""));
    let config = Config::parse(&format!(
        "version: 1\nproxy: {{ listen: [\"127.0.0.1:8080\"] }}\n{extra}"
    ))
    .expect("configuration");
    let (rules, notes) = rakitra_rules::rule_set_notes(&config.rule_sets[0]).expect("set");
    assert_eq!((rules, notes.len()), (1, 1));
    std::fs::remove_dir_all(folder).ok();
}
