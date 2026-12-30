// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Result, ensure};
use semver::Version;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Features {
    items: BTreeMap<String, Item>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Item {
    #[allow(dead_code)]
    title: String,
    milestone: String,
    status: Status,
    /// Files with the tests or reports that prove the item, optionally followed by `#name`.
    #[serde(default)]
    evidence: Vec<String>,
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Status {
    Planned,
    InProgress,
    Done,
}

pub struct Report {
    pub total: usize,
    pub done: usize,
    pub problems: Vec<String>,
}

/// Every item in the BRD must be tracked, and nothing else. From 1.0.0 on, every item must also
/// be done. Items that claim to be done always need evidence that exists: `exists` gets a file and
/// the name of a test in it, which may be empty.
pub fn check(
    brd: &str,
    features: &str,
    version: &Version,
    exists: &dyn Fn(&str, &str) -> bool,
) -> Result<Report> {
    let required = brd_ids(brd);
    ensure!(!required.is_empty(), "no IDs found in the BRD");
    let items = toml::from_str::<Features>(features)?.items;
    let final_release = *version >= Version::new(1, 0, 0);

    let mut problems = Vec::new();
    for id in &required {
        if !items.contains_key(id) {
            problems.push(format!("{id} is in the BRD but not in features.toml"));
        }
    }
    for (id, item) in &items {
        if !required.contains(id) {
            problems.push(format!("{id} is in features.toml but not in the BRD"));
        }
        if !matches!(item.milestone.as_bytes(), [b'M', b'1'..=b'8']) {
            problems.push(format!("{id}: unknown milestone \"{}\"", item.milestone));
        }
        if item.status == Status::Done {
            if item.evidence.is_empty() {
                problems.push(format!("{id} is done without test evidence"));
            }
            for evidence in &item.evidence {
                let (file, test) = evidence.split_once('#').unwrap_or((evidence, ""));
                if !exists(file, test) {
                    problems.push(format!("{id}: evidence {evidence} was not found"));
                }
            }
        } else if final_release && !MAY_BE_OPEN.contains(&id.as_str()) {
            problems.push(format!("{id} is not done"));
        }
    }
    let done = items
        .values()
        .filter(|item| item.status == Status::Done)
        .count();
    Ok(Report {
        total: required.len(),
        done,
        problems,
    })
}

/// Items that version 1.0 does not wait for: the AI Advisor and the AI chat, which are optional.
const MAY_BE_OPEN: [&str; 2] = ["EZ-13", "EZ-15"];

/// IDs in the first column of the BRD's tables. Problems (P1) are not deliverables.
fn brd_ids(brd: &str) -> BTreeSet<String> {
    const PREFIXES: [&str; 10] = [
        "PX-", "DT-", "AB-", "EZ-", "OP-", "SC-", "UI-", "BR-", "NF-", "G",
    ];
    brd.lines()
        .filter_map(|line| line.strip_prefix('|')?.split('|').next().map(str::trim))
        .filter(|id| {
            PREFIXES.iter().any(|prefix| {
                id.strip_prefix(prefix).is_some_and(|number| {
                    !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
                })
            })
        })
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const BRD: &str = "| ID | Feature |\n|---|---|\n| P1 | x |\n| G1 | x |\n| PX-01 | x |\nPX-09\n";

    fn problems(features: &str, version: &str) -> Vec<String> {
        let version = Version::parse(version).unwrap();
        check(BRD, features, &version, &|path, test| {
            path == "tests/a.rs" && ["", "x"].contains(&test)
        })
        .unwrap()
        .problems
    }

    fn item(id: &str, status: &str, evidence: &str) -> String {
        format!(
            "[items.{id}]\ntitle = \"x\"\nmilestone = \"M1\"\nstatus = \"{status}\"\n\
             evidence = [{evidence}]\n"
        )
    }

    #[test]
    fn unfinished_items_only_block_the_final_release() {
        let features = item("G1", "planned", "") + &item("PX-01", "done", "\"tests/a.rs#x\"");
        assert!(problems(&features, "0.7.0-alpha.1").is_empty());
        assert!(problems(&features, "1.0.0-rc.1").is_empty());
        assert_eq!(problems(&features, "1.0.0"), ["G1 is not done"]);
        assert_eq!(problems(&features, "1.0.1"), ["G1 is not done"]);
    }

    #[test]
    fn passes_when_everything_is_done() {
        let evidence = "\"tests/a.rs\"";
        let features = item("G1", "done", evidence) + &item("PX-01", "done", evidence);
        assert!(problems(&features, "1.0.0").is_empty());
    }

    #[test]
    fn tracks_exactly_the_brd() {
        let features = item("G1", "planned", "") + &item("PX-02", "planned", "");
        assert_eq!(problems(&features, "0.1.0").len(), 2);
    }

    #[test]
    fn done_needs_existing_evidence() {
        let features = item("G1", "done", "") + &item("PX-01", "done", "\"tests/b.rs\"");
        assert_eq!(problems(&features, "0.1.0").len(), 2);
        // A test that was renamed or removed proves nothing.
        let features = item("G1", "done", "\"tests/a.rs#y\"") + &item("PX-01", "planned", "");
        assert_eq!(
            problems(&features, "0.1.0"),
            ["G1: evidence tests/a.rs#y was not found"]
        );
    }
}
