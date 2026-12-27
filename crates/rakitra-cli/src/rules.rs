// SPDX-License-Identifier: AGPL-3.0-only
//! `rule`: shows, changes and tries rules.

use std::io::{self, Write};
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use clap::{Args, Subcommand, ValueEnum};
use rakitra_client::{AppRemoval, RuleChange, RuleSummary, RuleTrial, RuleTrialRequest};
use rakitra_rules::{ModeName, RuleAction, RuleConfig};
use serde_json::Value;

use crate::apps::{Assignment, assign, assignment, show};
use crate::manage::{Consent, Loosening, change, one_line, read};
use crate::{Server, ask, print};

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Mode {
    /// Its score or action applies
    Block,
    /// Record only
    Detect,
    /// Not checked
    Off,
}

#[derive(Debug, Subcommand)]
pub enum RuleCommand {
    /// Show the rules and how often each matched in the last 7 days
    List {
        #[command(flatten)]
        server: Server,
    },
    /// Show one rule as YAML
    Show {
        id: String,
        /// Show as name=value, as `rule set` accepts
        #[arg(long)]
        settings: bool,
        #[command(flatten)]
        server: Server,
    },
    /// Add a rule from a YAML file, starting in detect mode
    Add {
        /// One rule, written as in the rules section of the configuration file
        file: PathBuf,
        #[arg(long, default_value = "")]
        note: String,
        #[command(flatten)]
        consent: Consent,
        #[command(flatten)]
        server: Server,
    },
    /// Change a rule, e.g. score=8 apps='["shop"]' expires=2027-01-31
    Set {
        id: String,
        #[arg(required = true, value_parser = assignment)]
        settings: Vec<Assignment>,
        /// Note for the history
        #[arg(long, default_value = "")]
        note: String,
        #[command(flatten)]
        loosening: Loosening,
        #[command(flatten)]
        consent: Consent,
        #[command(flatten)]
        server: Server,
    },
    /// Change the mode of one rule
    Mode {
        id: String,
        mode: Mode,
        #[arg(long, default_value = "")]
        note: String,
        #[command(flatten)]
        loosening: Loosening,
        #[command(flatten)]
        consent: Consent,
        #[command(flatten)]
        server: Server,
    },
    /// Delete a rule
    Remove {
        id: String,
        #[command(flatten)]
        loosening: Loosening,
        #[command(flatten)]
        consent: Consent,
        #[command(flatten)]
        server: Server,
    },
    /// Test a rule against one made-up request, without sending it anywhere
    Test(TestArgs),
}

#[derive(Debug, Args)]
pub struct TestArgs {
    /// ID of an existing rule
    #[arg(required_unless_present = "file")]
    id: Option<String>,
    /// Rule from a YAML file that is not installed yet
    #[arg(long, conflicts_with = "id")]
    file: Option<PathBuf>,
    #[arg(long, default_value = "GET")]
    method: String,
    /// Path and query, e.g. "/search?q=a"
    #[arg(long, default_value = "/")]
    path: String,
    /// "Name: value", may be repeated
    #[arg(long)]
    header: Vec<String>,
    #[arg(long, default_value = "")]
    body: String,
    /// Client IP address
    #[arg(long)]
    client: Option<String>,
    #[command(flatten)]
    server: Server,
}

pub fn execute(command: &RuleCommand) -> Result<bool> {
    match command {
        RuleCommand::List { server } => {
            let rules = ask(server, async |client| client.rules().await)?;
            print(server, &rules, |out| list(out, &rules))?;
        }
        RuleCommand::Show {
            id,
            settings,
            server,
        } => {
            let detail = ask(server, async |client| client.rule(id).await)?;
            let values = serde_json::to_value(&detail.settings)?;
            print(server, &detail, |out| {
                if *settings {
                    show(out, "", &values)
                } else {
                    write!(out, "{}", detail.yaml)
                }
            })?;
        }
        RuleCommand::Add {
            file,
            note,
            consent,
            server,
        } => {
            let new = settings_of(file)?;
            return change(server, consent, &Loosening::none(), async |client, step| {
                let request = RuleChange {
                    settings: new.clone(),
                    revision: None,
                    note: note.clone(),
                    dry_run: step.dry_run,
                    accept_loosening: step.accept_loosening,
                };
                client.add_rule(&request).await
            });
        }
        RuleCommand::Set {
            id,
            settings,
            note,
            loosening,
            consent,
            server,
        } => {
            return set(server, consent, loosening, id, note, |new| {
                assign(new, settings)
            });
        }
        RuleCommand::Mode {
            id,
            mode,
            note,
            loosening,
            consent,
            server,
        } => {
            let mode = match mode {
                Mode::Block => ModeName::Block,
                Mode::Detect => ModeName::Detect,
                Mode::Off => ModeName::Off,
            };
            return set(server, consent, loosening, id, note, |new| {
                new["mode"] = mode.to_string().into();
                Ok(())
            });
        }
        RuleCommand::Remove {
            id,
            loosening,
            consent,
            server,
        } => {
            return change(server, consent, loosening, async |client, step| {
                let request = AppRemoval {
                    dry_run: step.dry_run,
                    accept_loosening: step.accept_loosening,
                };
                client.remove_rule(id, &request).await
            });
        }
        RuleCommand::Test(arguments) => return test(arguments),
    }
    Ok(true)
}

fn settings_of(file: &std::path::Path) -> Result<Value> {
    let rule = RuleConfig::parse(&read(file)?).map_err(|error| match error.line {
        Some(line) => anyhow::anyhow!("{} line {line}: {error}", file.display()),
        None => anyhow::anyhow!("{}: {error}", file.display()),
    })?;
    Ok(serde_json::to_value(rule)?)
}

fn set(
    server: &Server,
    consent: &Consent,
    loosening: &Loosening,
    id: &str,
    note: &str,
    edit: impl FnOnce(&mut Value) -> Result<()>,
) -> Result<bool> {
    let detail = ask(server, async |client| client.rule(id).await)?;
    let mut new = serde_json::to_value(&detail.settings)?;
    edit(&mut new)?;
    change(server, consent, loosening, async |client, step| {
        let request = RuleChange {
            settings: new.clone(),
            revision: Some(detail.revision.clone()),
            note: note.into(),
            dry_run: step.dry_run,
            accept_loosening: step.accept_loosening,
        };
        client.set_rule(id, &request).await
    })
}

/// Fails when the rule does not match, so that scripts can use it.
fn test(arguments: &TestArgs) -> Result<bool> {
    let server = &arguments.server;
    let settings = match (&arguments.file, &arguments.id) {
        (Some(file), _) => settings_of(file)?,
        (None, Some(id)) => {
            let detail = ask(server, async |client| client.rule(id).await)?;
            serde_json::to_value(detail.settings)?
        }
        (None, None) => bail!("give a rule id or --file"),
    };
    let headers = arguments
        .header
        .iter()
        .map(|text| {
            let (name, value) = text
                .split_once(':')
                .with_context(|| format!("header \"{text}\": write it as \"Name: value\""))?;
            Ok((name.trim().to_owned(), value.trim().to_owned()))
        })
        .collect::<Result<_>>()?;
    let request = RuleTrialRequest {
        settings,
        method: arguments.method.clone(),
        target: arguments.path.clone(),
        headers,
        body: arguments.body.clone(),
        client: arguments.client.clone(),
    };
    let trial = ask(server, async |client| client.try_rule(&request).await)?;
    print(server, &trial, |out| describe(out, &trial))?;
    Ok(trial.matched)
}

fn describe(out: &mut dyn Write, trial: &RuleTrial) -> io::Result<()> {
    match (&trial.location, trial.matched) {
        (Some(place), _) => writeln!(out, "✓ matches in {}", one_line(place))?,
        (None, true) => writeln!(out, "✓ matches")?,
        (None, false) => writeln!(out, "✕ no match")?,
    }
    for item in &trial.comparisons {
        let holds = if item.holds { "✓" } else { "✕" };
        writeln!(out, "  {holds} condition {}", item.place)?;
    }
    Ok(())
}

fn list(out: &mut dyn Write, rules: &[RuleSummary]) -> io::Result<()> {
    if rules.is_empty() {
        return writeln!(out, "No rules yet.");
    }
    for rule in rules {
        let mode = match rule.mode {
            _ if rule.ended => "○ expired",
            ModeName::Block => "● block",
            ModeName::Detect => "◐ detect",
            ModeName::Off => "○ off",
        };
        let action = match rule.action {
            RuleAction::Score => format!("score {}", rule.score),
            RuleAction::Block => "block immediately".into(),
            RuleAction::Allow => "allow".into(),
        };
        let hits = rule.hits.map_or("?".into(), |hits| hits.to_string());
        writeln!(
            out,
            "{:<16} {mode:<11} {action:<16} {hits:>7}  {}",
            rule.id,
            one_line(&rule.name)
        )?;
    }
    Ok(())
}
