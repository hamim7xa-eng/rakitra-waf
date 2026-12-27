// SPDX-License-Identifier: AGPL-3.0-only
//! Refuses and allows clients while the proxy runs. Every client here is 127.0.0.1.

use crate::harness::{TRAVERSAL_RULE, Waf, eventually};

/// Knows only 127.0.0.0/8, as Indonesia and AS64496. Made for these tests.
const DATABASE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/loopback.mmdb"
);

fn status(waf: &Waf) -> String {
    waf.get("shop.test", "/", "")[9..12].to_owned()
}

fn start() -> Waf {
    Waf::launch(|setup| {
        format!(
            "apps: [{{name: shop, domains: [shop.test], upstreams: ['{}'], mode: block}}]
{TRAVERSAL_RULE}",
            setup.upstream
        )
    })
}

#[test]
fn addresses_are_refused_until_someone_changes_that() {
    let mut waf = start();
    let config = std::fs::read_to_string(waf.config()).unwrap();
    assert_eq!(status(&waf), "200");
    let deny = ["access", "add", "127.0.0.0/8", "--reason", "test"];
    // Nobody to ask.
    assert!(!waf.cli(&deny).status.success());
    let shown = waf.ask(&[&deny[..], &["--dry-run"]].concat());
    assert!(shown["impact"].is_object(), "{shown}");
    assert_eq!(status(&waf), "200");
    waf.ask(&[&deny[..], &["--yes"]].concat());
    assert_eq!(status(&waf), "403");

    // It also counts after a restart, from the first request.
    waf.restart();
    assert_eq!(status(&waf), "403");
    let used = || waf.ask(&["access", "list"])["entries"][0]["used"].as_u64();
    assert!(eventually(|| used() >= Some(2)), "{:?}", used());

    let file = waf.path("allow.csv");
    std::fs::write(&file, "ip,reason\n127.0.0.1,\"office, floor 2\"\n").unwrap();
    let file = file.display().to_string();
    let allow = ["access", "add", "--file", &file, "--list", "allow"];
    let added = waf.ask(&[&allow[..], &["--expires", "1h", "--yes"]].concat());
    assert_eq!(added["entries"][0]["reason"], "office, floor 2");
    assert_eq!(status(&waf), "200");
    // Allowed clients are still inspected.
    let attack = waf.get("shop.test", "/a?q=../../../etc/passwd", "");
    assert_eq!(&attack[9..12], "403");

    let id = added["entries"][0]["id"].to_string();
    waf.ask(&["access", "remove", &id, "--yes"]);
    assert_eq!(status(&waf), "403");
    waf.ask(&["access", "remove", "1", "--yes"]);
    assert_eq!(status(&waf), "200");
    assert_eq!(std::fs::read_to_string(waf.config()).unwrap(), config);
}

#[test]
fn countries_and_networks_need_a_database() {
    let mut waf = start();
    let only = ["access", "add", "SG", "--kind", "country", "--list", "only"];
    let only = [&only[..], &["--reason", "test", "--yes"]].concat();
    assert!(!waf.cli(&only).status.success());

    let wrong = waf.config().display().to_string();
    assert!(
        !waf.cli(&["access", "geoip", "country", &wrong])
            .status
            .success()
    );
    waf.ask(&["access", "geoip", "country", DATABASE]);
    waf.ask(&["access", "geoip", "asn", DATABASE]);
    // Again, in the place of the first one.
    waf.ask(&["access", "geoip", "asn", DATABASE]);
    let files: Vec<_> = std::fs::read_dir(waf.path("data/geoip"))
        .unwrap()
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(files.len(), 2, "{files:?}");

    waf.ask(&only);
    assert_eq!(status(&waf), "403");
    waf.restart();
    assert_eq!(status(&waf), "403");
    waf.ask(&[
        "access", "add", "id", "--kind", "country", "--list", "only", "--reason", "x", "--yes",
    ]);
    assert_eq!(status(&waf), "200");
    waf.ask(&[
        "access", "add", "AS64496", "--kind", "asn", "--reason", "x", "--yes",
    ]);
    assert_eq!(status(&waf), "403");
    let list = waf.ask(&["access", "list"]);
    assert_eq!(list["databases"][0]["name"], "Tst-Country-ASN");
}
