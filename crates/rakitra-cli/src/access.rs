// SPDX-License-Identifier: AGPL-3.0-only
//! `access`: refuses or allows addresses, countries and networks.

use std::io::{self, Write};
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Args, Subcommand, ValueEnum};
use rakitra_client::{AccessChange, AccessEntry, AccessPlan, AccessRemoval, text::own_address};

use rakitra_client::text::localize;

use crate::manage::{Consent, confirm, date, describe_replay, hours, one_line, read, warnings};
use crate::{Server, ask, print};

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Kind {
    Ip,
    Country,
    Asn,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum List {
    /// Deny
    Deny,
    /// Allow, even if it is on the deny list. Rules still apply
    Allow,
    /// Allow only this country
    Only,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Database {
    Country,
    Asn,
}

#[derive(Debug, Subcommand)]
pub enum AccessCommand {
    /// Show what is denied and allowed
    List {
        #[command(flatten)]
        server: Server,
    },
    /// Add an IP, CIDR, country code, or ASN number
    Add(#[command(flatten)] Box<AddArgs>),
    /// Delete entries by their number
    Remove {
        #[arg(required = true)]
        ids: Vec<i64>,
        #[command(flatten)]
        consent: Consent,
        #[command(flatten)]
        server: Server,
    },
    /// Install a GeoIP database in MMDB format
    Geoip {
        kind: Database,
        file: PathBuf,
        #[command(flatten)]
        server: Server,
    },
}

#[derive(Debug, Args)]
pub struct AddArgs {
    #[arg(required_unless_present = "file")]
    values: Vec<String>,
    /// CSV: one value per line, an optional reason in the second column
    #[arg(long)]
    file: Option<PathBuf>,
    #[arg(long, default_value = "ip")]
    kind: Kind,
    #[arg(long, default_value = "deny")]
    list: List,
    /// For one application only
    #[arg(long)]
    app: Option<String>,
    #[arg(long, default_value = "")]
    reason: String,
    /// How long it lasts, e.g. 12h or 7d. Permanent if empty
    #[arg(long, value_parser = hours)]
    expires: Option<u32>,
    #[command(flatten)]
    consent: Consent,
    #[command(flatten)]
    server: Server,
}

pub fn execute(command: &AccessCommand) -> Result<bool> {
    match command {
        AccessCommand::List { server } => {
            let access = ask(server, async |client| client.access().await)?;
            print(server, &access, |out| {
                if access.entries.is_empty() {
                    writeln!(out, "The list is empty.")?;
                }
                let mut entries = access.entries.iter();
                entries.try_for_each(|entry| line(out, entry))?;
                access.databases.iter().try_for_each(|found| {
                    let built = date(found.built);
                    writeln!(
                        out,
                        "GeoIP {}  {}  built {built}",
                        found.kind,
                        one_line(&found.name)
                    )
                })
            })?;
        }
        AccessCommand::Add(arguments) => return add(arguments),
        AccessCommand::Remove {
            ids,
            consent,
            server,
        } => {
            let mut request = AccessRemoval {
                ids: ids.clone(),
                own_address: own_address(),
                dry_run: true,
            };
            let show =
                async |client: rakitra_client::Client<'_>| client.remove_access(&request).await;
            if !agreed(server, consent, "Delete from the list?", show)? {
                return Ok(consent.dry_run);
            }
            request.dry_run = false;
            let plan = ask(server, async |client| client.remove_access(&request).await)?;
            print(server, &plan, |out| {
                warnings(out, &plan.warnings)?;
                writeln!(out, "Entries deleted: {}.", plan.entries.len())
            })?;
        }
        AccessCommand::Geoip { kind, file, server } => {
            let bytes =
                std::fs::read(file).with_context(|| format!("cannot read {}", file.display()))?;
            let kind = match kind {
                Database::Country => "country",
                Database::Asn => "asn",
            };
            let done = ask(server, async |client| {
                client.install_database(kind, bytes).await
            })?;
            print(server, &done, |out| {
                writeln!(out, "{}", localize(&done.message))
            })?;
        }
    }
    Ok(true)
}

fn add(arguments: &AddArgs) -> Result<bool> {
    let AddArgs {
        consent, server, ..
    } = arguments;
    let mut request = AccessChange {
        app: arguments.app.clone(),
        kind: match arguments.kind {
            Kind::Ip => "ip",
            Kind::Country => "country",
            Kind::Asn => "asn",
        }
        .into(),
        list: match arguments.list {
            List::Deny => "deny",
            List::Allow => "allow",
            List::Only => "only",
        }
        .into(),
        values: arguments.values.clone(),
        csv: arguments.file.as_deref().map(read).transpose()?,
        reason: arguments.reason.clone(),
        expires_hours: arguments.expires,
        own_address: own_address(),
        dry_run: true,
    };
    let show = async |client: rakitra_client::Client<'_>| client.add_access(&request).await;
    if !agreed(server, consent, "Add to the list?", show)? {
        return Ok(consent.dry_run);
    }
    request.dry_run = false;
    let plan = ask(server, async |client| client.add_access(&request).await)?;
    print(server, &plan, |out| {
        warnings(out, &plan.warnings)?;
        writeln!(out, "Entries added: {}.", plan.entries.len())
    })?;
    Ok(true)
}

/// Shows what would happen, and asks. `false` when nothing should be done.
fn agreed(
    server: &Server,
    consent: &Consent,
    question: &str,
    show: impl AsyncFnOnce(
        rakitra_client::Client<'_>,
    ) -> Result<AccessPlan, rakitra_client::ClientError>,
) -> Result<bool> {
    if consent.yes {
        return Ok(true);
    }
    let plan = ask(server, show)?;
    if consent.dry_run {
        print(server, &plan, |out| describe(out, &plan))?;
        return Ok(false);
    }
    confirm(question, |out| describe(out, &plan))
}

fn describe(out: &mut dyn Write, plan: &AccessPlan) -> io::Result<()> {
    const SHOWN: usize = 20;
    let mut entries = plan.entries.iter().take(SHOWN);
    entries.try_for_each(|entry| line(out, entry))?;
    if plan.entries.len() > SHOWN {
        writeln!(out, "and {} more", plan.entries.len() - SHOWN)?;
    }
    if let Some(impact) = &plan.impact {
        writeln!(out, "\nEffect on the last 7 days of recordings")?;
        describe_replay(out, impact)?;
    }
    warnings(out, &plan.warnings)
}

fn line(out: &mut dyn Write, entry: &AccessEntry) -> io::Result<()> {
    let list = match entry.list.as_str() {
        "allow" => "✓ allow",
        "only" => "◉ only ",
        _ => "⊘ deny ",
    };
    let prefix = if entry.kind == "asn" { "AS" } else { "" };
    let id = entry.id.map_or("-".into(), |id| id.to_string());
    write!(
        out,
        "{id:>5}  {list}  {prefix}{:<20}",
        one_line(&entry.value)
    )?;
    write!(
        out,
        "  {}",
        entry.app.as_deref().unwrap_or("all applications")
    )?;
    if entry.created.is_none() {
        return writeln!(out, "  from the configuration file");
    }
    let end = entry
        .expires
        .map_or("permanent".into(), |time| format!("until {}", date(time)));
    writeln!(
        out,
        "  {end}  hits {}  {} ({})",
        entry.used.unwrap_or(0),
        one_line(&entry.reason),
        one_line(&entry.owner)
    )
}
