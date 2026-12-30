// SPDX-License-Identifier: AGPL-3.0-only
//! The program sends nothing to anybody who was not chosen (BR-04). Every server that is named in
//! its code has to be in this list, with who turns it on.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::path::Path;

use regex::Regex;

const KNOWN: [(&str, &str); 19] = [
    (
        "acme-v02.api.letsencrypt.org",
        "certificates, after an admin accepted the terms",
    ),
    (
        "api.anthropic.com",
        "AI Advisor, off until an admin turns it on",
    ),
    ("api.deepseek.com", "AI Advisor"),
    ("api.openai.com", "AI Advisor"),
    ("oauth2.googleapis.com", "AI Advisor"),
    (
        "www.googleapis.com",
        "AI Advisor: the name of a right, not opened",
    ),
    (
        "api.telegram.org",
        "notifications, when an admin sets them up",
    ),
    ("discord.com", "notifications"),
    (
        "challenges.cloudflare.com",
        "CAPTCHA, when an admin chooses this provider",
    ),
    ("api.hcaptcha.com", "CAPTCHA"),
    ("js.hcaptcha.com", "CAPTCHA"),
    ("www.google.com", "CAPTCHA"),
    // Only links, that a person can follow.
    ("cdn.deepseek.com", "terms of the provider"),
    ("developers.openai.com", "terms of the provider"),
    ("docs.cloud.google.com", "terms of the provider"),
    ("platform.claude.com", "terms of the provider"),
    ("letsencrypt.org", "terms of Let's Encrypt"),
    ("waf.rakitra.app", "the website, at the end of a report"),
    ("api.w.org", "how WordPress is recognized in an answer"),
];
/// Names that stand for something else in texts and examples.
const EXAMPLES: [&str; 5] = ["host", "name", "localhost", "www", "waf.example.com"];

fn hosts(folder: &Path, found: &mut BTreeSet<String>) {
    let address = Regex::new(r"https?://([a-z0-9.-]*[a-z][a-z0-9.-]*)").unwrap();
    let tests = Regex::new(r"#\[cfg\(test\)\]\nmod \w+ \{").unwrap();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            hosts(&path, found);
        } else if name.ends_with(".rs") && !name.contains("test") {
            let text = std::fs::read_to_string(&path).unwrap();
            // Tests are at the end of a file, and name servers that do not exist.
            let code = tests.split(&text).next().unwrap();
            for line in code
                .lines()
                .filter(|line| !line.trim_start().starts_with("//"))
            {
                found.extend(
                    address
                        .captures_iter(line)
                        .map(|host| host[1].trim_end_matches('.').to_owned()),
                );
            }
        }
    }
}

#[test]
fn only_servers_that_someone_chose_are_contacted() {
    let mut found = BTreeSet::new();
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates");
    for entry in std::fs::read_dir(crates).unwrap() {
        hosts(&entry.unwrap().path().join("src"), &mut found);
    }
    found.retain(|host| !EXAMPLES.contains(&host.as_str()));
    let known = KNOWN.iter().map(|(host, _)| (*host).to_owned()).collect();
    assert_eq!(found, known);
}
