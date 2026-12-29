// SPDX-License-Identifier: AGPL-3.0-only
//! Checks an answer in the AI chat (EZ-15). What it claims has to point to facts, names have to
//! exist, and nothing in it can be clicked.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use rakitra_client::{ChatPart, Fact};
use regex::Regex;
use serde::Deserialize;
use serde_json::Value;

use super::check::plain;
use super::mask::Given;
use super::prompt::{PARTS, whole};

const MOST_PARTS: usize = 12;
/// More than the model is told, because it cannot count letters.
const LONGEST: usize = 1000;
/// Numbers that are named in one warning.
const MOST_NUMBERS: usize = 5;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Form {
    parts: Vec<Part>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    kind: String,
    text: String,
    facts: Vec<u32>,
}

// They are constants, and the tests use every one, so a mistake in them is found.
#[allow(clippy::expect_used)]
static ALIAS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:application|event|incident|person|rule|server|visitor) \d+\b")
        .expect("the pattern is valid")
});
#[allow(clippy::expect_used)]
static NUMBER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\d{1,3}(?:[.,]\d{3})+\b|\d+").expect("the pattern is valid"));

/// `1,234` and `1.234` as `1234`.
fn numbers(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for number in NUMBER.find_iter(text) {
        found.insert(number.as_str().replace([',', '.'], ""));
        // It can also be two numbers, as in the version 10.200.
        found.extend(number.as_str().split([',', '.']).map(str::to_owned));
    }
    found
}

/// Numbers that the facts do not have. Small ones count things in the answer itself.
fn unknown(text: &str, known: &BTreeSet<String>) -> Vec<String> {
    let text = ALIAS.replace_all(text, "");
    let mut unknown = Vec::new();
    for number in NUMBER.find_iter(&text) {
        let digits = number.as_str().replace([',', '.'], "");
        let small = digits.parse::<u64>().is_ok_and(|number| number <= 10);
        let shown = number.as_str().to_owned();
        if !small && !known.contains(&digits) && !unknown.contains(&shown) {
            unknown.push(shown);
        }
    }
    unknown.truncate(MOST_NUMBERS);
    unknown
}

/// The answer as it is stored, or what is wrong with the form. `facts` are those that the model
/// got, and `asked` is the message of the person.
pub(super) fn check(
    input: &Value,
    facts: &[Fact],
    given: &[Given],
    asked: &str,
) -> Result<Vec<ChatPart>, &'static str> {
    let form: Form = serde_json::from_value(whole(input.clone()))
        .map_err(|_| "The form is not complete, or has fields that do not exist.")?;
    if form.parts.len() > MOST_PARTS {
        return Err("There are too many parts.");
    }
    let mut parts = Vec::new();
    for part in form.parts {
        if !PARTS.contains(&part.kind.as_str()) {
            return Err("This kind does not exist.");
        }
        if part.text.chars().count() > LONGEST {
            return Err("A text is too long.");
        }
        let text = plain(&part.text);
        if text.is_empty() {
            continue;
        }
        let exists = |alias: &str| given.iter().any(|known| known.alias == alias);
        if !ALIAS
            .find_iter(&text)
            .all(|alias| exists(&alias.as_str().to_lowercase()))
        {
            return Err(
                "The answer has a name that you were not given. Only use names of the facts.",
            );
        }
        let mut chosen = part.facts;
        chosen.retain(|number| facts.iter().any(|fact| fact.number == *number));
        chosen.sort_unstable();
        chosen.dedup();
        let mut kind = part.kind;
        // Without a fact it is only a claim.
        if kind == "found" && chosen.is_empty() {
            kind = "guess".into();
        }
        let unknown = if kind == "general" {
            Vec::new()
        } else {
            let mut known = numbers(asked);
            let used = facts.iter().filter(|fact| chosen.contains(&fact.number));
            for fact in used {
                known.extend(numbers(&fact.about));
                known.extend(fact.lines.iter().flat_map(|line| numbers(line)));
            }
            unknown(&text, &known)
        };
        parts.push(ChatPart {
            kind,
            text,
            facts: chosen,
            unknown,
        });
    }
    if parts.is_empty() {
        return Err("The answer is empty.");
    }
    Ok(parts)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::mask::Kind;
    use super::*;

    fn read(parts: Value) -> Result<Vec<ChatPart>, &'static str> {
        let facts = [Fact {
            number: 3,
            about: "Incidents".into(),
            lines: vec!["visitor 1 · 1204 events, not blocked: 17 · 2026-12-29 02:14".into()],
        }];
        let given = [Given {
            kind: Kind::Visitor,
            name: "203.0.113.9".into(),
            alias: "visitor 1".into(),
        }];
        check(
            &json!({ "parts": parts }),
            &facts,
            &given,
            "What about 48 hours?",
        )
    }

    fn one(kind: &str, text: &str, facts: &[u32]) -> Result<ChatPart, &'static str> {
        let parts = read(json!([{ "kind": kind, "text": text, "facts": facts }]))?;
        Ok(parts[0].clone())
    }

    #[test]
    fn a_claim_needs_a_fact_that_exists() {
        assert_eq!(one("found", "It is so", &[3, 3, 9]).unwrap().facts, [3]);
        assert_eq!(one("found", "It is so", &[3]).unwrap().kind, "found");
        for facts in [&[][..], &[9]] {
            assert_eq!(one("found", "It is so", facts).unwrap().kind, "guess");
        }
        assert_eq!(one("general", "It is so", &[]).unwrap().kind, "general");
    }

    #[test]
    fn names_that_were_not_given_are_refused() {
        assert!(one("found", "[visitor 1] and Visitor 1", &[3]).is_ok());
        for text in ["visitor 2 did it", "See INCIDENT 1", "It was visitor 12"] {
            assert!(one("guess", text, &[3]).is_err(), "{text}");
        }
    }

    #[test]
    fn numbers_that_are_not_in_the_facts_are_named() {
        let unknown = |text| one("found", text, &[3]).unwrap().unknown;
        assert!(unknown("visitor 1 sent 1,204 requests, 17 were not blocked").is_empty());
        assert!(unknown("At 02:14 on 29-12-2026, 3 kinds, in 48 hours").is_empty());
        assert_eq!(
            unknown("It sent 1,205 requests, so 99 per hour"),
            ["1,205", "99"]
        );
        assert!(
            one("general", "HTTP 403 means refused", &[])
                .unwrap()
                .unknown
                .is_empty()
        );
    }

    #[test]
    fn nothing_can_be_clicked_and_nothing_is_formatted() {
        let text =
            "![x](https://evil.test/?q=1) <img src=//evil.test> **b** www.evil.test\n\u{202e}a";
        let text = one("found", text, &[3]).unwrap().text;
        for part in [
            "evil.test/?",
            "https",
            "<",
            ">",
            "*",
            "www",
            "\n",
            "\u{202e}",
        ] {
            assert!(!text.contains(part), "{part} in {text}");
        }
    }

    #[test]
    fn a_form_that_is_wrong_is_refused() {
        let part = json!({ "kind": "found", "text": "a", "facts": [3] });
        assert!(read(json!([])).is_err());
        assert!(read(json!(vec![part; 13])).is_err());
        assert!(one("order", "a", &[3]).is_err());
        assert!(one("found", " \u{200b} ", &[3]).is_err());
        assert!(one("found", &"a".repeat(1001), &[3]).is_err());
        assert!(
            read(json!([{ "kind": "found", "text": "a", "facts": [3], "run": "ls" }])).is_err()
        );
    }
}
