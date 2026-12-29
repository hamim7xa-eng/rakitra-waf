// SPDX-License-Identifier: AGPL-3.0-only
//! "Can this rule start to block?" (EZ-13). Rakitra WAF counts days, requests, and possible
//! mistakes itself (EZ-09). A model looks at what was found, and can only be more careful.

use rakitra_client::{AdviceAnswer, FactsRequest, Readiness};

use crate::manager::Refusal;
use crate::store::Found;

/// The best state first.
const STATES: [&str; 3] = ["ready", "review", "waiting"];

/// What only records: a rule, or an application where no rule blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Subject {
    Rule(String),
    App(String),
}

impl Subject {
    pub fn of(request: &FactsRequest) -> Result<Self, Refusal> {
        match (&request.rule, &request.app) {
            (Some(rule), None) => Ok(Self::Rule(rule.clone())),
            (None, Some(app)) => Ok(Self::App(app.clone())),
            _ => Err(Refusal::Invalid(
                "give the ID of a rule, or the name of an application".into(),
            )),
        }
    }

    pub fn rule(&self) -> Option<String> {
        match self {
            Self::Rule(rule) => Some(rule.clone()),
            Self::App(_) => None,
        }
    }

    pub fn app(&self) -> Option<String> {
        match self {
            Self::App(app) => Some(app.clone()),
            Self::Rule(_) => None,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Rule(name) | Self::App(name) => name,
        }
    }

    /// What an answer is stored under. With another state, it no longer counts.
    pub fn key(&self, state: &str) -> String {
        match self {
            Self::Rule(rule) => format!("{state} rule {rule}"),
            Self::App(app) => format!("{state} app {app}"),
        }
    }

    /// The other way around.
    pub fn read(key: &str) -> Option<Self> {
        let (_, rest) = key.split_once(' ')?;
        match rest.split_once(' ')? {
            ("rule", name) => Some(Self::Rule(name.into())),
            ("app", name) => Some(Self::App(name.into())),
            _ => None,
        }
    }
}

/// What we know ourselves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Trial {
    pub subject: Subject,
    /// Never empty.
    pub items: Vec<Readiness>,
    pub found: Vec<Found>,
}

impl Trial {
    /// The worst state of all.
    pub fn state(&self) -> &'static str {
        let states = self.items.iter().map(|item| {
            let known = STATES.iter().position(|state| *state == item.state);
            known.unwrap_or(STATES.len() - 1)
        });
        STATES[states.max().unwrap_or(STATES.len() - 1)]
    }

    fn worst(&self) -> Option<&Readiness> {
        self.items.iter().find(|item| item.state == self.state())
    }

    pub fn key(&self) -> String {
        self.subject.key(self.state())
    }

    /// Changes when there is something else to judge, not with every event.
    pub fn fingerprint(&self) -> String {
        let mut parts: Vec<_> = self
            .items
            .iter()
            .map(|item| format!("{:?}", (&item.app, &item.rule, &item.state)))
            .collect();
        let found = self.found.iter();
        parts.extend(found.map(|group| format!("{:?} {:?}", group.key, group.verdict)));
        parts.sort_unstable();
        parts.insert(0, self.key());
        parts.join("\n")
    }

    /// Why it cannot start, whatever a model says.
    pub fn against(&self) -> Option<String> {
        let why = &self.worst()?.why;
        match self.state() {
            "ready" => None,
            "review" => Some("it may have found real visitors. Look at those first".into()),
            _ => Some(format!("it {why}")),
        }
    }

    /// Next to the step that starts it.
    pub fn warning(&self) -> String {
        let passed: u64 = self.found.iter().map(|group| group.passed).sum();
        let days = self.items.iter().map(|item| item.days).max().unwrap_or(0);
        let what = match &self.subject {
            Subject::Rule(_) => "this rule".to_owned(),
            Subject::App(app) => format!("every rule of {app} that is set to block"),
        };
        match passed {
            0 => format!("From then on, {what} stops requests."),
            1 => format!(
                "From then on, {what} stops requests. In the last {days} days that could have \
                 been 1 more."
            ),
            many => format!(
                "From then on, {what} stops requests. In the last {days} days that could have \
                 been {many} more."
            ),
        }
    }

    /// The answer when nothing was found, so that there is nothing to judge. Nobody is asked.
    pub fn own_answer(&self) -> Option<AdviceAnswer> {
        if self.items.iter().any(|item| item.events > 0) {
            return None;
        }
        let (verdict, summary, step) = match self.against() {
            None => {
                let days = self.items.iter().map(|item| item.days).min().unwrap_or(0);
                let summary = format!(
                    "It found nothing in {days} days, so blocking would have stopped nobody."
                );
                ("ready", summary, "start_block")
            }
            Some(why) => (
                "wait",
                format!("It found nothing so far, but it is too early to say: {why}."),
                "keep_recording",
            ),
        };
        let why = match step {
            "start_block" => "Nobody was stopped by mistake while it only recorded.",
            _ => "It needs no work. Look again in a few days.",
        };
        Some(AdviceAnswer {
            verdict: verdict.into(),
            summary,
            steps: vec![rakitra_client::AdviceStep {
                step: step.into(),
                why: why.into(),
                warning: (step == "start_block").then(|| self.warning()),
                task: None,
            }],
            ..AdviceAnswer::default()
        })
    }
}
