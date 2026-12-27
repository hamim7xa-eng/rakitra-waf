// SPDX-License-Identifier: AGPL-3.0-only
//! Tries one rule on one request, without the rest of the configuration.

use serde::de::DeserializeOwned;

use rakitra_engine::{Access, Check, Limits, Mode, Policy, Request};

use crate::ConfigError;
use crate::compile;
use crate::config::{AppConfig, ModeName, RuleConfig};

/// Name of a rule that cannot occur in a configuration.
const COMPARISON: &str = " ";

/// What the YAML library says, in the language of the user and without the position, which
/// is told apart.
fn explain(message: &str) -> String {
    let message = message
        .rsplit_once(" at line ")
        .map_or(message, |(before, _)| before);
    [
        ("unknown field ", "unknown field:  "),
        ("unknown variant ", "unknown value: "),
        ("missing field ", "this field is required: "),
        ("duplicate field ", "field written twice: "),
        (", expected one of ", ". Choose from: "),
        (", expected ", ". Expected: "),
    ]
    .iter()
    .fold(message.to_owned(), |text, (from, to)| {
        text.replacen(from, to, 1)
    })
}

/// A rule or application that cannot be read, and where the problem is.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct RuleSyntax {
    /// Counted from 1.
    pub line: Option<u64>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trial {
    /// Where the rule matched, for example `query:id`. Empty for the request as a whole.
    pub location: Option<String>,
    /// Each comparison of its condition with its place, and whether it holds on its own.
    pub comparisons: Vec<(String, bool)>,
}

fn part<T: DeserializeOwned>(yaml: &str) -> Result<T, RuleSyntax> {
    serde_saphyr::from_str(yaml).map_err(|error| {
        let error = error.without_snippet();
        let line = error.location().map(|location| location.line());
        RuleSyntax {
            line: line.filter(|line| *line > 0),
            message: explain(&error.to_string()),
        }
    })
}

impl AppConfig {
    /// Reads a single application. What it says is only checked together with the configuration.
    pub fn parse(yaml: &str) -> Result<Self, RuleSyntax> {
        part(yaml)
    }
}

impl RuleConfig {
    /// Reads a single rule. What it says is only checked together with the configuration.
    pub fn parse(yaml: &str) -> Result<Self, RuleSyntax> {
        part(yaml)
    }

    /// Finds out what matches in a request, whatever the mode of the rule is.
    pub fn try_on(&self, request: &Request<'_>) -> Result<Trial, ConfigError> {
        let invalid = |problem: String| {
            ConfigError::Invalid(vec![format!("rule \"{}\": {problem}", self.id)])
        };
        let run = |rule: &Self| {
            let mut rule = compile::rule(rule)?;
            if matches!(rule.check, Check::Response(_)) {
                return Err(invalid(
                    "inspects the application's response, so it cannot be tried with a request"
                        .into(),
                ));
            }
            rule.mode = Mode::Detect;
            rule.expires = None;
            let id = rule.id.clone();
            let policy = Policy {
                mode: Mode::Detect,
                threshold: 1,
                limits: Limits::default(),
                access: Access::default(),
                endpoints: Vec::new(),
                exceptions: Vec::new(),
                rules: vec![rule],
            };
            let verdict = policy
                .evaluate(request)
                .map_err(|error| invalid(format!("cannot be checked ({error})")))?;
            let hit = verdict.hits.into_iter().find(|hit| hit.rule_id == id);
            Ok(hit.map(|hit| hit.location.to_string()))
        };
        let location = run(self)?;
        let conditions = self.when.as_ref().map(|when| when.comparisons());
        let comparisons = conditions
            .unwrap_or_default()
            .into_iter()
            .map(|(place, condition)| {
                let alone = Self {
                    id: COMPARISON.into(),
                    when: Some(condition.clone()),
                    mode: ModeName::Detect,
                    ..self.clone()
                };
                Ok((place, run(&alone)?.is_some()))
            })
            .collect::<Result<_, ConfigError>>()?;
        Ok(Trial {
            location,
            comparisons,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_which_comparisons_hold() {
        let rule = RuleConfig::parse(
            "id: a
name: a
mode: off
expires: 2020-01-01
when:
  all:
    - {field: path, starts_with: /admin}
    - not: {field: 'header:x-kantor', exists: true}
    - any:
        - {field: 'param:id', regex: '[^0-9]'}
        - {field: method, equals: DELETE}
",
        )
        .unwrap();
        let request = |query: &'static [u8]| Request {
            method: "GET",
            path: b"/admin/x",
            query: Some(query),
            ..Request::default()
        };
        let trial = rule.try_on(&request(b"id=a")).unwrap();
        assert_eq!(trial.location.as_deref(), Some("query:id"));
        let expected = [("1", true), ("2", false), ("3.1", true), ("3.2", false)];
        let expected = expected.map(|(place, holds)| (place.to_owned(), holds));
        assert_eq!(trial.comparisons, expected);
        let trial = rule.try_on(&request(b"id=1")).unwrap();
        assert_eq!(trial.location, None);
    }

    #[test]
    fn points_at_the_line() {
        let error = RuleConfig::parse("id: a\nname: a\nscor: 5\n").unwrap_err();
        assert_eq!(error.line, Some(3), "{error}");
        let start = "unknown field:  `scor`. Choose from: `id`";
        assert!(error.message.starts_with(start), "{error}");
        assert!(!error.message.contains(" at line "), "{error}");
        let error = RuleConfig::parse("id: a\nname: [a\n").unwrap_err();
        assert!(error.line.is_some(), "{error}");
    }

    #[test]
    fn explains_what_cannot_be_tried() {
        let rule = RuleConfig::parse("{id: a, name: a, detector: data_leak}").unwrap();
        let error = rule.try_on(&Request::default()).unwrap_err().to_string();
        assert!(error.contains("application's response"), "{error}");
    }
}
