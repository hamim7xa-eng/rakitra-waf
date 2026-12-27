// SPDX-License-Identifier: AGPL-3.0-only
//! Runs the regression tests of OWASP CRS (go-ftw format) against our own evaluator, without a
//! network, and writes down what failed and why (milestone M6).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow};
use base64::Engine as _;
use rakitra_engine::{Client, Request};
use rakitra_seclang::{Loader, Options, RuleSetFile};
use serde_json::Value;

#[derive(Default)]
struct Tally {
    passed: usize,
    failed: Vec<(String, String)>,
    /// By reason, how many.
    skipped: BTreeMap<String, usize>,
}

pub fn regression(crs: &Path, report: &Path) -> Result<()> {
    let options = Options {
        paranoia: 4,
        threshold: 10_000,
    };
    let rules = Loader::load(crs, options).map_err(|error| anyhow!(error))?;
    let mut files = Vec::new();
    collect(&crs.join("tests/regression/tests"), &mut files)?;
    files.sort();
    let mut tally = Tally::default();
    for file in &files {
        run_file(&rules, file, &mut tally).with_context(|| format!("test {}", file.display()))?;
    }
    let mut text = String::new();
    writeln!(text, "# OWASP CRS regression results\n")?;
    writeln!(text, "- Rules used: {}", rules.len())?;
    writeln!(text, "- Passed: {}", tally.passed)?;
    writeln!(text, "- Failed: {}", tally.failed.len())?;
    writeln!(text, "\n## Not run\n")?;
    for (reason, count) in &tally.skipped {
        writeln!(text, "- {reason}: {count}")?;
    }
    writeln!(text, "\n## Failed\n")?;
    for (test, reason) in &tally.failed {
        writeln!(text, "- {test}: {reason}")?;
    }
    writeln!(text, "\n## Unsupported CRS lines\n")?;
    for note in rules.notes() {
        let rule = note
            .rule
            .map(|id| format!(" (rule {id})"))
            .unwrap_or_default();
        writeln!(text, "- {}:{}{rule}: {}", note.file, note.line, note.reason)?;
    }
    std::fs::write(report, text)?;
    println!(
        "{} passed, {} failed. Report: {}",
        tally.passed,
        tally.failed.len(),
        report.display()
    );
    Ok(())
}

fn collect(folder: &Path, into: &mut Vec<PathBuf>) -> Result<()> {
    let entries =
        std::fs::read_dir(folder).with_context(|| format!("cannot read {}", folder.display()))?;
    for entry in entries {
        let path = entry?.path();
        if path.is_dir() {
            collect(&path, into)?;
        } else if path.extension().is_some_and(|e| e == "yaml" || e == "yml") {
            into.push(path);
        }
    }
    Ok(())
}

fn run_file(rules: &RuleSetFile, file: &Path, tally: &mut Tally) -> Result<()> {
    let document: Value = serde_saphyr::from_str(&std::fs::read_to_string(file)?)?;
    // Some CRS files are placeholders with every line commented out.
    if document.is_null() {
        return Ok(());
    }
    let tests = document["tests"].as_array().context("no tests found")?;
    for test in tests {
        let rule = document["rule_id"]
            .as_u64()
            .or_else(|| test["rule_id"].as_u64())
            .or_else(|| file.file_stem()?.to_str()?.parse().ok());
        let number = test["test_id"].as_u64().unwrap_or_default();
        let name = match (test["test_title"].as_str(), rule) {
            (Some(title), _) => title.to_owned(),
            (None, Some(rule)) => format!("{rule}-{number}"),
            (None, None) => format!("?-{number}"),
        };
        let mut skip = |reason: &str| *tally.skipped.entry(reason.to_owned()).or_default() += 1;
        // Response rules are not evaluated here.
        if rule.is_some_and(|rule| rule >= 950_000) {
            skip("response rules are not supported");
            continue;
        }
        let mut outcome = Ok(());
        let mut checked = false;
        for stage in test["stages"].as_array().into_iter().flatten() {
            let stage = stage.get("stage").unwrap_or(stage);
            let (input, output) = (&stage["input"], &stage["output"]);
            if input.get("encoded_request").is_some() || input.get("raw_request").is_some() {
                skip("raw requests cannot be built");
                break;
            }
            let (expected, unexpected) = expectations(output);
            if expected.is_empty() && unexpected.is_empty() {
                skip("only checks the status, not rules");
                break;
            }
            let matched = send(rules, input)?;
            checked = true;
            let missing: Vec<_> = expected.iter().filter(|id| !matched.contains(id)).collect();
            let extra: Vec<_> = unexpected
                .iter()
                .filter(|id| matched.contains(id))
                .collect();
            if !missing.is_empty() || !extra.is_empty() {
                outcome = Err(format!(
                    "did not match {missing:?}, should not have matched {extra:?}, matched \
                     {matched:?}"
                ));
                break;
            }
        }
        match outcome {
            Err(reason) => tally.failed.push((name, reason)),
            Ok(()) if checked => tally.passed += 1,
            Ok(()) => {}
        }
    }
    Ok(())
}

/// The ids that have to match, and those that must not.
fn expectations(output: &Value) -> (Vec<u64>, Vec<u64>) {
    let ids = |value: &Value| -> Vec<u64> {
        value
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
            .collect()
    };
    // The older form is text such as `id "920100"`.
    let text = |value: &Value| -> Vec<u64> {
        value
            .as_str()
            .and_then(|text| {
                let digits: String = text.chars().filter(char::is_ascii_digit).collect();
                digits.parse().ok()
            })
            .into_iter()
            .collect()
    };
    let mut expected = ids(&output["log"]["expect_ids"]);
    expected.extend(text(&output["log_contains"]));
    let mut unexpected = ids(&output["log"]["no_expect_ids"]);
    unexpected.extend(text(&output["no_log_contains"]));
    (expected, unexpected)
}

fn send(rules: &RuleSetFile, input: &Value) -> Result<Vec<u64>> {
    let uri = input["uri"].as_str().unwrap_or("/");
    let (path, query) = match uri.split_once('?') {
        Some((path, query)) => (path, Some(query.as_bytes())),
        None => (uri, None),
    };
    // YAML reads some header values as numbers.
    let values: Vec<(&str, String)> = input["headers"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(name, value)| {
            let value = match value {
                Value::String(text) => text.clone(),
                Value::Number(number) => number.to_string(),
                _ => return None,
            };
            Some((name.as_str(), value))
        })
        .collect();
    let mut headers: Vec<(&str, &[u8])> = values
        .iter()
        .map(|(name, value)| (*name, value.as_bytes()))
        .collect();
    let data = match &input["data"] {
        Value::String(text) => text.clone(),
        Value::Array(lines) => lines
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("\r\n"),
        _ => String::new(),
    };
    let body = match input["encoded_data"].as_str() {
        Some(encoded) => base64::engine::general_purpose::STANDARD.decode(encoded)?,
        None => data.into_bytes(),
    };
    // go-ftw completes these two headers unless the test says not to.
    let complete = input["autocomplete_headers"].as_bool() != Some(false)
        && input["stop_magic"].as_bool() != Some(true);
    let length = body.len().to_string();
    if complete && !body.is_empty() {
        for (name, value) in [
            ("Content-Type", "application/x-www-form-urlencoded"),
            ("Content-Length", length.as_str()),
        ] {
            if !headers.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) {
                headers.push((name, value.as_bytes()));
            }
        }
    }
    let request = Request {
        method: input["method"].as_str().unwrap_or("GET"),
        path: path.as_bytes(),
        query,
        headers: &headers,
        body: &body,
        body_too_large: false,
        client: Client {
            ip: Some(std::net::Ipv4Addr::LOCALHOST.into()),
            ..Client::default()
        },
    };
    Ok(rules
        .trace(&request)
        .map_err(|error| anyhow!(error))?
        .matched)
}
