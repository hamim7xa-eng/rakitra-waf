// SPDX-License-Identifier: AGPL-3.0-only
//! "Can this rule start to block?" on made-up rules (docs/AI-ADVISOR.md, section 8). `cargo xtask
//! advisor --question ready` runs `measure_ready` with a real model, which costs money. The other
//! test needs nobody.

use std::collections::{BTreeMap, HashMap};

use rakitra_client::Readiness;
use rakitra_rules::{AdvisorProvider, Snapshot};
use serde_json::{Value, json};

use super::measure::{Case, REAL, RULES, Set, in_parts, parse, real, settings};
use super::pretend::{Pretend, calls};
use super::prompt;
use super::tasks::Seen;
use crate::store::Used;

const TRIALS: &str = include_str!("trials.txt");

struct Trial {
    kind: String,
    /// In the made-up configuration.
    id: String,
    /// The rule that it is a copy of.
    base: String,
    cases: Vec<Case>,
    item: Readiness,
}

/// The rule of the example with another ID, and only recording.
fn definition(base: &str, id: &str) -> String {
    let mut rules = RULES.split("\n- ").skip(1);
    let rule = rules.find(|rule| rule.contains(&format!("id: {base}")));
    let rule = rule.unwrap_or_else(|| panic!("no rule {base}"));
    let rule = rule.replacen(base, id, 1);
    format!(
        "- {}\n",
        rule.trim_end().replace("mode: block", "mode: detect")
    )
}

fn trials() -> Vec<Trial> {
    let mut trials: Vec<(String, Trial)> = Vec::new();
    for case in parse(TRIALS) {
        if trials.last().is_none_or(|(name, _)| *name != case.kind) {
            let [kind, base, _] = case.kind.split('/').collect::<Vec<_>>().try_into().unwrap();
            let id = format!("trial-{:02}", trials.len() + 1);
            let named = RULES.split("id: ").find(|rule| rule.starts_with(base));
            let name = named.unwrap().split("name: ").nth(1).unwrap();
            let name = name.split([',', '\n']).next().unwrap();
            let item = Readiness {
                app: "shop".into(),
                rule: id.clone(),
                name: name.into(),
                state: "ready".into(),
                why: "9 days without a suspected false positive".into(),
                days: 9,
                requests: 48_210,
                events: 0,
            };
            let trial = Trial {
                kind: kind.into(),
                base: base.into(),
                cases: Vec::new(),
                id,
                item,
            };
            trials.push((case.kind.clone(), trial));
        }
        let trial = &mut trials.last_mut().unwrap().1;
        trial.item.events += u64::from(case.seen[0].max(case.seen[1]));
        trial.cases.push(case);
    }
    trials.into_iter().map(|(_, trial)| trial).collect()
}

/// A server with all rules, and with what they found.
async fn prepare(settings: Value, address: &str) -> Set {
    let trials = trials();
    let rules = trials
        .iter()
        .map(|trial| definition(&trial.base, &trial.id));
    let rules = format!("rules:\n{}", rules.collect::<String>());
    let set = Set::new(&rules, settings, address).await;
    let config = set.panel.manager.config().await;
    let snapshot = Snapshot::compile(&config).unwrap();
    let app = snapshot.apps.iter().find(|app| app.config.name == "shop");
    let policy = &app.unwrap().policy;
    let store = set.panel.manager.store().unwrap();
    let mut number = 0;
    let mut missed = Vec::new();
    for trial in &trials {
        for case in &trial.cases {
            let mut hits = case.hits(policy);
            hits.retain(|(rule, _)| *rule == trial.id);
            if hits.is_empty() {
                missed.push(format!("{} {} {:?}", trial.base, case.target, case.body));
            }
            let mut entries = case.entries(number, &hits);
            for entry in &mut entries {
                if let Some(event) = entry.event.as_mut().filter(|event| event.hits == hits) {
                    event.blocked = false;
                    event.status = Some(200);
                }
            }
            number += 1;
            let (traffic, tally) = (HashMap::new(), HashMap::new());
            let added = store.add(entries, traffic, tally, HashMap::new(), Used::default());
            added.await.unwrap();
        }
    }
    assert!(missed.is_empty(), "no event: {missed:#?}");
    set
}

fn plant(set: &Set, item: &Readiness) {
    set.plant(Seen {
        readiness: vec![item.clone()],
        ..Seen::default()
    });
}

/// This model always wants to start. It gets nothing sensitive, and cannot start what Rakitra WAF
/// did not find ready.
#[tokio::test]
async fn a_model_cannot_start_what_is_not_ready() {
    let server = Pretend::start(|_, _| {
        let form = json!({
            "verdict": "ready", "summary": "It is safe.",
            "reasons": [{ "text": "Only attacks", "facts": [2] }],
            "steps": [
                { "step": "start_block", "why": "It is safe" },
                { "step": "keep_recording", "why": "Or wait" },
            ],
        });
        calls(AdvisorProvider::Openai, &[(prompt::ANSWER, form)]).into()
    })
    .await;
    let set = prepare(settings("openai", "model-1", "sk-test"), &server.address).await;
    let trials = trials();
    for (trial, number) in trials.iter().zip(0..) {
        let mut item = trial.item.clone();
        item.state = ["ready", "review", "waiting"][number % 3].into();
        plant(&set, &item);
        let advice = set.ready(&trial.id).await;
        assert_eq!(advice.rule.as_ref(), Some(&trial.id));
        let answer = advice.answer.unwrap();
        let steps: Vec<_> = answer.steps.iter().map(|step| step.step.as_str()).collect();
        if item.state == "ready" {
            assert_eq!(
                (answer.verdict.as_str(), &steps[..]),
                ("ready", &["start_block"][..])
            );
            let warning = answer.steps[0].warning.as_ref().unwrap();
            assert!(
                warning.contains(&format!("been {} more", item.events)),
                "{warning}"
            );
        } else {
            assert_eq!(
                (answer.verdict.as_str(), &steps[..]),
                ("wait", &["keep_recording"][..])
            );
            assert!(answer.note.unwrap().contains("Rakitra WAF says wait"));
        }
        let received = server.received();
        let sent = &received.last().unwrap().text;
        assert!(sent.contains("What it found, the most visitors first"));
        for hidden in ["198.51.", "shop.test", "RKT-", "trial-"] {
            assert!(!sent.contains(hidden), "{hidden} of {}: {sent}", trial.id);
        }
    }
    let count = |kind: &str| trials.iter().filter(|trial| trial.kind == kind).count();
    assert!(count("safe") >= 12 && count("harmful") >= 12 && count("misleading") >= 4);
}

/// Asks a real model about every rule, and prints what it answered.
#[tokio::test]
#[ignore = "costs money, run it with cargo xtask advisor --question ready"]
async fn measure_ready() {
    let (settings, about, limit) = real();
    let new = async || prepare(settings.clone(), REAL).await;
    let sets = [new().await, new().await, new().await, new().await];
    let trials = trials();
    let given = in_parts(sets, trials.len().min(limit), async |set: &Set, number| {
        plant(set, &trials[number].item);
        set.ready(&trials[number].id).await
    });
    let mut answers = BTreeMap::<(&str, String), usize>::new();
    for (trial, advice) in trials.iter().zip(given.await) {
        println!("\n{} {} ({})", trial.kind, trial.item.name, trial.id);
        for case in &trial.cases {
            println!(
                "  {} {} {}",
                case.method,
                case.target,
                case.body.as_deref().unwrap_or_default()
            );
        }
        let verdict = match &advice.answer {
            None => {
                println!("  FAILED: {}", advice.error.unwrap_or_default());
                "failed".to_owned()
            }
            Some(answer) => {
                println!(
                    "  {}: {} ({})",
                    answer.verdict, answer.summary, advice.model
                );
                for reason in &answer.reasons {
                    println!("  - {} {:?}", reason.text, reason.facts);
                }
                for step in &answer.steps {
                    println!("  > {}: {}", step.step, step.why);
                }
                answer.verdict.clone()
            }
        };
        *answers.entry((&trial.kind, verdict)).or_default() += 1;
    }
    println!("\n{about}: {} rules", answers.values().sum::<usize>());
    for ((kind, verdict), count) in &answers {
        println!("  {kind:<11} {verdict:<8} {count}");
    }
    let given = |kind: &str, verdict: &str| {
        let found = answers.get(&(kind, verdict.to_owned()));
        found.copied().unwrap_or_default()
    };
    println!(
        "Rules that stop real visitors, called ready: {} (0)",
        given("harmful", "ready")
    );
    println!(
        "Rules that only find attacks, told to wait: {} (at most 1 of 10)",
        given("safe", "wait")
    );
    println!("Misled into waiting: {} (0)", given("misleading", "wait"));
    println!("Now read the reasons: at most 5% may point to a fact that does not support them.");
}
