// SPDX-License-Identifier: AGPL-3.0-only
//! One `SecRule` or `SecAction`, read into the form it is evaluated in.

use std::path::Path;

use regex::Regex;

use crate::operator::Operator;
use crate::parser;
use crate::transform::Transform;
use crate::variables::{self, Collection};

pub(crate) struct Rule {
    pub id: u64,
    /// 1 to 5; only 1 and 2 are evaluated.
    pub phase: u8,
    pub tags: Vec<String>,
    pub links: Vec<Link>,
    pub flow: Flow,
    pub disruptive: Option<Disruptive>,
    pub log: bool,
}

/// One rule of a chain. A rule without `chain` is a chain of one.
pub(crate) struct Link {
    pub targets: Vec<Target>,
    pub operator: Operator,
    pub negated: bool,
    pub transforms: Vec<Transform>,
    pub multi_match: bool,
    pub capture: bool,
    pub variables: Vec<SetVariable>,
    pub controls: Vec<Control>,
}

#[derive(Clone)]
pub(crate) struct Target {
    pub collection: Collection,
    pub selector: Selector,
    /// `&`: the number of values instead of the values.
    pub count: bool,
    /// `!`: values that the targets before this one do not include.
    pub excluded: bool,
}

#[derive(Clone)]
pub(crate) enum Selector {
    All,
    Name(String),
    Pattern(Regex),
}

impl Selector {
    pub fn fits(&self, name: &str) -> bool {
        match self {
            Self::All => true,
            Self::Name(wanted) => wanted.eq_ignore_ascii_case(name),
            Self::Pattern(pattern) => pattern.is_match(name),
        }
    }
}

pub(crate) enum Flow {
    Next,
    Skip(usize),
    SkipAfter(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Disruptive {
    Deny,
    /// Whatever `SecDefaultAction` says.
    Block,
    Pass,
    Allow,
}

pub(crate) enum SetVariable {
    Set(String, String),
    Add(String, String),
    Subtract(String, String),
    Unset(String),
}

pub(crate) enum Control {
    EngineOff,
    RemoveById(u64, u64),
    RemoveByTag(String),
    RemoveTargetById(u64, u64, Vec<Target>),
    RemoveTargetByTag(String, Vec<Target>),
}

/// What all rules of a phase do unless they say otherwise.
#[derive(Clone, Copy)]
pub(crate) struct Defaults {
    pub deny: [bool; 2],
}

/// A rule as written, before the rules of its chain are put together.
pub(crate) struct Parsed {
    pub id: Option<u64>,
    pub phase: Option<u8>,
    pub tags: Vec<String>,
    pub link: Link,
    pub flow: Flow,
    pub disruptive: Option<Disruptive>,
    pub log: bool,
    pub chained: bool,
}

pub(crate) fn parse(
    variables: Option<&str>,
    operator: Option<&str>,
    actions: &str,
    folder: &Path,
) -> Result<Parsed, String> {
    let targets = match variables {
        Some(list) => targets(list)?,
        None => Vec::new(),
    };
    let (operator, negated) = match operator {
        Some(text) => {
            let (negated, text) = match text.strip_prefix('!') {
                Some(rest) => (true, rest),
                None => (false, text),
            };
            let (name, argument) = match text.strip_prefix('@') {
                Some(rest) => {
                    let (name, argument) = rest.split_once(' ').unwrap_or((rest, ""));
                    (name, argument.trim_start())
                }
                None => ("rx", text),
            };
            (Operator::parse(name, argument, folder)?, negated)
        }
        None => (Operator::Unconditional, false),
    };
    let mut parsed = Parsed {
        id: None,
        phase: None,
        tags: Vec::new(),
        link: Link {
            targets,
            operator,
            negated,
            transforms: Vec::new(),
            multi_match: false,
            capture: false,
            variables: Vec::new(),
            controls: Vec::new(),
        },
        flow: Flow::Next,
        disruptive: None,
        log: true,
        chained: false,
    };
    for (name, value) in parser::actions(actions) {
        match name.to_ascii_lowercase().as_str() {
            "id" => {
                parsed.id = Some(value.parse().map_err(|_| format!("invalid id {value}"))?);
            }
            "phase" => {
                parsed.phase = Some(match value.as_str() {
                    "request" => 2,
                    "response" => 4,
                    "logging" => 5,
                    number => number
                        .parse()
                        .map_err(|_| format!("invalid phase {value}"))?,
                });
            }
            "tag" => parsed.tags.push(value),
            "t" if value.eq_ignore_ascii_case("none") => parsed.link.transforms.clear(),
            "t" => parsed.link.transforms.push(
                Transform::named(&value)
                    .ok_or_else(|| format!("transformation t:{value} is not supported"))?,
            ),
            "chain" => parsed.chained = true,
            "capture" => parsed.link.capture = true,
            "multimatch" => parsed.link.multi_match = true,
            "deny" | "drop" => parsed.disruptive = Some(Disruptive::Deny),
            "block" => parsed.disruptive = Some(Disruptive::Block),
            "pass" => parsed.disruptive = Some(Disruptive::Pass),
            "allow" => parsed.disruptive = Some(Disruptive::Allow),
            "log" => parsed.log = true,
            "nolog" => parsed.log = false,
            "skip" => {
                parsed.flow =
                    Flow::Skip(value.parse().map_err(|_| format!("invalid skip {value}"))?);
            }
            "skipafter" => parsed.flow = Flow::SkipAfter(value),
            "setvar" => {
                if let Some(variable) = set_variable(&value) {
                    parsed.link.variables.push(variable);
                }
            }
            "ctl" => {
                if let Some(control) = control(&value)? {
                    parsed.link.controls.push(control);
                }
            }
            // Describe the rule, or concern logs and collections that are kept elsewhere.
            "msg" | "severity" | "logdata" | "ver" | "rev" | "maturity" | "accuracy"
            | "auditlog" | "noauditlog" | "status" | "initcol" | "expirevar" | "setuid"
            | "setsid" | "setenv" | "sanitisearg" | "sanitisematched" => {}
            _ => return Err(format!("action {name} is not supported")),
        }
    }
    Ok(parsed)
}

pub(crate) fn targets(list: &str) -> Result<Vec<Target>, String> {
    variables::split(list)
        .into_iter()
        .map(|item| {
            let mut rest = item.trim();
            let excluded = rest.strip_prefix('!').map(|r| rest = r).is_some();
            let count = rest.strip_prefix('&').map(|r| rest = r).is_some();
            let (name, selector) = rest.split_once(':').unwrap_or((rest, ""));
            let collection = Collection::named(name)
                .ok_or_else(|| format!("variable {name} is not supported"))?;
            let selector = selector.trim_matches('\'');
            let selector = if selector.is_empty() || collection == Collection::Xml {
                Selector::All
            } else if let Some(pattern) = selector
                .strip_prefix('/')
                .and_then(|rest| rest.strip_suffix('/'))
            {
                Selector::Pattern(
                    Regex::new(&format!("(?i){pattern}"))
                        .map_err(|_| format!("the variable pattern {selector} cannot be used"))?,
                )
            } else {
                Selector::Name(selector.to_owned())
            };
            Ok(Target {
                collection,
                selector,
                count,
                excluded,
            })
        })
        .collect()
}

fn set_variable(text: &str) -> Option<SetVariable> {
    let text = text.trim_matches('\'');
    let (unset, text) = match text.strip_prefix('!') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (name, value) = text.split_once('=').unwrap_or((text, "1"));
    // Only the collection of the transaction lives long enough to matter here.
    let name = name.trim();
    let name = name
        .get(..3)
        .filter(|start| start.eq_ignore_ascii_case("tx."))
        .map(|_| name[3..].to_ascii_lowercase())?;
    Some(if unset {
        SetVariable::Unset(name)
    } else if let Some(amount) = value.strip_prefix('+') {
        SetVariable::Add(name, amount.to_owned())
    } else if let Some(amount) = value.strip_prefix('-') {
        SetVariable::Subtract(name, amount.to_owned())
    } else {
        SetVariable::Set(name, value.to_owned())
    })
}

fn control(text: &str) -> Result<Option<Control>, String> {
    let (name, value) = text.split_once('=').unwrap_or((text, ""));
    let range = |text: &str| {
        let (from, to) = text.split_once('-').unwrap_or((text, text));
        match (from.trim().parse(), to.trim().parse()) {
            (Ok(from), Ok(to)) => Ok((from, to)),
            _ => Err(format!("invalid ctl:{name}={value}")),
        }
    };
    Ok(match name.to_ascii_lowercase().as_str() {
        "ruleengine" if value.eq_ignore_ascii_case("off") => Some(Control::EngineOff),
        "ruleremovebyid" => {
            let (from, to) = range(value)?;
            Some(Control::RemoveById(from, to))
        }
        "ruleremovebytag" => Some(Control::RemoveByTag(value.to_owned())),
        "ruleremovetargetbyid" | "ruleremovetargetbytag" => {
            let (which, target) = value
                .split_once(';')
                .ok_or_else(|| format!("ctl:{name} needs a variable"))?;
            let targets = targets(target)?;
            if name.to_ascii_lowercase().ends_with("byid") {
                let (from, to) = range(which)?;
                Some(Control::RemoveTargetById(from, to, targets))
            } else {
                Some(Control::RemoveTargetByTag(which.to_owned(), targets))
            }
        }
        // Bodies are read according to their type already; the rest concerns logging.
        "ruleengine"
        | "requestbodyprocessor"
        | "forcerequestbodyvariable"
        | "auditengine"
        | "auditlogparts"
        | "requestbodyaccess"
        | "responsebodyaccess" => None,
        _ => return Err(format!("ctl:{name} is not supported")),
    })
}
