// SPDX-License-Identifier: AGPL-3.0-only
//! Cluster and rule suggestions.

use std::path::PathBuf;

use anyhow::Result;
use clap::Subcommand;
use rakitra_client::Suggestions;

use crate::{Server, ask, print};

#[derive(Debug, Subcommand)]
pub enum ClusterCommand {
    /// Create the cluster certificate authority and the control plane certificate
    Init {
        /// Folder for the certificates and keys
        #[arg(long, default_value = "/etc/rakitra-waf/cluster")]
        dir: PathBuf,
        /// Name or address that nodes use to reach the control plane
        #[arg(long = "host", required = true)]
        hosts: Vec<String>,
    },
    /// Create a certificate for one node
    AddNode {
        /// Node name, the same as in cluster.nodes
        name: String,
        #[arg(long, default_value = "/etc/rakitra-waf/cluster")]
        dir: PathBuf,
    },
    /// Show nodes and whether their configuration is up to date
    Status {
        #[command(flatten)]
        server: Server,
    },
}

#[derive(Debug, Subcommand)]
pub enum SuggestCommand {
    /// Suggestions waiting for a decision
    List {
        #[command(flatten)]
        server: Server,
    },
    /// Ask the model to suggest rules from recorded requests
    Ask {
        #[arg(long)]
        app: Option<String>,
        #[command(flatten)]
        server: Server,
    },
    /// Install a suggestion that passed replay, in detect mode
    Approve {
        id: u64,
        #[command(flatten)]
        server: Server,
    },
    /// Discard one suggestion
    Remove {
        id: u64,
        #[command(flatten)]
        server: Server,
    },
}

pub(crate) fn cluster(command: &ClusterCommand) -> Result<()> {
    match command {
        ClusterCommand::Init { dir, hosts } => {
            rakitra_cluster::init(dir, hosts)?;
            println!(
                "Cluster certificates created in {}. Keep ca.key safe.",
                dir.display()
            );
            Ok(())
        }
        ClusterCommand::AddNode { name, dir } => {
            rakitra_cluster::add_node(dir, name)?;
            println!(
                "Copy ca.crt, {name}.crt, and {name}.key from {} to that node, then add \
                 \"{name}\" to cluster.nodes on the control plane.",
                dir.display()
            );
            Ok(())
        }
        ClusterCommand::Status { server } => {
            let status = ask(server, async |client| client.cluster().await)?;
            print(server, &status, |out| {
                let Some(role) = &status.role else {
                    return writeln!(out, "This server stands alone.");
                };
                writeln!(out, "Role    {role}")?;
                writeln!(out, "Revision {}", short(&status.revision))?;
                if !status.problem.is_empty() {
                    writeln!(out, "Problem  {}", status.problem)?;
                }
                for node in &status.nodes {
                    let state = match (node.seen, node.current) {
                        (None, _) => "not connected yet",
                        (Some(_), true) => "current",
                        (Some(_), false) => "behind",
                    };
                    writeln!(out, "  {}  {state}  {}", node.name, node.problem)?;
                }
                Ok(())
            })
        }
    }
}

fn short(revision: &str) -> &str {
    revision.get(..12).unwrap_or(revision)
}

pub(crate) fn suggest(command: &SuggestCommand) -> Result<()> {
    let (server, suggestions) = match command {
        SuggestCommand::List { server } => (
            server,
            ask(server, async |client| client.suggestions().await)?,
        ),
        SuggestCommand::Ask { app, server } => (
            server,
            ask(server, async |client| client.suggest(app.clone()).await)?,
        ),
        SuggestCommand::Approve { id, server } => {
            let plan = ask(server, async |client| client.approve_suggestion(*id).await)?;
            return print(server, &plan, |out| {
                writeln!(out, "The rule is installed in detect mode.")
            });
        }
        SuggestCommand::Remove { id, server } => (
            server,
            ask(server, async |client| client.remove_suggestion(*id).await)?,
        ),
    };
    show(server, &suggestions)
}

fn show(server: &Server, suggestions: &Suggestions) -> Result<()> {
    print(server, suggestions, |out| {
        if !suggestions.enabled {
            return writeln!(
                out,
                "AI suggestions are off. Enable the ai section in the configuration."
            );
        }
        if suggestions.items.is_empty() {
            return writeln!(out, "No suggestions.");
        }
        for item in &suggestions.items {
            writeln!(
                out,
                "{}. {}",
                item.id,
                item.rule["name"].as_str().unwrap_or("-")
            )?;
            writeln!(out, "   reason  {}", item.reason)?;
            writeln!(out, "   when    {}", item.rule["when"])?;
            if let Some(replay) = &item.replay {
                writeln!(
                    out,
                    "   test    requests: {}, would be blocked: {}",
                    replay.examined, replay.newly_blocked
                )?;
            }
            match &item.problem {
                Some(problem) => writeln!(out, "   rejected {problem}")?,
                None => writeln!(out, "   passed, waiting for approval")?,
            }
        }
        Ok(())
    })
}
