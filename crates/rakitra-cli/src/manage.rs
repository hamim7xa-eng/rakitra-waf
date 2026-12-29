// SPDX-License-Identifier: AGPL-3.0-only
//! Events, exceptions, replay and the history of the configuration.

use std::io::{self, IsTerminal, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use clap::{Args, Subcommand, ValueEnum};
use rakitra_client::{
    Change, Client, Event, EventDetail, EventQuery, Exception, ExceptionPlan, Extension, Finding,
    Judgement, NewException, Plan, ReplayRequest, Rollback, VersionDetail,
};

pub(crate) use rakitra_client::text::{
    date, describe_replay, hits, hours, localize, one_line, printable,
};

use crate::{Server, ask, print, run};

#[derive(Debug, Subcommand)]
pub enum EventsCommand {
    /// Show the latest events
    List {
        #[command(flatten)]
        filter: Filter,
        /// Time range, e.g. 12h or 7d
        #[arg(long, value_parser = hours)]
        since: Option<u32>,
        #[arg(long, default_value_t = 50)]
        limit: u32,
        #[command(flatten)]
        server: Server,
    },
    /// Explain why a request was blocked
    Show {
        /// ID from the block page, e.g. RKT-7F3A-91C2
        id: String,
        #[command(flatten)]
        server: Server,
    },
    /// Save all matching events as JSON Lines
    Export {
        /// A new file, or - for stdout
        #[arg(long, short)]
        output: PathBuf,
        #[command(flatten)]
        filter: Filter,
        /// Time range, e.g. 12h or 7d
        #[arg(long, value_parser = hours)]
        since: Option<u32>,
        #[command(flatten)]
        server: Server,
    },
    /// Follow new events until stopped
    Tail {
        #[command(flatten)]
        filter: Filter,
        #[command(flatten)]
        server: Server,
    },
}

#[derive(Debug, Args)]
pub struct Filter {
    #[arg(long)]
    app: Option<String>,
    /// Rule ID
    #[arg(long)]
    rule: Option<String>,
    /// Attack category, e.g. sql_injection or xss
    #[arg(long)]
    category: Option<String>,
    /// Client IP address
    #[arg(long)]
    client: Option<String>,
    /// Country of the client, two letters, e.g. ID
    #[arg(long)]
    country: Option<String>,
    #[arg(long)]
    action: Option<ActionName>,
    /// Only events of this incident, e.g. INC-7F3A-91C2-04BD
    #[arg(long)]
    incident: Option<String>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ActionName {
    Blocked,
    Flagged,
}

impl Filter {
    fn query(&self) -> EventQuery {
        EventQuery {
            app: self.app.clone(),
            rule: self.rule.clone(),
            category: self.category.clone(),
            client: self.client.clone(),
            country: self.country.clone(),
            incident: self.incident.clone(),
            action: self.action.map(|action| {
                match action {
                    ActionName::Blocked => "blocked",
                    ActionName::Flagged => "flagged",
                }
                .into()
            }),
            ..EventQuery::default()
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum FalsePositiveCommand {
    /// Show groups of events that may have been blocked by mistake
    List {
        #[command(flatten)]
        server: Server,
    },
    /// Report an event as a false positive
    Report {
        id: String,
        #[command(flatten)]
        server: Server,
    },
    /// Mark the group of an event as an attack
    Dismiss {
        id: String,
        #[command(flatten)]
        server: Server,
    },
}

#[derive(Debug, Subcommand)]
pub enum ExceptionCommand {
    /// Show exceptions
    List {
        /// Include expired and revoked ones
        #[arg(long)]
        all: bool,
        #[command(flatten)]
        server: Server,
    },
    /// Create a narrow exception with an expiry
    Add(#[command(flatten)] Box<AddException>),
    /// Change how long it lasts, counted from now
    Extend {
        id: i64,
        #[arg(long, value_parser = hours)]
        expires: u32,
        #[command(flatten)]
        server: Server,
    },
    /// Revoke an exception now
    Revoke {
        id: i64,
        #[command(flatten)]
        server: Server,
    },
}

#[derive(Debug, Args)]
pub struct AddException {
    /// Take the scope from this event
    #[arg(long, required_unless_present_all = ["app", "path", "rule"])]
    event: Option<String>,
    #[arg(long)]
    app: Option<String>,
    /// An exact path, or a prefix ending with *
    #[arg(long)]
    path: Option<String>,
    /// May be repeated
    #[arg(long)]
    method: Vec<String>,
    /// Rule ID, may be repeated
    #[arg(long)]
    rule: Vec<String>,
    /// One value to skip, e.g. query:id or body:address
    #[arg(long, conflicts_with = "whole_request")]
    location: Option<String>,
    /// Turn the rules off for the whole request on this path
    #[arg(long)]
    whole_request: bool,
    /// How long it lasts, e.g. 12h or 7d
    #[arg(long, value_parser = hours)]
    expires: u32,
    #[arg(long)]
    reason: String,
    #[command(flatten)]
    consent: Consent,
    #[command(flatten)]
    server: Server,
}

/// Without a terminal nobody can be asked.
#[derive(Debug, Args)]
pub struct Consent {
    /// Only show the effect
    #[arg(long, conflicts_with = "yes")]
    pub(crate) dry_run: bool,
    /// Do not ask for confirmation
    #[arg(long)]
    pub(crate) yes: bool,
}

#[derive(Debug, Args)]
pub struct ReplayArgs {
    /// Configuration file to test
    #[arg(required_unless_present = "enforce")]
    file: Option<PathBuf>,
    #[arg(long)]
    app: Option<String>,
    /// Range of recordings, e.g. 24h or 7d
    #[arg(long, value_parser = hours, default_value = "24h")]
    since: u32,
    /// Largest number of recordings
    #[arg(long)]
    limit: Option<u32>,
    /// Treat everything in detect mode as block
    #[arg(long)]
    enforce: bool,
    #[command(flatten)]
    server: Server,
}

#[derive(Debug, Subcommand)]
pub enum HistoryCommand {
    /// Show the history of configuration versions
    History {
        #[command(flatten)]
        server: Server,
    },
    /// Show the contents of one version
    Show {
        version: i64,
        #[command(flatten)]
        server: Server,
    },
    /// Compare two versions
    Diff {
        from: i64,
        /// The latest version if empty
        to: Option<i64>,
        #[command(flatten)]
        server: Server,
    },
    /// Apply a new configuration file
    Apply {
        file: PathBuf,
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
    /// Go back to an old version, as a new version
    Rollback {
        version: i64,
        #[command(flatten)]
        loosening: Loosening,
        #[command(flatten)]
        consent: Consent,
        #[command(flatten)]
        server: Server,
    },
}

#[derive(Debug, Args)]
pub struct Loosening {
    /// With --yes: also accept changes that weaken protection
    #[arg(long, requires = "yes")]
    accept_loosening: bool,
}

impl Loosening {
    /// For changes that never protect an application less.
    pub(crate) fn none() -> Self {
        Self {
            accept_loosening: false,
        }
    }
}

/// Where an export goes. A new file that only this person can read, or standard output.
pub(crate) fn output_file(path: &Path) -> Result<Box<dyn Write>> {
    if path == Path::new("-") {
        return Ok(Box::new(io::stdout()));
    }
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .with_context(|| format!("cannot create {}", path.display()))?;
    Ok(Box::new(file))
}

/// Says how it went. Half an export is removed, so that nobody takes it for all of it.
pub(crate) fn saved(server: &Server, path: &Path, written: Result<u64>, what: &str) -> Result<()> {
    let to_file = path != Path::new("-");
    match written {
        Ok(count) if to_file => print(server, &serde_json::json!({ "written": count }), |out| {
            writeln!(out, "✓ {what} written: {count}, to {}", path.display())
        }),
        Ok(_) => Ok(()),
        Err(error) => {
            if to_file && let Err(remove) = std::fs::remove_file(path) {
                return Err(error.context(format!(
                    "the incomplete file could not be deleted either: {remove}"
                )));
            }
            Err(error)
        }
    }
}

pub fn events(command: &EventsCommand) -> Result<bool> {
    match command {
        EventsCommand::List {
            filter,
            since,
            limit,
            server,
        } => {
            let query = EventQuery {
                since_hours: *since,
                limit: Some(*limit),
                ..filter.query()
            };
            let events = ask(server, async |client| client.events(&query).await)?;
            print(server, &events, |out| {
                if events.is_empty() {
                    writeln!(out, "No events.")?;
                }
                events.iter().try_for_each(|event| event_line(out, event))
            })?;
        }
        EventsCommand::Show { id, server } => {
            let detail = ask(server, async |client| client.event(id).await)?;
            print(server, &detail, |out| explain(out, &detail))?;
        }
        EventsCommand::Export {
            output,
            filter,
            since,
            server,
        } => {
            let query = EventQuery {
                since_hours: *since,
                ..filter.query()
            };
            let mut file = output_file(output)?;
            let written = ask(server, async |client| {
                let take = |bytes: &[u8]| file.write_all(bytes);
                client.export_events(&query, take).await
            });
            saved(server, output, written, "Events")?;
        }
        EventsCommand::Tail { filter, server } => run(server, async |client| {
            tail(server, &client, filter.query()).await
        })?,
    }
    Ok(true)
}

async fn tail(server: &Server, client: &Client<'_>, mut query: EventQuery) -> Result<()> {
    let newest = EventQuery {
        limit: Some(1),
        ..EventQuery::default()
    };
    let newest = client.events(&newest).await?;
    query.after = Some(newest.first().map_or(0, |event| event.number));
    query.limit = Some(1000);
    loop {
        for event in client.events(&query).await? {
            query.after = Some(event.number);
            print(server, &event, |out| event_line(out, &event))?;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

fn event_line(out: &mut dyn Write, event: &Event) -> io::Result<()> {
    let action = match event.action.as_str() {
        "blocked" => "✕ blocked",
        _ => "◐ flagged",
    };
    writeln!(
        out,
        "{}  {}  {action}  {}  {}  {} {}  {}",
        date(event.time),
        event.id,
        event.client.as_deref().unwrap_or("-"),
        event.app,
        event.method,
        one_line(&event.path),
        reason(event),
    )
}

fn reason(event: &Event) -> String {
    match &event.error {
        Some(error) => format!("inspection failed: {error}"),
        None => hits(&event.rules),
    }
}

fn explain(out: &mut dyn Write, detail: &EventDetail) -> io::Result<()> {
    let event = &detail.event;
    let action = match (event.action.as_str(), event.status) {
        ("blocked", Some(status)) => format!("blocked with status {status}"),
        ("blocked", None) => "blocked".into(),
        _ => "flagged, not blocked".into(),
    };
    writeln!(out, "{}  {action}", event.id)?;
    writeln!(out, "Time         {}", date(event.time))?;
    writeln!(out, "Application  {}", event.app)?;
    let country = event.country.as_ref().map(|name| format!("  {name}"));
    let network = event.asn.map(|asn| format!("  AS{asn}"));
    writeln!(
        out,
        "Client       {}{}{}",
        event.client.as_deref().unwrap_or("-"),
        country.unwrap_or_default(),
        network.unwrap_or_default()
    )?;
    writeln!(
        out,
        "Request      {} {}",
        event.method,
        one_line(&event.path)
    )?;
    writeln!(
        out,
        "Score        {} of a limit of {}",
        event.score, event.threshold
    )?;
    if let Some(error) = &event.error {
        writeln!(out, "Error        inspection failed: {error}")?;
    }
    if !detail.reasons.is_empty() {
        writeln!(out, "\nWhy")?;
    }
    for reason in &detail.reasons {
        let name = reason.name.as_deref().unwrap_or("no name");
        writeln!(out, "  {}  {name}", reason.rule)?;
        writeln!(out, "    {}", one_line(&reason.text))?;
        if !reason.matched.is_empty() {
            writeln!(
                out,
                "    {}»{}«{}",
                one_line(&reason.before),
                one_line(&reason.matched),
                one_line(&reason.after)
            )?;
        }
    }
    let Some(request) = &detail.request else {
        return writeln!(
            out,
            "\nThe request contents were not recorded, or are already deleted."
        );
    };
    writeln!(out, "\nRecorded request, secret data masked")?;
    writeln!(out, "  {} {}", request.method, one_line(&request.target))?;
    for (name, value) in &request.headers {
        writeln!(out, "  {name}: {}", one_line(value))?;
    }
    match &request.body {
        Some(body) if body.is_empty() => Ok(()),
        Some(body) => {
            writeln!(out)?;
            body.lines()
                .try_for_each(|line| writeln!(out, "  {}", one_line(line)))
        }
        None => writeln!(out, "\n  (body not stored)"),
    }
}

pub fn false_positives(command: &FalsePositiveCommand) -> Result<bool> {
    let (id, verdict, server) = match command {
        FalsePositiveCommand::List { server } => {
            let list = ask(server, async |client| client.false_positives().await)?;
            print(server, &list, |out| {
                if list.is_empty() {
                    writeln!(out, "No suspected false positives.")?;
                }
                for item in &list {
                    writeln!(
                        out,
                        "{}  {} {}  {} in {}",
                        item.app,
                        item.method,
                        one_line(&item.path),
                        item.rule,
                        one_line(&item.location)
                    )?;
                    writeln!(
                        out,
                        "  events: {}, IPs: {}, last {}",
                        item.events,
                        item.clients,
                        date(item.last)
                    )?;
                    writeln!(out, "  Reason   {}", item.why)?;
                    writeln!(out, "  Example  {}", item.example)?;
                }
                Ok(())
            })?;
            return Ok(true);
        }
        FalsePositiveCommand::Report { id, server } => (id, "mistake", server),
        FalsePositiveCommand::Dismiss { id, server } => (id, "attack", server),
    };
    let judgement = Judgement {
        verdict: verdict.into(),
    };
    let done = ask(server, async |client| client.judge(id, &judgement).await)?;
    print(server, &done, |out| {
        writeln!(out, "{}", localize(&done.message))
    })?;
    Ok(true)
}

pub fn exceptions(command: &ExceptionCommand) -> Result<bool> {
    let (done, server) = match command {
        ExceptionCommand::List { all, server } => {
            let mut list = ask(server, async |client| client.exceptions().await)?;
            list.retain(|item| *all || item.state == "active");
            print(server, &list, |out| {
                if list.is_empty() {
                    writeln!(out, "No exceptions.")?;
                }
                list.iter().try_for_each(|item| describe(out, item))
            })?;
            return Ok(true);
        }
        ExceptionCommand::Add(new) => return add_exception(new),
        ExceptionCommand::Extend {
            id,
            expires,
            server,
        } => {
            let to = Extension {
                expires_hours: *expires,
            };
            let done = ask(server, async |client| {
                client.extend_exception(*id, &to).await
            })?;
            (done, server)
        }
        ExceptionCommand::Revoke { id, server } => {
            let done = ask(server, async |client| client.revoke_exception(*id).await)?;
            (done, server)
        }
    };
    print(server, &done, |out| {
        writeln!(out, "{}", localize(&done.message))
    })?;
    Ok(true)
}

fn add_exception(new: &AddException) -> Result<bool> {
    let server = &new.server;
    let mut request = NewException {
        event: new.event.clone(),
        app: new.app.clone(),
        path: new.path.clone(),
        methods: (!new.method.is_empty()).then(|| new.method.clone()),
        rules: new.rule.clone(),
        location: new.location.clone(),
        whole_request: new.whole_request,
        expires_hours: new.expires,
        reason: new.reason.clone(),
        dry_run: true,
    };
    if !new.consent.yes {
        let plan = ask(server, async |client| client.add_exception(&request).await)?;
        if new.consent.dry_run {
            print(server, &plan, |out| describe_plan(out, &plan))?;
            return Ok(true);
        }
        if !confirm("Create this exception?", |out| describe_plan(out, &plan))? {
            return Ok(false);
        }
    }
    request.dry_run = false;
    let plan = ask(server, async |client| client.add_exception(&request).await)?;
    print(server, &plan, |out| {
        for warning in &plan.warnings {
            writeln!(out, "Warning: {warning}")?;
        }
        writeln!(
            out,
            "Exception {} is active until {}.",
            plan.exception.id,
            date(plan.exception.expires)
        )
    })?;
    Ok(true)
}

fn describe_plan(out: &mut dyn Write, plan: &ExceptionPlan) -> io::Result<()> {
    describe(out, &plan.exception)?;
    writeln!(out, "\nEffect on the last 7 days of recordings")?;
    describe_replay(out, &plan.impact)?;
    warnings(out, &plan.warnings)
}

pub(crate) fn warnings(out: &mut dyn Write, warnings: &[String]) -> io::Result<()> {
    warnings
        .iter()
        .try_for_each(|warning| writeln!(out, "Warning: {warning}"))
}

fn describe(out: &mut dyn Write, item: &Exception) -> io::Result<()> {
    let state = match item.state.as_str() {
        "active" => "● active",
        "expired" => "○ expired",
        _ => "○ revoked",
    };
    let methods = match &item.methods[..] {
        [] => "all methods".into(),
        methods => methods.join(","),
    };
    if item.id > 0 {
        write!(out, "{}  {state}  ", item.id)?;
    }
    writeln!(out, "{}  {methods} {}", item.app, one_line(&item.path))?;
    let place = match &item.location {
        Some(location) => one_line(location),
        None => "whole request".into(),
    };
    writeln!(out, "  Rules   {} in {place}", item.rules.join(", "))?;
    writeln!(out, "  Reason  {}", one_line(&item.reason))?;
    writeln!(out, "  Owner   {}", one_line(&item.owner))?;
    writeln!(out, "  Until   {}", date(item.expires))?;
    if item.id > 0 {
        let last = item.last_used.map(|time| format!(", last {}", date(time)));
        writeln!(out, "  Uses    {}{}", item.used, last.unwrap_or_default())?;
    }
    Ok(())
}

pub fn replay(arguments: &ReplayArgs) -> Result<bool> {
    let yaml = arguments.file.as_deref().map(read).transpose()?;
    let request = ReplayRequest {
        yaml,
        settings: None,
        rule: None,
        app: arguments.app.clone(),
        since_hours: Some(arguments.since),
        limit: arguments.limit,
        enforce: arguments.enforce,
        id: None,
    };
    let server = &arguments.server;
    let result = ask(server, async |client| client.replay(&request).await)?;
    print(server, &result, |out| describe_replay(out, &result))?;
    Ok(true)
}

pub fn history(command: &HistoryCommand) -> Result<bool> {
    match command {
        HistoryCommand::History { server } => {
            let versions = ask(server, async |client| client.versions().await)?;
            print(server, &versions, |out| {
                versions.iter().try_for_each(|version| {
                    writeln!(
                        out,
                        "{:>4}  {}  {}  {}",
                        version.id,
                        date(version.time),
                        one_line(&version.actor),
                        one_line(&version.note)
                    )
                })
            })?;
        }
        HistoryCommand::Show { version, server } => {
            let detail = ask(server, async |client| client.version(*version).await)?;
            print(server, &detail, |out| write!(out, "{}", document(&detail)))?;
        }
        HistoryCommand::Diff { from, to, server } => {
            let (old, new) = ask(server, async |client| {
                let to = match to {
                    Some(to) => *to,
                    None => {
                        let versions = client.versions().await?;
                        versions.first().map_or(*from, |version| version.id)
                    }
                };
                Ok((client.version(*from).await?, client.version(to).await?))
            })?;
            let diff = similar::TextDiff::from_lines(document(&old), document(&new))
                .unified_diff()
                .header(
                    &format!("version {}", old.version.id),
                    &format!("version {}", new.version.id),
                )
                .to_string();
            print(server, &serde_json::json!({ "diff": diff }), |out| {
                if diff.is_empty() {
                    writeln!(out, "No differences.")
                } else {
                    write!(out, "{diff}")
                }
            })?;
        }
        HistoryCommand::Apply {
            file,
            note,
            loosening,
            consent,
            server,
        } => {
            let yaml = read(file)?;
            return change(server, consent, loosening, async |client, step| {
                let change = Change {
                    yaml: yaml.clone(),
                    note: note.clone(),
                    dry_run: step.dry_run,
                    accept_loosening: step.accept_loosening,
                };
                client.apply(&change).await
            });
        }
        HistoryCommand::Rollback {
            version,
            loosening,
            consent,
            server,
        } => {
            return change(server, consent, loosening, async |client, step| {
                let change = Rollback {
                    version: *version,
                    dry_run: step.dry_run,
                    accept_loosening: step.accept_loosening,
                };
                client.rollback(&change).await
            });
        }
    }
    Ok(true)
}

pub(crate) struct Step {
    pub dry_run: bool,
    pub accept_loosening: bool,
}

/// What became of a change.
pub(crate) enum Settled {
    /// It was only asked what would change, or nothing does.
    Shown(Plan),
    Declined,
    Done(Plan),
}

/// Shows what would change, asks, and then does it.
pub(crate) fn change(
    server: &Server,
    consent: &Consent,
    loosening: &Loosening,
    send: impl AsyncFn(Client<'_>, Step) -> Result<Plan, rakitra_client::ClientError>,
) -> Result<bool> {
    match settle(server, consent, loosening, send)? {
        Settled::Shown(plan) => print(server, &plan, |out| describe_change(out, &plan))?,
        Settled::Declined => return Ok(false),
        Settled::Done(plan) => print(server, &plan, |out| describe_done(out, &plan))?,
    }
    Ok(true)
}

/// Like [`change`], for commands that show the result themselves.
pub(crate) fn settle(
    server: &Server,
    consent: &Consent,
    loosening: &Loosening,
    send: impl AsyncFn(Client<'_>, Step) -> Result<Plan, rakitra_client::ClientError>,
) -> Result<Settled> {
    let mut accept_loosening = loosening.accept_loosening;
    if !accept_loosening {
        let step = Step {
            dry_run: true,
            accept_loosening: false,
        };
        let plan = ask(server, async |client| send(client, step).await)?;
        if consent.yes && !plan.loosened.is_empty() {
            bail!(
                "this change weakens protection:\n- {}\nAdd --accept-loosening if you accept \
                 it",
                plan.loosened.join("\n- ")
            );
        }
        if consent.dry_run || plan.diff.is_empty() {
            return Ok(Settled::Shown(plan));
        }
        if !consent.yes && !confirm("Apply this change?", |out| describe_change(out, &plan))? {
            return Ok(Settled::Declined);
        }
        // Only what was shown is accepted. The server asks again when something else came up.
        accept_loosening = !plan.loosened.is_empty();
    }
    let step = Step {
        dry_run: false,
        accept_loosening,
    };
    let plan = ask(server, async |client| send(client, step).await)?;
    Ok(Settled::Done(plan))
}

pub(crate) fn describe_done(out: &mut dyn Write, plan: &Plan) -> io::Result<()> {
    warnings(out, &plan.warnings)?;
    match plan.version {
        Some(version) => writeln!(out, "Applied as version {version}."),
        None => writeln!(out, "No changes."),
    }
}

pub(crate) fn describe_change(out: &mut dyn Write, plan: &Plan) -> io::Result<()> {
    if plan.diff.is_empty() {
        return writeln!(out, "No changes.");
    }
    write!(out, "{}", plan.diff)?;
    if !plan.loosened.is_empty() {
        writeln!(out, "\nThis change weakens protection:")?;
        for item in &plan.loosened {
            writeln!(out, "- {}", one_line(item))?;
        }
    }
    warnings(out, &plan.warnings)
}

/// Shows something on standard error, so that the output only has the result, and asks for
/// agreement.
pub(crate) fn confirm(
    question: &str,
    show: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> Result<bool> {
    let mut text = Vec::new();
    show(&mut text)?;
    let mut err = io::stderr().lock();
    write!(err, "{}", printable(&text))?;
    if !io::stdin().is_terminal() {
        bail!("there is no terminal to ask in. Add --yes if you accept this change");
    }
    write!(err, "\n{question} [y/N] ")?;
    err.flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    let agreed = matches!(answer.trim().to_lowercase().as_str(), "y" | "yes");
    if !agreed {
        writeln!(err, "Cancelled, nothing changed.")?;
    }
    Ok(agreed)
}

pub fn readiness(server: &Server) -> Result<bool> {
    let list = ask(server, async |client| client.readiness().await)?;
    print(server, &list, |out| {
        if list.is_empty() {
            writeln!(out, "No rules are in detect mode.")?;
        }
        for item in &list {
            let state = match item.state.as_str() {
                "ready" => "✓ ready to block",
                "review" => "! needs review",
                _ => "… waiting for data",
            };
            writeln!(out, "{}  {}  {state}: {}", item.app, item.rule, item.why)?;
        }
        Ok(())
    })?;
    Ok(true)
}

/// Fails when something critical was found, so that scripts can use it.
pub fn doctor(server: &Server) -> Result<bool> {
    let findings = ask(server, async |client| client.doctor().await)?;
    print(server, &findings, |out| {
        findings
            .iter()
            .try_for_each(|finding| describe_finding(out, finding))
    })?;
    Ok(!findings.iter().any(|finding| finding.level == "critical"))
}

fn describe_finding(out: &mut dyn Write, finding: &Finding) -> io::Result<()> {
    let level = match finding.level.as_str() {
        "critical" => "✕ critical",
        "medium" => "! medium",
        "info" => "i info  ",
        _ => "✓ good  ",
    };
    let app = finding.app.as_ref().map(|app| format!("{app}: "));
    writeln!(out, "{level}  {}{}", app.unwrap_or_default(), finding.title)?;
    let parts = [
        ("Evidence", &finding.evidence),
        ("Impact", &finding.impact),
        ("Fix", &finding.fix),
    ];
    for (name, text) in parts.into_iter().filter(|(_, text)| !text.is_empty()) {
        writeln!(out, "    {name:<9}  {}", localize(&one_line(text)))?;
    }
    Ok(())
}

pub(crate) fn read(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))
}

fn document(detail: &VersionDetail) -> String {
    let mut text = detail.yaml.clone();
    if !text.ends_with('\n') {
        text.push('\n');
    }
    for line in &detail.exceptions {
        // A comment, so that the output is still a valid configuration.
        text.push_str("# ");
        text.push_str(line);
        text.push('\n');
    }
    text
}
