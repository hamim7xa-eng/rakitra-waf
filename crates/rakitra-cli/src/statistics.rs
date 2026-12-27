// SPDX-License-Identifier: AGPL-3.0-only
//! Numbers over time.

use std::io::{self, Write};

use anyhow::Result;
use clap::Args;
use rakitra_client::{Latency, Pulse, Statistics, StatisticsQuery, Totals};

use rakitra_client::text::{change, date, hours, milliseconds, spark};

use crate::{Server, ask, print, run};

const DAY: i64 = 24 * 60 * 60 * 1000;
/// Columns of the small charts.
const COLUMNS: usize = 48;

#[derive(Debug, Args)]
pub struct StatisticsArgs {
    #[arg(long)]
    app: Option<String>,
    /// Time range up to now, e.g. 1h, 24h, or 30d
    #[arg(long, value_parser = hours, default_value = "24h", conflicts_with = "live")]
    since: u32,
    /// Show numbers every second until stopped
    #[arg(long)]
    live: bool,
    #[command(flatten)]
    server: Server,
}

pub fn statistics(arguments: &StatisticsArgs) -> Result<bool> {
    let StatisticsArgs {
        app, live, server, ..
    } = arguments;
    if *live {
        run(server, async |client| {
            // The server ends each stream after a while.
            let mut last = 0;
            loop {
                let mut failed = Ok(());
                client
                    .live(app.as_deref(), |pulses| {
                        let new = pulses.iter().filter(|pulse| pulse.time > last);
                        // The minute before is only interesting as a chart.
                        let new: Vec<_> = match last {
                            0 => new.rev().take(1).collect(),
                            _ => new.collect(),
                        };
                        for pulse in new {
                            last = pulse.time;
                            failed = print(server, pulse, |out| pulse_line(out, pulse));
                        }
                        failed.is_ok()
                    })
                    .await?;
                failed?;
            }
        })?;
        return Ok(true);
    }
    let query = StatisticsQuery {
        app: app.clone(),
        hours: Some(arguments.since),
        ..StatisticsQuery::default()
    };
    let statistics = ask(server, async |client| client.statistics(&query).await)?;
    print(server, &statistics, |out| describe(out, &statistics))?;
    Ok(true)
}

fn pulse_line(out: &mut dyn Write, pulse: &Pulse) -> io::Result<()> {
    let seconds = pulse.time.rem_euclid(DAY) / 1000;
    writeln!(
        out,
        "{:02}:{:02}:{:02} UTC  requests/s {:>6}  blocked {:>5}  flagged {:>5}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60,
        pulse.requests,
        pulse.blocked,
        pulse.flagged,
    )
}

fn describe(out: &mut dyn Write, found: &Statistics) -> io::Result<()> {
    let Totals {
        requests,
        blocked,
        flagged,
        client_errors,
        server_errors,
        inspection,
        total,
    } = &found.totals;
    writeln!(out, "{} to {}", date(found.since), date(found.until))?;
    let before = found.previous.as_ref();
    let row = |out: &mut dyn Write, name: &str, now: u64, before: Option<u64>| {
        writeln!(out, "{name:<14}{now:>10}  {}", change(now, before))
    };
    row(out, "Request", *requests, before.map(|old| old.requests))?;
    row(out, "Blocked", *blocked, before.map(|old| old.blocked))?;
    row(out, "Flagged", *flagged, before.map(|old| old.flagged))?;
    let (old_4xx, old_5xx) = (
        before.map(|old| old.client_errors),
        before.map(|old| old.server_errors),
    );
    row(out, "Error 4xx", *client_errors, old_4xx)?;
    row(out, "Error 5xx", *server_errors, old_5xx)?;
    latency(out, "Inspection", inspection.as_ref())?;
    latency(out, "Response", total.as_ref())?;

    let line = |count: fn(&rakitra_client::Point) -> u64| {
        spark(&found.series.iter().map(count).collect::<Vec<_>>(), COLUMNS)
    };
    writeln!(out, "\nRequest   {}", line(|point| point.requests))?;
    writeln!(out, "Blocked   {}", line(|point| point.blocked))?;

    let list = |out: &mut dyn Write, title: &str, rows: Vec<(u64, String)>| {
        if rows.is_empty() {
            return Ok(());
        }
        writeln!(out, "\n{title}")?;
        rows.iter()
            .try_for_each(|(count, name)| writeln!(out, "{count:>10}  {name}"))
    };
    let ranked = |list: &[rakitra_client::Ranked]| {
        let rows = list.iter().map(|item| (item.events, item.name.clone()));
        rows.collect::<Vec<_>>()
    };
    list(out, "Attack categories", ranked(&found.categories))?;
    list(out, "Attack source countries", ranked(&found.countries))?;
    let clients = found.clients.iter();
    let clients = clients.map(|client| (client.events, client.ip.clone()));
    list(out, "Top IPs", clients.collect())?;
    let paths = found.paths.iter();
    let paths = paths.map(|path| {
        let place = path.path.replace(['\n', '\t'], " ");
        (path.events, format!("{}  {place}", path.app))
    });
    list(out, "Most attacked paths", paths.collect())?;
    let rules = found.rules.iter().map(|rule| {
        let blocked = format!("{}  {} blocked", rule.id, rule.blocked);
        let text = match rule.mistakes {
            0 => blocked,
            mistakes => format!("{blocked}, {mistakes} false positive groups"),
        };
        (rule.events, text)
    });
    list(out, "Rule performance", rules.collect())
}

fn latency(out: &mut dyn Write, name: &str, latency: Option<&Latency>) -> io::Result<()> {
    match latency {
        Some(Latency { p50, p95, p99 }) => writeln!(
            out,
            "{name:<14}{:>10}  p95 {}  p99 {}",
            format!("p50 {}", milliseconds(*p50)),
            milliseconds(*p95),
            milliseconds(*p99),
        ),
        None => writeln!(out, "{name:<14}{:>10}", "-"),
    }
}
