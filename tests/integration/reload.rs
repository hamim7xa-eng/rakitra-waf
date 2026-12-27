// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use crate::harness::Waf;

const ATTACK: &str = "/download?file=../../etc/passwd";

#[test]
fn applies_changes_without_interrupting_requests() {
    let waf = Waf::start("detect");
    assert!(waf.get("shop.test", ATTACK, "").starts_with("HTTP/1.1 200"));

    std::thread::scope(|scope| {
        // Under the new rules this request would be blocked.
        let slow = scope.spawn(|| waf.get("shop.test", "/slow?file=../../etc/passwd", ""));
        std::thread::sleep(Duration::from_millis(300));
        waf.edit_config("mode: detect", "mode: block");
        let output = waf.cli(&["reload"]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(waf.get("shop.test", ATTACK, "").starts_with("HTTP/1.1 403"));
        assert!(
            !slow.is_finished(),
            "the slow request ended before the reload"
        );
        let response = slow.join().unwrap();
        assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    });
}

#[test]
fn a_broken_configuration_changes_nothing() {
    let waf = Waf::start("block");
    for (from, to, reason) in [
        ("mode: block", "mode: blok", "YAML"),
        (
            "domains: [down.test]",
            "domains: [shop.test]",
            "more than once",
        ),
        (
            "name: down,",
            "name: down, upstream_tls: {ca: /does/not/exist.pem},",
            "/does/not/exist.pem",
        ),
    ] {
        let original = std::fs::read_to_string(waf.config()).unwrap();
        waf.edit_config(from, to);
        let output = waf.cli(&["reload"]);
        assert_eq!(output.status.code(), Some(1));
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            error.contains(reason) && error.contains("still active"),
            "{error}"
        );
        assert!(waf.get("shop.test", ATTACK, "").starts_with("HTTP/1.1 403"));
        std::fs::write(waf.config(), original).unwrap();
    }
}

#[test]
fn says_what_needs_a_restart() {
    let waf = Waf::start("block");
    waf.edit_config("admin: {", "admin: {web_ui: false, ");
    let output = waf.cli(&["reload", "--json"]);
    let answer: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(answer["apps"], 2);
    assert!(
        answer["warnings"][0].as_str().unwrap().contains("restart"),
        "{answer}"
    );
}
