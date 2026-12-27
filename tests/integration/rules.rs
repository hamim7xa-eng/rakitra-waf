// SPDX-License-Identifier: AGPL-3.0-only
//! Changes and tries single rules while the proxy runs.

use crate::harness::{TRAVERSAL_RULE, Waf, eventually};

const PATCH: &str = "id: patch-001
name: Parameter format di /report
note: CVE-2026-1
action: block
when:
  all:
    - { field: path, equals: /report }
    - { field: 'param:format', regex: '[^a-z]' }
";
const EXPLOIT: &str = "/report?format=%3b1";

#[test]
fn a_virtual_patch_from_test_to_removal() {
    let waf = Waf::launch(|setup| {
        format!(
            "apps: [{{name: shop, domains: [shop.test], upstreams: ['{}'], mode: block}}]
{TRAVERSAL_RULE} # do not remove
",
            setup.upstream
        )
    });
    let status = |target: &str| waf.get("shop.test", target, "")[9..12].to_owned();
    let file = waf.path("rule.yaml");
    std::fs::write(&file, PATCH).unwrap();
    let file = file.display().to_string();

    let test = ["rule", "test", "--file", &file, "--path"];
    let matched = waf.ask(&[&test[..], &[EXPLOIT]].concat());
    assert_eq!(matched["location"], "query:format", "{matched}");
    let harmless = waf.cli(&[&test[..], &["/report?format=pdf"]].concat());
    assert_eq!(harmless.status.code(), Some(1));
    let text = String::from_utf8(harmless.stdout).unwrap();
    assert!(
        text.contains("✓ condition 1") && text.contains("✕ condition 2"),
        "{text}"
    );
    assert_eq!(status(EXPLOIT), "200");

    waf.ask(&["rule", "add", &file, "--yes"]);
    // It only records at first.
    assert_eq!(status(EXPLOIT), "200");
    let hits = || waf.ask(&["rule", "list"])[1]["hits"].as_u64();
    assert!(eventually(|| hits() == Some(1)), "{:?}", hits());
    waf.ask(&["rule", "mode", "patch-001", "block", "--yes"]);
    assert_eq!(status(EXPLOIT), "403");
    assert_eq!(status("/report?format=pdf"), "200");

    let end = ["rule", "set", "patch-001", "expires=2020-01-01", "--yes"];
    assert!(!waf.cli(&end).status.success(), "nobody agreed");
    waf.ask(&[&end[..], &["--accept-loosening"]].concat());
    assert_eq!(status(EXPLOIT), "200");
    waf.ask(&["rule", "set", "patch-001", "expires=null", "--yes"]);
    assert_eq!(status(EXPLOIT), "403");

    let remove = ["rule", "remove", "patch-001", "--yes", "--accept-loosening"];
    waf.ask(&remove);
    assert_eq!(status(EXPLOIT), "200");
    let config = std::fs::read_to_string(waf.config()).unwrap();
    assert!(config.contains("# do not remove") && !config.contains("patch-001"));

    std::fs::write(&file, "id: a\nname: a\nskor: 5\n").unwrap();
    let wrong = waf.cli(&["rule", "add", &file, "--yes"]);
    let wrong = String::from_utf8(wrong.stderr).unwrap();
    assert!(wrong.contains("line 3"), "{wrong}");
}
