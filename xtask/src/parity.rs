// SPDX-License-Identifier: AGPL-3.0-only
//! Whatever can be done in one interface can be done in all of them (BRD 6.7). Compares what the
//! API offers with what the panel, the command line, and the TUI ask for.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;

/// Parts of the API that the panel does not ask for by this name.
const NOT_IN_PANEL: [&str; 2] = [
    // Text for Prometheus. The panel shows the same numbers as statistics.
    "/api/v1/metrics",
    // Read with an `EventSource`, see `live.svelte.ts`.
    "/api/v1/statistics/live",
];
/// Functions that only help a screen or a command, and are nothing a person does.
const NOT_IN_CLI: [&str; 5] = [
    "app_options",
    "approved_schema",
    "me",
    "preview_block_page",
    "replay_progress",
];
/// These come before the TUI starts: `rakitra-waf login`, `logout`, and `user accept`.
const NOT_IN_TUI: [&str; 3] = ["confirm", "logout", "open_invitation"];

fn read(folder: &str, endings: &[&str]) -> String {
    fn add(path: &Path, endings: &[&str], found: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(path).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                add(&path, endings, found);
            } else if endings
                .iter()
                .any(|end| path.to_string_lossy().ends_with(end))
                && !path.ends_with("schema.d.ts")
            {
                found.push(path);
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(folder);
    let mut found = Vec::new();
    add(&root, endings, &mut found);
    assert!(!found.is_empty(), "{folder} is empty");
    let read = |path: &PathBuf| fs::read_to_string(path).unwrap();
    found.iter().map(read).collect()
}

#[test]
fn the_panel_uses_everything_that_the_api_offers() {
    let api: serde_json::Value =
        serde_json::from_str(include_str!("../../web/openapi.json")).unwrap();
    let panel = read("web/src", &[".ts", ".svelte"]);
    let missing: Vec<&String> = api["paths"]
        .as_object()
        .unwrap()
        .keys()
        .filter(|path| !NOT_IN_PANEL.contains(&path.as_str()))
        .filter(|path| {
            // As it is written in the code: whole, or with values in it.
            let pattern = Regex::new(r"\\\{[^}]*\\\}")
                .unwrap()
                .replace_all(&regex::escape(path), "[^/`'\"?]+")
                .into_owned();
            !Regex::new(&format!("{pattern}[`'\"?$]"))
                .unwrap()
                .is_match(&panel)
        })
        .collect();
    assert!(missing.is_empty(), "only outside of the panel: {missing:?}");
}

#[test]
fn the_command_line_and_the_tui_do_the_same() {
    let client = read("crates/rakitra-client/src", &[".rs"]);
    let functions: BTreeSet<&str> = Regex::new(r"\n    pub async fn (\w+)")
        .unwrap()
        .captures_iter(&client)
        .map(|found| found.get(1).unwrap().as_str())
        .collect();
    assert!(functions.len() > 100, "{functions:?}");
    for (folder, except) in [
        ("crates/rakitra-cli/src", &NOT_IN_CLI[..]),
        ("crates/rakitra-tui/src", &NOT_IN_TUI[..]),
    ] {
        let code = read(folder, &[".rs"]);
        let uses = |name: &str| {
            Regex::new(&format!(r"[.:]{name}\b"))
                .unwrap()
                .is_match(&code)
        };
        let missing: Vec<&&str> = functions
            .iter()
            .filter(|name| !except.contains(name) && !uses(name))
            .collect();
        assert!(missing.is_empty(), "not in {folder}: {missing:?}");
        // The list of exceptions stays honest.
        let used: Vec<&&str> = except.iter().filter(|name| uses(name)).collect();
        assert!(used.is_empty(), "no exception is needed for {used:?}");
    }
}
