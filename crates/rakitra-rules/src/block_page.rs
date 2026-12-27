// SPDX-License-Identifier: AGPL-3.0-only
//! What visitors see when a request is blocked (OP-08).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Every blocked request is answered with all of it, so it must not help to flood a server.
const MAX_HTML: usize = 32 * 1024;
const MAX_JSON: usize = 4 * 1024;
const MAX_TITLE: usize = 100;
const MAX_MESSAGE: usize = 1000;
const MAX_CONTACT: usize = 200;
/// Others make browsers and proxies do something, such as ask for a password or try again.
const STATUSES: [u16; 6] = [400, 403, 404, 406, 410, 429];
/// What custom HTML may refer to. Never the rule: that would help attackers (EZ-05).
const PLACEHOLDERS: [&str; 5] = ["id", "title", "message", "logo", "contact"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields, default)]
pub struct BlockPageConfig {
    /// Of requests that look like an attack. Requests that are only too large keep their own.
    pub status: u16,
    pub title: Option<String>,
    pub message: Option<String>,
    /// An email address, a link, or any other text.
    pub contact: Option<String>,
    /// Image file on the server, which becomes part of the page.
    #[schema(value_type = Option<String>)]
    pub logo: Option<PathBuf>,
    /// Instead of the built-in page. Has to contain `{{id}}`.
    pub html: Option<String>,
    /// For clients that ask for JSON. Has to contain `{{id}}`.
    pub json: Option<String>,
}

impl Default for BlockPageConfig {
    fn default() -> Self {
        Self {
            status: 403,
            title: None,
            message: None,
            contact: None,
            logo: None,
            html: None,
            json: None,
        }
    }
}

impl BlockPageConfig {
    /// What is wrong with it, in the language of the user.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if !STATUSES.contains(&self.status) {
            let known = STATUSES.map(|status| status.to_string()).join(", ");
            problems.push(format!("block_page.status must be one of {known}"));
        }
        for (name, text, most) in [
            ("title", &self.title, MAX_TITLE),
            ("message", &self.message, MAX_MESSAGE),
            ("contact", &self.contact, MAX_CONTACT),
        ] {
            if text
                .as_ref()
                .is_some_and(|text| text.chars().count() > most)
            {
                problems.push(format!("block_page.{name} is at most {most} characters"));
            }
        }
        for (name, text, most, known) in [
            ("html", &self.html, MAX_HTML, &PLACEHOLDERS[..]),
            ("json", &self.json, MAX_JSON, &PLACEHOLDERS[..1]),
        ] {
            let Some(text) = text else { continue };
            if text.len() > most {
                problems.push(format!("block_page.{name} is at most {} KB", most / 1024));
            }
            let mut has_id = false;
            fill(text, |name| {
                has_id |= name == "id";
                None
            });
            if !has_id {
                problems.push(format!(
                    "block_page.{name} must contain {{{{id}}}} so that visitors can report it"
                ));
            }
            let mut unknown = Vec::new();
            fill(text, |name| {
                if !known.contains(&name) {
                    unknown.push(name.to_owned());
                }
                None
            });
            if let Some(name_used) = unknown.first() {
                let known: Vec<_> = known.iter().map(|name| format!("{{{{{name}}}}}")).collect();
                problems.push(format!(
                    "block_page.{name}: {{{{{name_used}}}}} is unknown, available: {}",
                    known.join(", ")
                ));
            }
        }
        if let Some(json) = &self.json
            && serde_json::from_str::<serde_json::Value>(&json.replace("{{id}}", "RKT")).is_err()
        {
            problems.push("block_page.json is not valid JSON".into());
        }
        problems
    }
}

/// Replaces each `{{name}}` that `value` knows. What it inserts is not looked at again.
pub fn fill(text: &str, mut value: impl FnMut(&str) -> Option<String>) -> String {
    let mut done = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("{{") {
        let Some((name, following)) = after.split_once("}}") else {
            break;
        };
        done.push_str(before);
        match value(name.trim()) {
            Some(new) => done.push_str(&new),
            None => {
                done.push_str("{{");
                done.push_str(name.trim());
                done.push_str("}}");
            }
        }
        rest = following;
    }
    done.push_str(rest);
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_id_is_always_there_and_rules_never() {
        let html = |html: &str| BlockPageConfig {
            html: Some(html.into()),
            ..BlockPageConfig::default()
        };
        assert_eq!(html("<p>{{ id }} {{logo}}").problems(), [""; 0]);
        assert!(html("<p>Sorry").problems()[0].contains("{{id}}"));
        assert!(html("{{id}} {{rule}}").problems()[0].contains("{{rule}} is unknown"));

        let json = |json: &str| BlockPageConfig {
            json: Some(json.into()),
            ..BlockPageConfig::default()
        };
        assert_eq!(json(r#"{"code": "{{id}}"}"#).problems(), [""; 0]);
        assert_eq!(json(r#"{"a": {"code": "{{id}}"}}"#).problems(), [""; 0]);
        assert!(json("{{id}}").problems()[0].contains("not valid JSON"));

        let status = BlockPageConfig {
            status: 200,
            ..BlockPageConfig::default()
        };
        assert_eq!(status.problems().len(), 1);
    }

    #[test]
    fn inserted_text_is_not_a_template() {
        let filled = fill("{{a}} {{b}} {{", |name| {
            (name == "a").then(|| "{{b}}".to_owned())
        });
        assert_eq!(filled, "{{b}} {{b}} {{");
    }
}
