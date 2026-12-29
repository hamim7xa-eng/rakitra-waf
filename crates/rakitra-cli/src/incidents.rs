// SPDX-License-Identifier: AGPL-3.0-only
//! `incident`: attack chains, and reports of them.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use clap::{Subcommand, ValueEnum};
use rakitra_client::text::{date, hours, one_line};
use rakitra_client::{Incident, IncidentDetail, IncidentQuery, level_name, stage_name};

use crate::manage::output_file;
use crate::{Server, ask, print};

#[derive(Debug, Subcommand)]
pub enum IncidentCommand {
    /// Show attack chains, the most serious first
    List {
        #[arg(long)]
        app: Option<String>,
        /// IP address of the visitor
        #[arg(long)]
        client: Option<String>,
        /// Only this level and what is more serious
        #[arg(long)]
        level: Option<Level>,
        /// Time range, e.g. 12h or 7d
        #[arg(long, value_parser = hours, default_value = "7d")]
        since: u32,
        #[arg(long, default_value_t = 50)]
        limit: u32,
        #[command(flatten)]
        server: Server,
    },
    /// Show what happened in one of them, step by step
    Show {
        /// E.g. INC-7F3A-91C2-04BD
        id: String,
        #[command(flatten)]
        server: Server,
    },
    /// Write a report that others can read without Rakitra WAF
    Report {
        /// E.g. INC-7F3A-91C2-04BD
        id: String,
        /// A new file, or - for stdout
        #[arg(long, short)]
        output: PathBuf,
        /// Taken from the name of the file when absent
        #[arg(long)]
        format: Option<ReportFormat>,
        /// Write times for this distance from UTC, e.g. +07:00
        #[arg(long, value_parser = offset, default_value = "+00:00", allow_hyphen_values = true)]
        utc_offset: i32,
        #[command(flatten)]
        server: Server,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Level {
    Critical,
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ReportFormat {
    Pdf,
    Html,
    Md,
}

impl ReportFormat {
    fn name(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Html => "html",
            Self::Md => "md",
        }
    }

    fn of(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        match &*extension {
            "pdf" => Some(Self::Pdf),
            "html" | "htm" => Some(Self::Html),
            "md" | "markdown" => Some(Self::Md),
            _ => None,
        }
    }
}

/// `+07:00` in minutes.
fn offset(text: &str) -> Result<i32, String> {
    let read = || {
        let (sign, rest) = match text.strip_prefix('-') {
            Some(rest) => (-1, rest),
            None => (1, text.strip_prefix('+').unwrap_or(text)),
        };
        let (hours, minutes) = rest.split_once(':').unwrap_or((rest, "0"));
        let (hours, minutes) = (hours.parse::<u8>().ok()?, minutes.parse::<u8>().ok()?);
        let valid = hours <= 14 && minutes < 60;
        valid.then(|| sign * (i32::from(hours) * 60 + i32::from(minutes)))
    };
    read().ok_or_else(|| "write a distance from UTC, e.g. +07:00".into())
}

pub fn execute(command: &IncidentCommand) -> Result<bool> {
    match command {
        IncidentCommand::List {
            app,
            client,
            level,
            since,
            limit,
            server,
        } => {
            let level = level.map(|level| match level {
                Level::Critical => "critical",
                Level::High => "high",
                Level::Medium => "medium",
                Level::Low => "low",
            });
            let query = IncidentQuery {
                app: app.clone(),
                client: client.clone(),
                level: level.map(Into::into),
                since_hours: Some(*since),
                limit: Some(*limit),
            };
            let found = ask(server, async |client| client.incidents(&query).await)?;
            print(server, &found, |out| {
                if found.is_empty() {
                    writeln!(out, "No incidents.")?;
                }
                found.iter().try_for_each(|incident| line(out, incident))
            })?;
        }
        IncidentCommand::Show { id, server } => {
            let detail = ask(server, async |client| client.incident(id).await)?;
            print(server, &detail, |out| explain(out, &detail))?;
        }
        IncidentCommand::Report {
            id,
            output,
            format,
            utc_offset,
            server,
        } => {
            let Some(format) = format.or_else(|| ReportFormat::of(output)) else {
                bail!("choose --format pdf, html, or md, or end the file name with one of them");
            };
            // All of it first, so that nothing is left behind when the server refuses.
            let mut report = Vec::new();
            ask(server, async |client| {
                let take = |bytes: &[u8]| {
                    report.extend_from_slice(bytes);
                    Ok(())
                };
                let name = format.name();
                client.incident_report(id, name, *utc_offset, take).await
            })?;
            output_file(output)?.write_all(&report)?;
            if output != Path::new("-") {
                let written = serde_json::json!({ "written": output.display().to_string() });
                print(server, &written, |out| {
                    writeln!(out, "✓ Report written to {}", output.display())
                })?;
            }
        }
    }
    Ok(true)
}

fn result(events: u64, not_blocked: u64) -> String {
    match not_blocked {
        0 if events == 1 => "1 event, blocked".into(),
        0 => format!("{events} events, all blocked"),
        _ if events == 1 => "1 event, not blocked".into(),
        _ => format!("{events} events, {not_blocked} not blocked"),
    }
}

fn line(out: &mut dyn Write, incident: &Incident) -> io::Result<()> {
    let stages = incident.stages.iter().map(|stage| stage_name(&stage.stage));
    writeln!(
        out,
        "{}  {}  {:<8}  {}  {}  {}  {}",
        date(incident.last),
        incident.id,
        level_name(&incident.level),
        incident.client,
        incident.apps.join(", "),
        stages.collect::<Vec<_>>().join(" > "),
        result(incident.events, incident.not_blocked),
    )
}

fn explain(out: &mut dyn Write, detail: &IncidentDetail) -> io::Result<()> {
    let incident = &detail.incident;
    let country = incident.country.as_ref().map(|name| format!("  {name}"));
    let network = incident.asn.map(|asn| format!("  AS{asn}"));
    writeln!(out, "{}  {}", incident.id, level_name(&incident.level))?;
    writeln!(
        out,
        "Visitor       {}{}{}",
        incident.client,
        country.unwrap_or_default(),
        network.unwrap_or_default()
    )?;
    writeln!(out, "Applications  {}", incident.apps.join(", "))?;
    let (first, last) = (date(incident.first), date(incident.last));
    writeln!(out, "Time          {first} to {last}")?;
    let total = result(incident.events, incident.not_blocked);
    writeln!(out, "Total         {total}")?;
    writeln!(out, "\nStages")?;
    for stage in &incident.stages {
        writeln!(
            out,
            "  {:<18}  {}",
            stage_name(&stage.stage),
            result(stage.events, stage.not_blocked)
        )?;
    }
    writeln!(out, "\nTimeline")?;
    for step in &detail.steps {
        let action = if step.action == "blocked" {
            "✕ blocked    "
        } else {
            "◐ not blocked"
        };
        let times = match step.events {
            1 => String::new(),
            events => format!("  {events} times"),
        };
        writeln!(
            out,
            "  {}  {action}  {}{times}  {}  {} {}  {}",
            date(step.first),
            one_line(&step.title),
            step.app,
            step.method,
            one_line(&step.path),
            step.event,
        )?;
    }
    if detail.left_out > 0 {
        writeln!(out, "  {} more events are not shown", detail.left_out)?;
    }
    writeln!(
        out,
        "\nReport: rakitra-waf incident report {} --output report.pdf",
        incident.id
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_distances_from_utc() {
        assert_eq!(offset("+07:00"), Ok(420));
        assert_eq!(offset("-03:30"), Ok(-210));
        assert_eq!(offset("7"), Ok(420));
        for wrong in ["", "x", "+20:00", "+1:70"] {
            assert!(offset(wrong).is_err(), "{wrong}");
        }
    }
}
