// SPDX-License-Identifier: AGPL-3.0-only
//! Checks the answer of a language model (EZ-13). A model can be wrong, and the requests it reads
//! are written by attackers, so what weakens protection is decided by facts that we look up.

use rakitra_client::{AdviceAnswer, AdviceReason, AdviceStep, Fact, KnownAs};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::prompt::{READY_STEPS, STEPS, whole};
use super::ready::{Subject, Trial};
use super::tasks::{self, Rank, Tasks};
use crate::access::{Caller, Scope};

const VERDICTS: [&str; 3] = ["attack", "visitor", "unsure"];
const READY_VERDICTS: [&str; 3] = ["ready", "wait", "unsure"];
const MOST_REASONS: usize = 4;
const MOST_STEPS: usize = 5;
/// Some more than the model is told, because it cannot count letters.
const LONGEST_SUMMARY: usize = 700;
const LONGEST_TEXT: usize = 450;
/// Fewer visitors than this say little about whether it is a mistake.
const FEW: u64 = 3;

/// The form that a model fills in.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Form {
    verdict: String,
    summary: String,
    reasons: Vec<Reason>,
    steps: Vec<Step>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Reason {
    text: String,
    facts: Vec<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    step: String,
    why: String,
}

/// What we know ourselves about the event.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Ground {
    /// Whether a setting stopped it, such as a limit, and no rule about attacks.
    pub setting: bool,
    /// Whether the IP is known.
    pub client: bool,
    /// Other rules that the same visitor triggered in the last 7 days.
    pub other_rules: u64,
    /// Visitors who sent something similar.
    pub visitors: u64,
    /// Whether a person called similar events an attack before.
    pub known_attack: bool,
    /// For our own warnings.
    pub app: String,
    pub path: String,
    pub place: String,
}

/// Whether this comes from a setting. The panel has the same list in `events.ts`.
pub(super) fn is_setting(rule: &str) -> bool {
    ["access-", "rate:", "login:", "bot:"]
        .iter()
        .any(|start| rule.starts_with(start))
        || rule == "limit"
}

/// `query:note` in words.
pub(super) fn place(location: &str) -> String {
    let (source, name) = location.split_once(':').unwrap_or((location, ""));
    match (source, name) {
        ("query" | "body" | "header" | "cookie", name) if !name.is_empty() => {
            format!("the value \"{name}\"")
        }
        ("path", _) => "the address of the page".into(),
        ("filename" | "file", _) => "the uploaded file".into(),
        _ => "a part of the request".into(),
    }
}

/// Reads a form with a verdict. The steps still have to be checked.
fn read(
    input: &Value,
    facts: &[Fact],
    verdicts: &[&str],
) -> Result<(AdviceAnswer, Vec<Step>), &'static str> {
    let form: Form = serde_json::from_value(whole(input.clone()))
        .map_err(|_| "The form is not complete, or has fields that do not exist.")?;
    if !verdicts.contains(&form.verdict.as_str()) {
        return Err("This verdict does not exist.");
    }
    if form.reasons.len() > MOST_REASONS || form.steps.len() > MOST_STEPS {
        return Err("There are too many reasons or steps.");
    }
    let texts = form.reasons.iter().map(|reason| &reason.text);
    let mut texts = texts.chain(form.steps.iter().map(|step| &step.why));
    if form.summary.chars().count() > LONGEST_SUMMARY
        || texts.any(|text| text.chars().count() > LONGEST_TEXT)
    {
        return Err("A text is too long.");
    }
    let summary = plain(&form.summary);
    if summary.is_empty() {
        return Err("The summary is empty.");
    }
    let exists = |number: &u32| facts.iter().any(|fact| fact.number == *number);
    let mut reasons = Vec::new();
    for reason in form.reasons {
        let mut numbers = reason.facts;
        numbers.retain(exists);
        numbers.sort_unstable();
        numbers.dedup();
        let text = plain(&reason.text);
        // Without a fact it is only a claim.
        if !numbers.is_empty() && !text.is_empty() {
            reasons.push(AdviceReason {
                text,
                facts: numbers,
            });
        }
    }
    let mut verdict = form.verdict;
    let mut note = None;
    if reasons.is_empty() && verdict != "unsure" {
        verdict = "unsure".into();
        note = Some(
            "The model gave no reason that points to a fact, so its answer counts as \"not sure\"."
                .to_owned(),
        );
    }
    let answer = AdviceAnswer {
        verdict,
        summary,
        reasons,
        steps: Vec::new(),
        note,
    };
    Ok((answer, form.steps))
}

/// The answer as it is stored, or what is wrong with the form.
pub(super) fn check(
    input: &Value,
    facts: &[Fact],
    ground: &Ground,
) -> Result<AdviceAnswer, &'static str> {
    let (mut answer, steps) = read(input, facts, &VERDICTS)?;
    for step in steps {
        let known = STEPS.contains(&step.step.as_str());
        if !known || answer.steps.iter().any(|other| other.step == step.step) {
            continue;
        }
        if !fits(&step.step, &answer.verdict, ground) {
            continue;
        }
        if step.step == "let_through"
            && let Some(reason) = overruled(ground)
        {
            answer.note = Some(reason);
            continue;
        }
        answer.steps.push(AdviceStep {
            why: plain(&step.why),
            warning: warning(&step.step, ground),
            step: step.step,
            task: None,
        });
    }
    Ok(answer)
}

/// Whether a rule can start to block. A model can only be more careful than we are.
pub(super) fn check_ready(
    input: &Value,
    facts: &[Fact],
    trial: &Trial,
) -> Result<AdviceAnswer, &'static str> {
    let (mut answer, steps) = read(input, facts, &READY_VERDICTS)?;
    if answer.verdict == "ready"
        && let Some(why) = trial.against()
    {
        answer.verdict = "wait".into();
        answer.note = Some(format!(
            "The model said that it can start to block. Rakitra WAF says wait: {why}."
        ));
    }
    let ready = answer.verdict == "ready";
    for step in steps {
        let fits = match step.step.as_str() {
            "start_block" => ready,
            "check_mistakes" | "keep_recording" => !ready,
            // The page for it changes one rule.
            _ => matches!(trial.subject, Subject::Rule(_)),
        };
        let known = READY_STEPS.contains(&step.step.as_str());
        if !known || !fits || answer.steps.iter().any(|other| other.step == step.step) {
            continue;
        }
        answer.steps.push(AdviceStep {
            why: plain(&step.why),
            warning: (step.step == "start_block").then(|| trial.warning()),
            step: step.step,
            task: None,
        });
    }
    Ok(answer)
}

/// The form for "What should I do first?".
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Choice {
    summary: String,
    steps: Vec<Chosen>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Chosen {
    task: usize,
    why: String,
    facts: Vec<u32>,
}

/// What to do first. The model chooses among our tasks. What is urgent stays first, whatever it
/// says, because an attacker may have written a part of what it read.
pub(super) fn check_next(
    input: &Value,
    facts: &[Fact],
    tasks: &Tasks,
) -> Result<AdviceAnswer, &'static str> {
    let form: Choice = serde_json::from_value(whole(input.clone()))
        .map_err(|_| "The form is not complete, or has fields that do not exist.")?;
    if form.steps.len() > MOST_STEPS {
        return Err("There are too many steps.");
    }
    let mut texts = form.steps.iter().map(|step| &step.why);
    if form.summary.chars().count() > LONGEST_SUMMARY
        || texts.any(|text| text.chars().count() > LONGEST_TEXT)
    {
        return Err("A text is too long.");
    }
    // The person never sees the numbers of the tasks.
    let titles = tasks.list.iter().zip(1..).map(|(task, number)| KnownAs {
        alias: format!("task {number}"),
        name: format!("\"{}\"", task.title),
    });
    let titles: Vec<_> = titles.collect();
    let words = |text: &str| named(&plain(text), &titles);
    let summary = words(&form.summary);
    if summary.is_empty() {
        return Err("The summary is empty.");
    }
    let mut chosen: Vec<(&tasks::Task, AdviceStep)> = Vec::new();
    for step in form.steps {
        let task = step.task.checked_sub(1).and_then(|at| tasks.list.get(at));
        let Some(task) = task.filter(|task| chosen.iter().all(|(other, _)| other != task)) else {
            continue;
        };
        let mut numbers = step.facts;
        numbers.retain(|number| facts.iter().any(|fact| fact.number == *number));
        numbers.sort_unstable();
        numbers.dedup();
        let why = words(&step.why);
        // Without a fact it is only a claim, so our own reason is used.
        let step = if numbers.is_empty() || why.is_empty() {
            task.advice(task.why.clone(), Vec::new())
        } else {
            task.advice(why, numbers)
        };
        chosen.push((task, step));
    }
    if chosen.is_empty() {
        return Err("Choose at least one task of fact 1, by its number.");
    }
    let mut notes = Vec::new();
    let urgent = tasks.list.iter().filter(|task| task.rank == Rank::Now);
    let missing = urgent.filter(|task| chosen.iter().all(|(other, _)| other != task));
    let missing: Vec<_> = missing.collect();
    if !chosen.is_sorted_by_key(|(task, _)| task.rank) {
        notes.push("Rakitra WAF moved what is urgent to the top.".to_owned());
    }
    if !missing.is_empty() {
        let what = match missing.len() {
            1 => "1 thing".to_owned(),
            many => format!("{many} things"),
        };
        notes.push(format!(
            "The model left out {what} to fix now. Rakitra WAF added it."
        ));
    }
    let added = missing.into_iter();
    chosen.extend(added.map(|task| (task, task.advice(task.why.clone(), Vec::new()))));
    chosen.sort_by_key(|(task, _)| task.rank);
    let left_out = chosen.iter().skip(MOST_STEPS);
    let left_out = left_out.filter(|(task, _)| task.rank == Rank::Now).count();
    if left_out > 0 {
        notes.push(format!(
            "There is more to fix now, besides these steps: {left_out}. Ask again when they are \
             done."
        ));
    }
    notes.extend(for_others(tasks));
    chosen.truncate(MOST_STEPS);
    Ok(AdviceAnswer {
        summary,
        steps: chosen.into_iter().map(|(_, step)| step).collect(),
        note: (!notes.is_empty()).then(|| notes.join(" ")),
        ..AdviceAnswer::default()
    })
}

/// Someone who cannot fix it can still tell an admin.
fn for_others(tasks: &Tasks) -> Option<String> {
    (tasks.for_others > 0).then(|| {
        format!(
            "Your account cannot change everything. Tell an admin that there is more to fix now: {}.",
            tasks.for_others
        )
    })
}

/// The answer when there is nothing to choose from. Nobody is asked.
pub(super) fn nothing(tasks: &Tasks) -> AdviceAnswer {
    AdviceAnswer {
        summary: "There is nothing that you have to do now.".into(),
        note: for_others(tasks),
        ..AdviceAnswer::default()
    }
}

fn fits(step: &str, verdict: &str, ground: &Ground) -> bool {
    match step {
        "let_through" => verdict != "attack" && !ground.setting,
        "open_setting" => verdict != "attack" && ground.setting,
        "mark_attack" => verdict != "visitor" && !ground.setting,
        "block_ip" => verdict == "attack" && ground.client,
        _ => true,
    }
}

/// Why this is not let through, whatever the model says.
fn overruled(ground: &Ground) -> Option<String> {
    if ground.known_attack {
        return Some(
            "The model suggested to let this through. It is not offered, because someone in your \
             team called similar requests an attack."
                .into(),
        );
    }
    let rules = match ground.other_rules {
        0 => return None,
        1 => "another rule".into(),
        many => format!("{many} other rules"),
    };
    Some(format!(
        "The model suggested to let this through. It is not offered, because the same visitor also \
         triggered {rules}."
    ))
}

/// Our own words next to a step.
fn warning(step: &str, ground: &Ground) -> Option<String> {
    let Ground {
        app, path, place, ..
    } = ground;
    match step {
        "let_through" => {
            let who = match ground.visitors {
                0 | 1 => "Only 1 visitor sent something like this.".to_owned(),
                few if few < FEW => format!("Only {few} visitors sent something like this."),
                many => format!("{many} visitors sent something like this."),
            };
            Some(format!(
                "This makes protection weaker: {place} on {path} is no longer checked for this. \
                 {who}"
            ))
        }
        "open_setting" => Some(format!(
            "This makes protection weaker for every visitor of {app}, not only for this one."
        )),
        "block_ip" => Some(
            "Everyone who shares this IP, such as an office or a mobile network, is blocked too."
                .into(),
        ),
        _ => None,
    }
}

/// Whether this person can take a step. The server checks it again when they do. `whole` says that
/// it is about an application, and not about a rule.
pub(super) fn may(step: &AdviceStep, whole: bool, caller: &Caller) -> bool {
    if let Some(task) = &step.task {
        return caller.permit(tasks::scope_of(&step.step, task)).is_ok();
    }
    let scope = match step.step.as_str() {
        "let_through" => Scope::ExceptionsWrite,
        "mark_attack" => Scope::EventsWrite,
        "block_ip" | "open_setting" => Scope::AccessWrite,
        "start_block" if whole => Scope::AppsMode,
        "start_block" => Scope::ConfigWrite,
        "try_replay" => Scope::Replay,
        _ => return true,
    };
    caller.permit(scope).is_ok()
}

/// One line of ordinary text: no addresses to click, no marks of a layout, nothing invisible.
pub(super) fn plain(text: &str) -> String {
    let shown = |c: char| match c {
        '\u{ad}'
        | '\u{200b}'..='\u{200f}'
        | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{2069}'
        | '\u{feff}' => None,
        '`' | '*' | '<' | '>' => None,
        c if c.is_control() => Some(' '),
        c => Some(c),
    };
    let text: String = text.chars().filter_map(shown).collect();
    let words = text.split_whitespace().map(|word| {
        let lower = word.to_ascii_lowercase();
        if lower.contains("://") || lower.contains("www.") || lower.contains("](") {
            "[link]"
        } else {
            word
        }
    });
    words.collect::<Vec<_>>().join(" ")
}

/// Puts the real names back, for the person who may see them.
pub(super) fn named(text: &str, names: &[KnownAs]) -> String {
    let lower = text.to_ascii_lowercase();
    let mut output = String::with_capacity(text.len());
    let mut position = 0;
    while position < text.len() {
        let rest = &lower[position..];
        let before = output.chars().next_back();
        let found = names.iter().find(|known| {
            let after = rest.strip_prefix(known.alias.as_str());
            // `visitor 1` is not the beginning of `visitor 12`.
            after.is_some_and(|after| !after.starts_with(|c: char| c.is_ascii_alphanumeric()))
                && !before.is_some_and(char::is_alphanumeric)
        });
        if let Some(known) = found {
            position += known.alias.len();
            if output.ends_with('[') && text[position..].starts_with(']') {
                output.pop();
                position += 1;
            }
            output.push_str(&known.name);
        } else if let Some(next) = text[position..].chars().next() {
            output.push(next);
            position += next.len_utf8();
        }
    }
    output
}
