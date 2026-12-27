// SPDX-License-Identifier: AGPL-3.0-only
//! Retention, masking and exports (OP-06, OP-07, SC-04).

use std::os::unix::fs::PermissionsExt;

use serde_json::Value;

use crate::harness::{TRAVERSAL_RULE, Waf, eventually};

const ATTACK: &str = "/search?q=../../../etc/passwd&national_id=3174000000000001";

fn start() -> Waf {
    Waf::launch(|setup| {
        format!(
            "apps:\n\
             - {{name: shop, domains: [shop.test], upstreams: ['{0}'], mode: block}}\n\
             - {{name: blog, domains: [blog.test], upstreams: ['{0}'], mode: block}}\n\
             {TRAVERSAL_RULE}\n",
            setup.upstream
        )
    })
}

fn lines(text: &str) -> Vec<Value> {
    text.lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn stored(waf: &Waf, count: u64) {
    let found = || waf.ask(&["data", "status"])["events"] == count;
    assert!(eventually(found), "{}", waf.ask(&["data", "status"]));
}

#[test]
fn an_export_has_everything_that_matches() {
    let waf = start();
    // More than one page of the database.
    for _ in 0..520 {
        waf.get("shop.test", ATTACK, "");
    }
    waf.get("blog.test", ATTACK, "");
    stored(&waf, 521);
    let file = waf.path("event.jsonl");
    let path = file.to_str().unwrap();
    let done = waf.ask(&["events", "export", "--app", "shop", "--output", path]);
    assert_eq!(done["written"], 520, "{done}");
    let text = std::fs::read_to_string(&file).unwrap();
    let events = lines(&text);
    assert_eq!(events.len(), 520);
    // Oldest first, without gaps or doubles.
    let numbers: Vec<_> = events
        .iter()
        .map(|event| event["number"].as_i64().unwrap())
        .collect();
    assert!(numbers.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(events.iter().all(|event| event["app"] == "shop"));
    let mode = std::fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    // A file that is there is not replaced.
    let again = waf.cli(&["events", "export", "--output", path]);
    assert!(!again.status.success());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    // A token for one application only gets that application.
    let token = waf.ask(&[
        "token",
        "add",
        "blog",
        "--scope",
        "events:read",
        "--app",
        "blog",
        "--expires",
        "1d",
    ]);
    let token = token["token"].as_str().unwrap();
    let request = format!(
        "GET /api/v1/events/export HTTP/1.1\r\nHost: localhost\r\n\
         Authorization: Bearer {token}\r\nConnection: close\r\n\r\n"
    );
    let answer = waf.panel_send(&request);
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert!(answer.contains("attachment; filename=\"rakitra-waf-event.jsonl\""));
    assert!(answer.contains("\"app\":\"blog\"") && !answer.contains("\"app\":\"shop\""));

    // Who exported what is in the audit log, which can be exported too.
    let output = waf.cli(&["audit", "--export", "-"]);
    assert!(output.status.success(), "{output:?}");
    let audit = lines(&String::from_utf8(output.stdout).unwrap());
    let exports: Vec<_> = audit
        .iter()
        .filter(|entry| entry["action"] == "event.export")
        .collect();
    assert!(
        exports.iter().any(|entry| entry["object"] == "app=shop"),
        "{audit:?}"
    );
    assert!(audit.iter().all(|entry| entry["action"] != "audit.export"));

    // A download that does not work leaves no file behind.
    let other = waf.path("other.jsonl");
    let mut waf = waf;
    waf.stop();
    let failed = waf.cli(&["events", "export", "--output", other.to_str().unwrap()]);
    assert!(!failed.status.success() && !other.exists(), "{failed:?}");
}

#[test]
fn retention_and_masking_change_without_a_restart() {
    let waf = start();
    let set = |arguments: &[&str]| waf.cli(&[&["data", "set"], arguments].concat());
    // Keeping less deletes, so it has to be agreed to.
    let refused = set(&["--event-days", "7", "--yes"]);
    let error = String::from_utf8_lossy(&refused.stderr);
    assert!(
        !refused.status.success() && error.contains("--accept-loosening"),
        "{error}"
    );
    let plan = waf.ask(&["data", "set", "--event-days", "7", "--dry-run"]);
    assert!(
        plan["diff"].as_str().unwrap().contains("event_days: 7"),
        "{plan}"
    );
    assert_eq!(waf.ask(&["data", "status"])["settings"]["event_days"], 30);

    let done = waf.ask(&[
        "data",
        "set",
        "--event-days",
        "7",
        "--sample",
        "100",
        "--mask",
        "national_id",
        "--yes",
        "--accept-loosening",
    ]);
    assert_eq!(done["applied"], true, "{done}");
    let settings = waf.ask(&["data", "status"])["settings"].clone();
    assert_eq!(settings["event_days"], 7, "{settings}");
    assert_eq!(settings["sample_percent"], 100);
    assert_eq!(settings["mask"], serde_json::json!(["national_id"]));
    let yaml = std::fs::read_to_string(waf.config()).unwrap();
    assert!(
        yaml.contains("event_days: 7") && yaml.contains("national_id"),
        "{yaml}"
    );

    // The new name is masked from now on.
    waf.get("shop.test", ATTACK, "");
    stored(&waf, 1);
    let id = waf.ask(&["events", "list"])[0]["id"].clone();
    let detail = waf
        .ask(&["events", "show", id.as_str().unwrap()])
        .to_string();
    assert!(!detail.contains("3174000000000001"), "{detail}");

    // Something that makes no sense is refused.
    let wrong = set(&["--audit-days", "3", "--yes", "--accept-loosening"]);
    assert!(String::from_utf8_lossy(&wrong.stderr).contains("audit_days"));
}
