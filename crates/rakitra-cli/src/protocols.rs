// SPDX-License-Identifier: AGPL-3.0-only
//! Rule sets, feeds and API schemas.

use std::io::{self, Write};
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Subcommand;
use rakitra_client::Feeds;
use rakitra_rules::{ModeName, RuleSetConfig};

use crate::{Server, ask, print};

#[derive(Debug, Subcommand)]
pub enum FeedCommand {
    /// Available and installed threat feeds and virtual patches
    List {
        #[command(flatten)]
        server: Server,
    },
    /// Download a virtual patch package and check its signature, without installing
    Check {
        #[command(flatten)]
        server: Server,
    },
    /// Install one virtual patch
    Apply {
        id: String,
        /// Block right away. Without this it only records
        #[arg(long)]
        block: bool,
        #[command(flatten)]
        server: Server,
    },
    /// Remove one virtual patch
    Remove {
        id: String,
        #[command(flatten)]
        server: Server,
    },
}

#[derive(Debug, Subcommand)]
pub enum RuleSetCommand {
    /// Rule sets used by the server, and lines that are not supported
    List {
        #[command(flatten)]
        server: Server,
    },
    /// Check ModSecurity or CRS rules on this computer before using them
    Check {
        path: PathBuf,
        #[arg(long, default_value_t = 1)]
        paranoia: u8,
    },
}

#[derive(Debug, Subcommand)]
pub enum SchemaCommand {
    /// Schema learned from requests, in OpenAPI form
    Show {
        name: String,
        #[command(flatten)]
        server: Server,
    },
    /// Save a schema you have reviewed, for api.schema.file
    Approve {
        name: String,
        /// The edited document. Without this, what was learned is saved as is
        #[arg(long)]
        file: Option<PathBuf>,
        #[command(flatten)]
        server: Server,
    },
}

pub(crate) fn feed(command: &FeedCommand) -> Result<()> {
    let (server, feeds) = match command {
        FeedCommand::List { server } => (server, ask(server, async |client| client.feeds().await)?),
        FeedCommand::Check { server } => (
            server,
            ask(server, async |client| client.check_patches().await)?,
        ),
        FeedCommand::Apply { id, block, server } => {
            let mode = if *block { "block" } else { "detect" };
            let change = ask(server, async |client| {
                client.set_patch(id, Some(mode.into())).await
            })?;
            (server, change)
        }
        FeedCommand::Remove { id, server } => (
            server,
            ask(server, async |client| client.set_patch(id, None).await)?,
        ),
    };
    show_feeds(server, &feeds)
}

fn show_feeds(server: &Server, feeds: &Feeds) -> Result<()> {
    print(server, feeds, |out| {
        for feed in &feeds.threat {
            writeln!(
                out,
                "threat {}: {} addresses, mode {}",
                feed.name, feed.addresses, feed.mode
            )?;
        }
        writeln!(out, "Virtual patch package version {}", feeds.patch_version)?;
        for patch in &feeds.patches {
            let state = patch.applied.as_deref().unwrap_or("not installed");
            let changed = if patch.changed {
                ", new version available"
            } else {
                ""
            };
            writeln!(out, "  {}  {}  [{state}{changed}]", patch.id, patch.name)?;
        }
        Ok(())
    })
}

pub(crate) fn rule_set(command: &RuleSetCommand) -> Result<()> {
    match command {
        RuleSetCommand::List { server } => {
            let sets = ask(server, async |client| client.rule_sets().await)?;
            print(server, &sets, |out| {
                if sets.is_empty() {
                    writeln!(
                        out,
                        "No rule packages. Add one under rule_sets in the configuration."
                    )?;
                }
                for set in &sets {
                    writeln!(
                        out,
                        "{}: rules: {}, mode {}, unused lines: {}",
                        set.id,
                        set.rules,
                        set.mode,
                        set.skipped.len()
                    )?;
                    if let Some(error) = &set.error {
                        writeln!(out, "  error: {error}")?;
                    }
                    for line in &set.skipped {
                        writeln!(out, "  {}:{}: {}", line.file, line.line, line.reason)?;
                    }
                }
                Ok(())
            })
        }
        RuleSetCommand::Check { path, paranoia } => {
            let set = RuleSetConfig {
                id: "check".into(),
                path: path.clone(),
                mode: ModeName::Detect,
                paranoia: *paranoia,
                threshold: 5,
                apps: Vec::new(),
            };
            let (rules, notes) = rakitra_rules::rule_set_notes(&set).map_err(anyhow::Error::msg)?;
            let mut out = io::stdout().lock();
            writeln!(out, "Usable rules: {rules}. Unused lines: {}.", notes.len())?;
            for note in notes {
                writeln!(out, "  {}:{}: {}", note.file, note.line, note.reason)?;
            }
            Ok(())
        }
    }
}

pub(crate) fn schema(command: &SchemaCommand) -> Result<()> {
    match command {
        SchemaCommand::Show { name, server } => {
            let document = ask(server, async |client| client.learned_schema(name).await)?;
            let text = serde_json::to_string_pretty(&document)?;
            writeln!(io::stdout(), "{text}")?;
        }
        SchemaCommand::Approve { name, file, server } => {
            let document = match file {
                Some(file) => {
                    let text = std::fs::read_to_string(file)
                        .with_context(|| format!("cannot read {}", file.display()))?;
                    serde_json::from_str(&text).context("the document must be JSON")?
                }
                None => ask(server, async |client| client.learned_schema(name).await)?,
            };
            let saved = ask(server, async |client| {
                client.save_schema(name, &document).await
            })?;
            print(server, &saved, |out| {
                writeln!(out, "Saved to {}", saved.path)?;
                writeln!(
                    out,
                    "Use it by adding this to the settings of application {name}:\n  api:\n    \
                     schema: {{ file: {}, mode: detect }}",
                    saved.path
                )?;
                Ok(())
            })?;
        }
    }
    Ok(())
}
