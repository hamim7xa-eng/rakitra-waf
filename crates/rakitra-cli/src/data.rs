// SPDX-License-Identifier: AGPL-3.0-only
//! `data`: how long data is kept, what is recorded and what is masked.

use std::io::{self, Write};

use anyhow::Result;
use clap::{Args, Subcommand};
use rakitra_client::text::one_line;
use rakitra_client::{DataChange, DataOverview};

use crate::manage::{Consent, Loosening, change};
use crate::{Server, ask, print};

#[derive(Debug, Subcommand)]
pub enum DataCommand {
    /// Show retention, sampling, and what the database holds
    Status {
        #[command(flatten)]
        server: Server,
    },
    /// Change settings. Anything not given stays as it is
    Set(#[command(flatten)] Box<DataArgs>),
}

#[derive(Debug, Args)]
pub struct DataArgs {
    /// Days to keep events
    #[arg(long)]
    event_days: Option<u32>,
    /// Record requests for replay
    #[arg(long, action = clap::ArgAction::Set)]
    recording: Option<bool>,
    /// Days to keep recordings
    #[arg(long)]
    recording_days: Option<u32>,
    /// Percentage of normal requests to record
    #[arg(long)]
    sample: Option<u32>,
    /// Days to keep the audit log, at least 30
    #[arg(long)]
    audit_days: Option<u32>,
    /// Database size limit
    #[arg(long)]
    max_mb: Option<u32>,
    /// Extra names to mask, separated by commas. Empty to remove them all
    #[arg(long, value_delimiter = ',')]
    mask: Option<Vec<String>>,
    #[command(flatten)]
    consent: Consent,
    #[command(flatten)]
    loosening: Loosening,
    #[command(flatten)]
    server: Server,
}

pub fn execute(command: &DataCommand) -> Result<bool> {
    let arguments = match command {
        DataCommand::Status { server } => {
            let found = ask(server, async |client| client.data().await)?;
            print(server, &found, |out| describe(out, &found))?;
            return Ok(true);
        }
        DataCommand::Set(arguments) => arguments,
    };
    let server = &arguments.server;
    let mut settings = ask(server, async |client| client.data().await)?.settings;
    let numbers = [
        (&mut settings.event_days, arguments.event_days),
        (&mut settings.recording_days, arguments.recording_days),
        (&mut settings.sample_percent, arguments.sample),
        (&mut settings.audit_days, arguments.audit_days),
        (&mut settings.max_mb, arguments.max_mb),
    ];
    for (place, wanted) in numbers {
        *place = wanted.unwrap_or(*place);
    }
    settings.recording = arguments.recording.unwrap_or(settings.recording);
    if let Some(mask) = &arguments.mask {
        settings.mask.clone_from(mask);
    }
    change(
        server,
        &arguments.consent,
        &arguments.loosening,
        async |client, step| {
            let request = DataChange {
                settings: settings.clone(),
                dry_run: step.dry_run,
                accept_loosening: step.accept_loosening,
            };
            client.set_data(&request).await
        },
    )
}

fn describe(out: &mut dyn Write, found: &DataOverview) -> io::Result<()> {
    let now = &found.settings;
    writeln!(
        out,
        "Events      {} days, {} stored",
        now.event_days, found.events
    )?;
    if now.recording {
        writeln!(
            out,
            "Recordings  {} days, {} stored, {}% of normal requests",
            now.recording_days, found.recordings, now.sample_percent
        )?;
    } else {
        writeln!(out, "Recordings  off, {} stored", found.recordings)?;
    }
    writeln!(
        out,
        "Audit log   {} days, {} stored",
        now.audit_days, found.audit_entries
    )?;
    let used = found.bytes.div_ceil(1024 * 1024);
    writeln!(out, "Database    {used} MB of {} MB", now.max_mb)?;
    let mask = if now.mask.is_empty() {
        "none".into()
    } else {
        one_line(&now.mask.join(", "))
    };
    writeln!(
        out,
        "Masked      passwords, tokens, cookies, authorization headers, and the like. Extra: {mask}"
    )?;
    writeln!(out, "Telemetry   none")
}
