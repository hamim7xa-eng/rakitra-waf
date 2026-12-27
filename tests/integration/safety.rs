// SPDX-License-Identifier: AGPL-3.0-only
//! What makes blocking safe: recordings, replay, history and exceptions.

use serde_json::Value;

use crate::harness::{Setup, TRAVERSAL_RULE, Waf, connect, eventually, exchange};

const ATTACK: &str = "/search?q=../../../etc/passwd";

fn configuration(setup: &Setup, mode: &str) -> String {
    format!(
        "apps: [{{name: shop, domains: [shop.test], upstreams: ['{}'], mode: {mode}}}]
{TRAVERSAL_RULE}",
        setup.upstream
    )
}

fn start(mode: &str) -> Waf {
    Waf::launch(|setup| configuration(setup, mode))
}

fn is_blocked(waf: &Waf, target: &str) -> bool {
    let response = waf.get("shop.test", target, "");
    let status = &response[..12];
    assert!(
        ["HTTP/1.1 200", "HTTP/1.1 403"].contains(&status),
        "{response}"
    );
    status.ends_with("403")
}

/// Waits until this many events were written.
fn events(waf: &Waf, count: usize) -> Vec<Value> {
    let mut found = Vec::new();
    let written = eventually(|| {
        found = waf.ask(&["events", "list"]).as_array().unwrap().clone();
        found.len() >= count
    });
    assert!(written, "{found:?} {}", waf.logs());
    assert_eq!(found.len(), count);
    found
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}

#[test]
fn a_change_is_tried_applied_and_rolled_back_without_restart() {
    let waf = start("detect");
    assert!(!is_blocked(&waf, "/products?id=7"));
    assert!(!is_blocked(&waf, ATTACK));
    let event = &events(&waf, 1)[0];
    assert_eq!(event["action"], "flagged");

    let original = std::fs::read_to_string(waf.config()).unwrap();
    let draft = waf.path("draft.yaml");
    std::fs::write(&draft, original.replace("mode: detect", "mode: block")).unwrap();
    let draft = draft.to_str().unwrap();

    // Replay shows the difference, and the application receives nothing.
    let received = waf.upstream_requests();
    let ready = eventually(|| waf.ask(&["replay", draft])["examined"] == 2);
    assert!(ready, "{}", waf.logs());
    let replay = waf.ask(&["replay", draft]);
    assert_eq!(replay["newly_blocked"], 1, "{replay}");
    assert_eq!(replay["same"], 1, "{replay}");
    assert_eq!(replay["samples"][0]["event"], event["id"]);
    assert_eq!(waf.ask(&["replay", "--enforce"])["newly_blocked"], 1);
    assert_eq!(waf.upstream_requests(), received);

    // Nobody agreed yet.
    let refused = waf.cli(&["config", "apply", draft]);
    assert!(!refused.status.success());
    assert!(
        String::from_utf8_lossy(&refused.stderr).contains("+apps"),
        "{refused:?}"
    );
    assert!(waf.ask(&["config", "apply", draft, "--dry-run"])["applied"] == false);
    assert!(!is_blocked(&waf, ATTACK));

    let applied = waf.ask(&[
        "config",
        "apply",
        draft,
        "--yes",
        "--note",
        "start blocking",
    ]);
    assert_eq!(applied["version"], 2, "{applied}");
    assert!(is_blocked(&waf, ATTACK));

    // Going back protects less, so agreeing to a change is not enough.
    let refused = waf.cli(&["config", "rollback", "1", "--yes"]);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("--accept-loosening"));
    assert!(is_blocked(&waf, ATTACK));
    let back = waf.ask(&["config", "rollback", "1", "--yes", "--accept-loosening"]);
    assert_eq!(back["version"], 3, "{back}");
    assert!(!is_blocked(&waf, ATTACK));
    assert_eq!(std::fs::read_to_string(waf.config()).unwrap(), original);

    let versions = waf.ask(&["config", "history"]);
    let notes: Vec<_> = versions
        .as_array()
        .unwrap()
        .iter()
        .map(|item| text(&item["note"]))
        .collect();
    assert_eq!(
        notes,
        ["restored version 1", "start blocking", "loaded at startup"]
    );
    let diff = waf.ask(&["config", "diff", "1", "2"]);
    assert!(text(&diff["diff"]).contains("mode: block"), "{diff}");
}

#[test]
fn does_not_overwrite_edits_that_were_not_loaded() {
    let waf = start("block");
    let draft = waf.path("draft.yaml");
    let original = std::fs::read_to_string(waf.config()).unwrap();
    std::fs::write(&draft, original.replace("score: 5", "score: 6")).unwrap();
    waf.edit_config("score: 5", "score: 7");
    let ready = eventually(|| waf.cli(&["config", "history"]).status.success());
    assert!(ready);
    let refused = waf.cli(&["config", "apply", draft.to_str().unwrap(), "--yes"]);
    assert!(!refused.status.success());
    let edited = std::fs::read_to_string(waf.config()).unwrap();
    assert!(edited.contains("score: 7"));
}

#[test]
fn exceptions_are_narrow_and_survive_a_restart() {
    let mut waf = start("block");
    assert!(is_blocked(&waf, ATTACK));
    let event = events(&waf, 1).remove(0);
    let id = text(&event["id"]);

    let shown = waf.ask(&["events", "show", id]);
    let reason = &shown["reasons"][0];
    assert_eq!(reason["location"], "query:q", "{shown}");
    assert!(text(&reason["matched"]) == "../", "{shown}");

    // An end and a reason are required.
    let add = ["exception", "add", "--event", id];
    assert!(
        !waf.cli(&[&add[..], &["--reason", "x"]].concat())
            .status
            .success()
    );
    assert!(
        !waf.cli(&[&add[..], &["--expires", "1d"]].concat())
            .status
            .success()
    );

    let complete = [&add[..], &["--expires", "1d", "--reason", "file search"]].concat();
    let plan = waf.ask(&[&complete[..], &["--dry-run"]].concat());
    assert_eq!(plan["impact"]["newly_allowed"], 1, "{plan}");
    assert!(is_blocked(&waf, ATTACK));
    waf.ask(&[&complete[..], &["--yes"]].concat());

    let check = |waf: &Waf| {
        assert!(!is_blocked(waf, ATTACK));
        assert!(is_blocked(waf, "/search?other=../../../etc/passwd"));
        assert!(is_blocked(waf, "/download?q=../../../etc/passwd"));
        assert!(is_blocked(
            waf,
            "/search?q=../../../etc/passwd&x=../../../etc/passwd"
        ));
    };
    check(&waf);
    waf.restart();
    check(&waf);

    let used = eventually(|| waf.ask(&["exception", "list"])[0]["used"].as_u64() >= Some(2));
    assert!(used, "{}", waf.ask(&["exception", "list"]));
    waf.ask(&["exception", "revoke", "1"]);
    assert!(is_blocked(&waf, ATTACK));
}

#[test]
fn secrets_never_reach_the_database() {
    let waf = start("block");
    let form = "email=ana%40shop.test&password=TOPSECRET1&x=../../../etc/passwd";
    let request = format!(
        "POST /login?token=TOPSECRET2 HTTP/1.1\r\nHost: shop.test\r\n\
         Cookie: session=TOPSECRET3\r\nAuthorization: Bearer TOPSECRET4\r\n\
         Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{form}",
        form.len()
    );
    let response = exchange(connect(waf.proxy), request.as_bytes());
    assert!(response.starts_with("HTTP/1.1 403"), "{response}");
    let event = events(&waf, 1).remove(0);
    let shown = waf.ask(&["events", "show", text(&event["id"])]);
    assert!(text(&shown["request"]["body"]).contains("etc"), "{shown}");
    assert!(!shown.to_string().contains("TOPSECRET"), "{shown}");
    let mut size = 0;
    for file in std::fs::read_dir(waf.path("data")).unwrap() {
        let bytes = std::fs::read(file.unwrap().path()).unwrap();
        size += bytes.len();
        assert!(!bytes.windows(13).any(|part| part == b"TOPSECRET"));
    }
    assert!(size > 0);
}

#[test]
fn protects_without_storage() {
    let waf = Waf::launch(|setup| {
        format!(
            "storage: {{path: '/dev/null/waf.db'}}\n{}",
            configuration(setup, "block")
        )
    });
    assert!(!is_blocked(&waf, "/products"));
    assert!(is_blocked(&waf, ATTACK));
    let refused = waf.cli(&["events", "list"]);
    assert!(!refused.status.success());
    let error = String::from_utf8_lossy(&refused.stderr);
    assert!(error.contains("storage"), "{error}");
}

#[test]
fn finds_false_positives_and_ways_around() {
    let waf = start("detect");
    assert!(!is_blocked(&waf, ATTACK));
    let event = events(&waf, 1).remove(0);
    // One address could be an attacker.
    assert_eq!(waf.ask(&["false-positive", "list"]), serde_json::json!([]));
    waf.ask(&["false-positive", "report", text(&event["id"])]);
    let list = waf.ask(&["false-positive", "list"]);
    assert_eq!(list[0]["path"], "/search", "{list}");
    assert_eq!(waf.ask(&["readiness"])[0]["state"], "review");
    waf.ask(&["false-positive", "dismiss", text(&event["id"])]);
    assert_eq!(waf.ask(&["false-positive", "list"]), serde_json::json!([]));
    assert_eq!(waf.ask(&["readiness"])[0]["state"], "waiting");

    let findings = waf.ask(&["doctor"]);
    let has = |title: &str| {
        findings
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["title"] == title)
    };
    assert!(has("Attacks are only recorded"), "{findings}");
    assert!(has("No HTTPS"), "{findings}");
}
