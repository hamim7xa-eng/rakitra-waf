// SPDX-License-Identifier: AGPL-3.0-only
//! Backups, their schedule, and restoring one (OP-23).

use std::fs::File;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, SystemTime};

use crate::harness::{BINARY, Waf, eventually};

const PASSPHRASE: &str = "passphrase used for tests";

fn passphrase_file(waf: &Waf, name: &str, text: &str) -> String {
    let path = waf.path(name);
    std::fs::write(&path, format!("{text}\n")).unwrap();
    path.display().to_string()
}

fn with_passphrase() -> (Waf, String) {
    let waf = Waf::start("block");
    let file = passphrase_file(&waf, "passphrase", PASSPHRASE);
    let done = waf.ask(&["backup", "settings", "--passphrase-file", &file, "--yes"]);
    assert_eq!(done["applied"], true, "{done}");
    (waf, file)
}

fn create(waf: &Waf) -> String {
    let made = waf.ask(&["backup", "create"]);
    made["name"].as_str().unwrap().to_owned()
}

fn mask(waf: &Waf) -> String {
    waf.ask(&["data", "status"])["settings"]["mask"].to_string()
}

fn set_mask(waf: &Waf, name: &str) {
    let done = waf.ask(&["data", "set", "--mask", name, "--yes", "--accept-loosening"]);
    assert_eq!(done["applied"], true, "{done}");
}

/// Folders where a restore put what was there before.
fn set_aside(waf: &Waf) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(waf.path("data")).unwrap();
    let paths = entries.map(|entry| entry.unwrap().path());
    paths
        .filter(|path| path.display().to_string().contains("before-restore-"))
        .collect()
}

fn offline(waf: &Waf, file: &Path, passphrase: &str, more: &[&str]) -> Output {
    Command::new(BINARY)
        .arg("restore")
        .arg(file)
        .arg("--config")
        .arg(waf.config())
        .args(["--passphrase-file", passphrase])
        .args(more)
        .output()
        .unwrap()
}

#[test]
fn a_restore_is_applied_at_the_next_start() {
    let (mut waf, passphrase) = with_passphrase();
    let status = waf.ask(&["backup", "status"]);
    assert_eq!(status["passphrase_set"], true, "{status}");
    assert_eq!(status["files"], serde_json::json!([]));
    let yaml = std::fs::read_to_string(waf.config()).unwrap();
    assert!(!yaml.contains(PASSPHRASE), "{yaml}");

    set_mask(&waf, "before");
    let name = create(&waf);
    let copy = waf.path("salinan.rkbak");
    let target = copy.to_str().unwrap().to_owned();
    waf.ask(&["backup", "download", &name, "--output", &target]);
    let bytes = std::fs::read(&copy).unwrap();
    assert!(bytes.starts_with(b"RKWAFBK1"));
    assert!(!bytes.windows(9).any(|part| part == b"shop.test"));
    for path in [copy.clone(), waf.path("data/backups").join(&name)] {
        let mode = std::fs::metadata(path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    set_mask(&waf, "after");

    let wrong = passphrase_file(&waf, "wrong", "another passphrase");
    let refused = waf.cli(&[
        "backup",
        "restore",
        &name,
        "--passphrase-file",
        &wrong,
        "--yes",
    ]);
    assert!(!refused.status.success());
    assert_eq!(
        waf.ask(&["backup", "status"])["pending"],
        serde_json::Value::Null
    );
    // Without agreement nothing is prepared.
    let asked = waf.cli(&["backup", "restore", &name, "--passphrase-file", &passphrase]);
    assert!(!asked.status.success());

    let restore = [
        "backup",
        "restore",
        &name,
        "--passphrase-file",
        &passphrase,
        "--yes",
    ];
    let pending = waf.ask(&restore);
    assert_eq!(pending["apps"], 2, "{pending}");
    assert_eq!(waf.ask(&["backup", "status"])["pending"]["name"], *name);
    waf.ask(&["backup", "cancel"]);
    waf.restart();
    assert_eq!(mask(&waf), r#"["after"]"#);
    assert!(set_aside(&waf).is_empty());

    waf.ask(&restore);
    // Nothing changes until the service starts again.
    assert_eq!(mask(&waf), r#"["after"]"#);
    waf.restart();
    assert_eq!(mask(&waf), r#"["before"]"#);
    let status = waf.ask(&["backup", "status"]);
    assert_eq!(status["pending"], serde_json::Value::Null);
    assert_eq!(status["passphrase_set"], true);
    assert_eq!(status["files"][0]["name"], *name);
    // What was there before is kept.
    let aside = set_aside(&waf);
    assert_eq!(aside.len(), 1, "{aside:?}");
    let before = std::fs::read_to_string(aside[0].join("rakitra-waf.yaml")).unwrap();
    assert!(before.contains("after"), "{before}");
    assert!(aside[0].join("waf.db").is_file());
    assert!(
        eventually(|| waf.ask(&["audit"]).to_string().contains("backup.restored")),
        "{}",
        waf.ask(&["audit"])
    );
    assert!(waf.get("shop.test", "/", "").starts_with("HTTP/1.1 200"));
}

#[test]
fn a_backup_file_brings_back_a_lost_server() {
    let (mut waf, passphrase) = with_passphrase();
    // A file that the configuration uses outside the data folder.
    let logo = waf.path("logo.svg");
    let picture = "<svg xmlns='http://www.w3.org/2000/svg'/>";
    std::fs::write(&logo, picture).unwrap();
    let page = format!("name: shop, block_page: {{logo: '{}'}},", logo.display());
    waf.edit_config("name: shop,", &page);
    waf.ask(&["reload"]);
    let name = create(&waf);
    let copy = waf.path("salinan.rkbak");
    waf.ask(&[
        "backup",
        "download",
        &name,
        "--output",
        copy.to_str().unwrap(),
    ]);

    // Checking is possible while the service runs, restoring is not.
    let checked = offline(&waf, &copy, &passphrase, &["--check"]);
    assert!(checked.status.success(), "{checked:?}");
    let refused = offline(&waf, &copy, &passphrase, &[]);
    let error = String::from_utf8_lossy(&refused.stderr);
    assert!(
        !refused.status.success() && error.contains("is running"),
        "{error}"
    );

    waf.stop();
    std::fs::remove_dir_all(waf.path("data")).unwrap();
    std::fs::remove_file(waf.config()).unwrap();
    let damaged = waf.path("broken.rkbak");
    let mut bytes = std::fs::read(&copy).unwrap();
    bytes.truncate(bytes.len() - 20);
    std::fs::write(&damaged, bytes).unwrap();
    let failed = offline(&waf, &damaged, &passphrase, &[]);
    assert!(
        !failed.status.success() && !waf.config().exists(),
        "{failed:?}"
    );

    std::fs::remove_file(&logo).unwrap();
    let done = offline(&waf, &copy, &passphrase, &["--check"]);
    let report = String::from_utf8_lossy(&done.stdout);
    assert!(report.contains("logo.svg"), "{report}");
    let done = offline(&waf, &copy, &passphrase, &["--external"]);
    assert!(done.status.success(), "{done:?}");
    assert_eq!(std::fs::read_to_string(&logo).unwrap(), picture);
    waf.start_again();
    assert!(waf.get("shop.test", "/", "").starts_with("HTTP/1.1 200"));
    assert_eq!(waf.ask(&["backup", "status"])["passphrase_set"], true);
}

#[test]
fn the_schedule_makes_backups_and_keeps_only_so_many() {
    let (mut waf, _) = with_passphrase();
    let manual = create(&waf);
    let old = waf.path("data/backups/rakitra-waf-20200101-000000-auto.rkbak");
    std::fs::write(&old, "old").unwrap();
    let file = File::options().write(true).open(&old).unwrap();
    let days_ago = SystemTime::now() - Duration::from_secs(3 * 24 * 60 * 60);
    file.set_modified(days_ago).unwrap();
    waf.ask(&[
        "backup",
        "settings",
        "--schedule",
        "daily",
        "--keep",
        "1",
        "--yes",
    ]);
    // Looks right after a start, and every half minute.
    waf.restart();
    assert!(eventually(|| !old.exists()), "{}", waf.logs());
    let status = waf.ask(&["backup", "status"]);
    let files = status["files"].as_array().unwrap();
    assert_eq!(files.len(), 2, "{status}");
    assert_eq!(files[0]["automatic"], true);
    assert_eq!(files[1]["name"], *manual);

    // Only names of backups are accepted.
    let other = waf.cli(&["backup", "remove", "../rakitra-waf.yaml", "--yes"]);
    assert!(!other.status.success() && waf.config().is_file());
    waf.ask(&["backup", "remove", &manual, "--yes"]);
    let status = waf.ask(&["backup", "status"]);
    assert_eq!(status["files"].as_array().unwrap().len(), 1, "{status}");
}
