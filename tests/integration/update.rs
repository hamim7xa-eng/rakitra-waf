// SPDX-License-Identifier: AGPL-3.0-only
//! Signed updates (OP-23, SC-06): preparing them in the service, and installing them as `root`
//! does at a start. A copy of the program stands in for the installed one.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use openssl::ec::{EcGroup, EcKey};
use openssl::nid::Nid;
use openssl::pkey::PKey;

use crate::harness::{BINARY, Upstream, Waf};
use crate::tui::Tty;

const NEW: &[u8] = b"#!/bin/sh\necho new\n";

/// Private and public key in PEM.
fn keys() -> (Vec<u8>, Vec<u8>) {
    let group = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1).unwrap();
    let key = PKey::from_ec_key(EcKey::generate(&group).unwrap()).unwrap();
    let private = key.private_key_to_pem_pkcs8().unwrap();
    (private, key.public_key_to_pem().unwrap())
}

fn target() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

/// A package and its index.
fn package(version: &str, key: &[u8]) -> (Vec<u8>, rakitra_control::ReleaseIndex) {
    rakitra_control::pack_update(NEW, version, &target(), "Fixes.", key).unwrap()
}

/// A server that trusts `public`, with `source` as its release source.
fn start(public: &[u8], source: Option<String>) -> Waf {
    Waf::launch(|setup| {
        fs::write(setup.directory.join("release.pem"), public).unwrap();
        let update = source
            .map(|url| format!("update: {{url: '{url}'}}\n"))
            .unwrap_or_default();
        format!(
            "{update}apps:\n- {{name: shop, domains: [shop.test], upstreams: ['{}']}}",
            setup.upstream
        )
    })
}

fn file(waf: &Waf, name: &str, content: &[u8]) -> PathBuf {
    let path = waf.path(name);
    fs::write(&path, content).unwrap();
    path
}

/// The program as if it was installed on the server.
fn installed(waf: &Waf) -> PathBuf {
    let path = waf.path("rakitra-waf");
    fs::copy(BINARY, &path).unwrap();
    path
}

fn run(program: &Path, waf: &Waf, arguments: &[&str]) -> Output {
    Command::new(program)
        .args(arguments)
        .env("RAKITRA_WAF_RELEASE_KEY_FILE", waf.path("release.pem"))
        .env("RAKITRA_WAF_CONFIG", waf.config())
        .output()
        .unwrap()
}

fn text(output: &Output) -> String {
    let both = [&output.stdout[..], &output.stderr[..]].concat();
    String::from_utf8_lossy(&both).into_owned()
}

#[test]
fn an_uploaded_package_is_installed_at_the_next_start() {
    let (private, public) = keys();
    let waf = start(&public, None);
    let upload = |name: &str, content: &[u8]| {
        let path = file(&waf, name, content);
        waf.cli(&["update", "upload", path.to_str().unwrap()])
    };
    // Signed with another key, changed afterwards, or not newer.
    let (stranger, _) = keys();
    let refused = upload("asing.rkpkg", &package("9.0.0", &stranger).0);
    assert!(text(&refused).contains("signature"), "{}", text(&refused));
    let (mut changed, _) = package("9.0.0", &private);
    let last = changed.len() - 9;
    changed[last] ^= 1;
    assert!(!upload("changed.rkpkg", &changed).status.success());
    let old = upload("old.rkpkg", &package("0.0.1", &private).0);
    assert!(text(&old).contains("not newer"), "{}", text(&old));
    assert_eq!(
        waf.ask(&["update", "status"])["pending"],
        serde_json::Value::Null
    );

    let (good, _) = package("9.0.0", &private);
    let done = upload("new.rkpkg", &good);
    assert!(done.status.success(), "{}", text(&done));
    let status = waf.ask(&["update", "status"]);
    assert_eq!(status["trusted"], true, "{status}");
    assert_eq!(status["pending"]["version"], "9.0.0");
    assert_eq!(status["pending"]["notes"], "Fixes.");
    waf.ask(&["update", "cancel"]);
    let program = installed(&waf);
    let nothing = run(&program, &waf, &["update", "install-staged"]);
    assert!(nothing.status.success(), "{}", text(&nothing));
    assert_eq!(fs::read(&program).unwrap(), fs::read(BINARY).unwrap());

    upload("new.rkpkg", &good);
    let applied = run(&program, &waf, &["update", "install-staged"]);
    assert!(text(&applied).contains("9.0.0"), "{}", text(&applied));
    assert_eq!(fs::read(&program).unwrap(), NEW);
    let mode = fs::metadata(&program).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o755);

    let previous = waf.path("rakitra-waf.previous");
    // The previous program can put itself back.
    let back = run(&previous, &waf, &["update", "rollback"]);
    assert!(back.status.success(), "{}", text(&back));
    assert_eq!(fs::read(&program).unwrap(), fs::read(BINARY).unwrap());
    // And the package that still waits does not come back by itself.
    let refused = run(&program, &waf, &["update", "install-staged"]);
    assert!(text(&refused).contains("rolled back"), "{}", text(&refused));
    assert_eq!(fs::read(&program).unwrap(), fs::read(BINARY).unwrap());
}

#[test]
fn a_package_can_be_installed_by_hand() {
    let (private, public) = keys();
    let waf = start(&public, None);
    let program = installed(&waf);
    let path = file(&waf, "new.rkpkg", &package("9.0.0", &private).0);
    let path = path.to_str().unwrap();
    // Without the key of the release nothing is installed.
    fs::write(waf.path("release.pem"), keys().1).unwrap();
    let refused = run(&program, &waf, &["update", "install", path]);
    assert!(!refused.status.success(), "{}", text(&refused));
    fs::write(waf.path("release.pem"), &public).unwrap();
    let done = run(&program, &waf, &["update", "install", path]);
    assert!(done.status.success(), "{}", text(&done));
    assert_eq!(fs::read(&program).unwrap(), NEW);
}

#[test]
fn a_release_is_found_and_downloaded() {
    let (private, public) = keys();
    let (good, index) = package("9.0.0", &private);
    let name = index.file.clone();
    let files = [
        (
            format!("/rilis/{}.json", target()),
            serde_json::to_vec(&index).unwrap(),
        ),
        (format!("/rilis/{name}"), good),
    ];
    let source = Upstream::serving(files.into());
    let waf = start(&public, Some(format!("http://{}/rilis", source.address)));
    // Nothing is asked until a person does.
    assert!(source.received().is_empty());
    assert!(!waf.cli(&["update", "download"]).status.success());
    let found = waf.ask(&["update", "check"]);
    assert_eq!(found["available"]["version"], "9.0.0", "{found}");
    let staged = waf.ask(&["update", "download"]);
    assert_eq!(staged["version"], "9.0.0", "{staged}");
    assert_eq!(
        waf.ask(&["update", "status"])["pending"]["version"],
        "9.0.0"
    );
}

#[test]
fn the_terminal_prepares_and_cancels_an_update() {
    let (private, public) = keys();
    let waf = start(&public, None);
    let path = file(&waf, "new.rkpkg", &package("9.0.0", &private).0);
    let command = format!("{BINARY} tui --socket '{}'", waf.socket().display());
    let mut tty = Tty::run(80, &command);
    tty.sees("● Online");
    tty.press(&format!("7{}\r", "\u{1b}[B".repeat(7)), "Release source");
    tty.press("u", "An .rkpkg package on this computer");
    tty.press(&format!("{}\r", path.display()), "The signature of");
    tty.press("\r", "ready.");
    tty.press("\r", "Waiting");
    tty.press("x", "stays in use");
    tty.press("\r", "cancelled");
}
