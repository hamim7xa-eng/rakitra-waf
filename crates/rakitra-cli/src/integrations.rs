// SPDX-License-Identifier: AGPL-3.0-only
//! `metrics`, `notification` and `syslog`: what other programs learn.

use std::cell::RefCell;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use clap::{Args, Subcommand, ValueEnum};
use rakitra_client::text::one_line;
use rakitra_client::{
    ChannelChange, ChannelStatus, MetricsChange, MetricsPlan, Notifications, NotificationsChange,
    SyslogChange, TelegramChange,
};
use rakitra_rules::{SyslogFormat, SyslogProtocol};

use rakitra_client::text::localize;

use crate::manage::{
    Consent, Loosening, Settled, change, date, describe_change, describe_done, read, settle,
};
use crate::{Server, ask, print};

#[derive(Debug, Args)]
pub struct Agreed {
    #[command(flatten)]
    pub(crate) consent: Consent,
    #[command(flatten)]
    pub(crate) loosening: Loosening,
    #[command(flatten)]
    pub(crate) server: Server,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Token {
    /// Leave it as it is
    Keep,
    /// Create a new token and show it once
    New,
    /// No token
    None,
}

#[derive(Debug, Subcommand)]
pub enum MetricsCommand {
    /// Show the current metrics
    Show {
        #[command(flatten)]
        server: Server,
    },
    /// Show the address and state of the endpoint
    Status {
        #[command(flatten)]
        server: Server,
    },
    /// Open the /metrics endpoint for Prometheus
    Set {
        /// IP and port. If empty, keeps the current one, or 127.0.0.1:9100
        #[arg(long)]
        listen: Option<String>,
        #[arg(long, default_value = "keep")]
        token: Token,
        #[command(flatten)]
        agreed: Agreed,
    },
    /// Close the endpoint
    Off {
        #[command(flatten)]
        agreed: Agreed,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Channel {
    Telegram,
    Discord,
    Webhook,
}

impl Channel {
    fn name(self) -> &'static str {
        match self {
            Self::Telegram => "telegram",
            Self::Discord => "discord",
            Self::Webhook => "webhook",
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum NotificationCommand {
    /// Show the channels and their state
    Status {
        #[command(flatten)]
        server: Server,
    },
    /// Show the latest notifications since the service started
    List {
        #[command(flatten)]
        server: Server,
    },
    /// Send to a Telegram chat
    Telegram {
        /// Chat ID, or @channel_name
        #[arg(long, allow_hyphen_values = true)]
        chat: String,
        /// File containing the bot token, or - to read it from stdin
        #[arg(long)]
        token_file: Option<PathBuf>,
        #[command(flatten)]
        agreed: Agreed,
    },
    /// Send to a Discord channel
    Discord {
        /// File containing the Discord webhook address, or - to read it from stdin
        #[arg(long)]
        url_file: PathBuf,
        #[command(flatten)]
        agreed: Agreed,
    },
    /// Send JSON to your own address
    Webhook {
        /// File containing the address, or - to read it from stdin
        #[arg(long)]
        url_file: PathBuf,
        #[command(flatten)]
        agreed: Agreed,
    },
    /// Choose when notifications are sent. Anything not given stays as it is
    When(#[command(flatten)] Box<WhenArgs>),
    /// Remove one channel
    Off {
        channel: Channel,
        #[command(flatten)]
        agreed: Agreed,
    },
    /// Send a test message
    Test {
        channel: Channel,
        #[command(flatten)]
        server: Server,
    },
}

#[derive(Debug, Args)]
pub struct WhenArgs {
    /// Spike in blocked requests
    #[arg(long, value_name = "true|false")]
    spikes: Option<bool>,
    /// Upstream going down and recovering
    #[arg(long, value_name = "true|false")]
    upstreams: Option<bool>,
    /// Certificate about to expire or that could not be issued
    #[arg(long, value_name = "true|false")]
    certificates: Option<bool>,
    /// Every blocked request, grouped during the pause
    #[arg(long, value_name = "true|false")]
    every_block: Option<bool>,
    /// Pause between notifications about the same thing, in minutes
    #[arg(long, value_name = "MINUTES")]
    pause: Option<u32>,
    #[command(flatten)]
    agreed: Agreed,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Protocol {
    Tls,
    Tcp,
    Udp,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Format {
    Json,
    Cef,
}

#[derive(Debug, Subcommand)]
pub enum SyslogCommand {
    /// Show the address, connection, and queue
    Status {
        #[command(flatten)]
        server: Server,
    },
    /// Send events and the audit log to a syslog server
    Set {
        /// host:port, e.g. siem.example.com:6514
        address: String,
        #[arg(long, default_value = "tls")]
        protocol: Protocol,
        #[arg(long, default_value = "json")]
        format: Format,
        /// PEM file on this server with the CA that signed the SIEM certificate
        #[arg(long)]
        ca: Option<String>,
        #[command(flatten)]
        agreed: Agreed,
    },
    /// Stop sending
    Off {
        #[command(flatten)]
        agreed: Agreed,
    },
    /// Send a test message
    Test {
        #[command(flatten)]
        server: Server,
    },
}

pub fn metrics(command: &MetricsCommand) -> Result<bool> {
    let (enabled, listen, token, agreed) = match command {
        MetricsCommand::Show { server } => {
            let text = ask(server, async |client| client.metrics().await)?;
            print(server, &text, |out| write!(out, "{text}"))?;
            return Ok(true);
        }
        MetricsCommand::Status { server } => {
            let found = ask(server, async |client| client.integrations().await)?.metrics;
            print(server, &found, |out| match &found {
                None => writeln!(out, "The metrics endpoint is off."),
                Some(metrics) => {
                    writeln!(out, "Address  http://{}/metrics", metrics.listen)?;
                    let token = if metrics.token { "required" } else { "none" };
                    writeln!(out, "Token    {token}")?;
                    let state = match (&metrics.error, metrics.listening) {
                        (Some(error), _) => format!("✕ {}", one_line(error)),
                        (None, true) => "✓ ready".into(),
                        (None, false) => "opening".into(),
                    };
                    writeln!(out, "Status   {state}")
                }
            })?;
            return Ok(true);
        }
        MetricsCommand::Set {
            listen,
            token,
            agreed,
        } => (true, listen, *token, agreed),
        MetricsCommand::Off { agreed } => (false, &None, Token::Keep, agreed),
    };
    let server = &agreed.server;
    let present = match listen {
        Some(listen) => Some(listen.clone()),
        None => {
            let found = ask(server, async |client| client.integrations().await)?;
            found.metrics.map(|metrics| metrics.listen)
        }
    };
    let request = MetricsChange {
        enabled,
        listen: present.unwrap_or_else(|| "127.0.0.1:9100".into()),
        token: match token {
            Token::Keep => "keep",
            Token::New => "new",
            Token::None => "none",
        }
        .into(),
        dry_run: true,
        accept_loosening: false,
    };
    let secret = RefCell::new(None);
    let settled = settle(
        server,
        &agreed.consent,
        &agreed.loosening,
        async |client, step| {
            let request = MetricsChange {
                dry_run: step.dry_run,
                accept_loosening: step.accept_loosening,
                ..request.clone()
            };
            let done = client.set_metrics(&request).await?;
            secret.replace(done.token);
            Ok(done.plan)
        },
    )?;
    let (plan, done) = match settled {
        Settled::Shown(plan) => (plan, false),
        Settled::Done(plan) => (plan, true),
        Settled::Declined => return Ok(false),
    };
    let answer = MetricsPlan {
        plan,
        token: secret.into_inner(),
    };
    print(server, &answer, |out| {
        if !done {
            return describe_change(out, &answer.plan);
        }
        describe_done(out, &answer.plan)?;
        if let Some(token) = &answer.token {
            writeln!(out, "\nMetrics token, shown only once:\n{token}")?;
        }
        Ok(())
    })?;
    Ok(true)
}

/// The content of a file, or of standard input. Not an argument, because other people on this
/// computer can see those.
pub(crate) fn secret(path: &Path) -> Result<String> {
    if path == Path::new("-") {
        let mut text = String::new();
        io::stdin().read_to_string(&mut text)?;
        return Ok(text);
    }
    read(path)
}

pub fn notifications(command: &NotificationCommand) -> Result<bool> {
    let agreed = match command {
        NotificationCommand::Status { server } => {
            let found = ask(server, async |client| client.integrations().await)?;
            let found = found.notifications;
            print(server, &found, |out| describe(out, &found))?;
            return Ok(true);
        }
        NotificationCommand::List { server } => {
            let alerts = ask(server, async |client| client.alerts().await)?;
            print(server, &alerts, |out| {
                if alerts.is_empty() {
                    writeln!(out, "No notifications since the service started.")?;
                }
                let mut alerts = alerts.iter();
                alerts.try_for_each(|alert| {
                    writeln!(out, "{}  {}", date(alert.time), one_line(&alert.text))
                })
            })?;
            return Ok(true);
        }
        NotificationCommand::Test { channel, server } => return test(server, channel.name()),
        NotificationCommand::Telegram { agreed, .. }
        | NotificationCommand::Discord { agreed, .. }
        | NotificationCommand::Webhook { agreed, .. }
        | NotificationCommand::Off { agreed, .. } => agreed,
        NotificationCommand::When(arguments) => &arguments.agreed,
    };
    let server = &agreed.server;
    let now = ask(server, async |client| client.integrations().await)?;
    let mut request = now.notifications.unchanged();
    let address = |path: &PathBuf| {
        Ok::<_, anyhow::Error>(Some(ChannelChange {
            url: Some(secret(path)?),
        }))
    };
    match command {
        NotificationCommand::Telegram {
            chat, token_file, ..
        } => {
            request.telegram = Some(TelegramChange {
                chat_id: chat.clone(),
                token: token_file.as_deref().map(secret).transpose()?,
            });
        }
        NotificationCommand::Discord { url_file, .. } => request.discord = address(url_file)?,
        NotificationCommand::Webhook { url_file, .. } => request.webhook = address(url_file)?,
        NotificationCommand::Off { channel, .. } => {
            let there = match channel {
                Channel::Telegram => request.telegram.take().is_some(),
                Channel::Discord => request.discord.take().is_some(),
                Channel::Webhook => request.webhook.take().is_some(),
            };
            if !there {
                bail!("the {} channel is not set up", channel.name());
            }
        }
        NotificationCommand::When(when) => {
            let switches = [
                (&mut request.block_spikes, when.spikes),
                (&mut request.upstreams, when.upstreams),
                (&mut request.certificates, when.certificates),
                (&mut request.every_block, when.every_block),
            ];
            for (place, wanted) in switches {
                *place = wanted.unwrap_or(*place);
            }
            request.pause_minutes = when.pause.unwrap_or(request.pause_minutes);
        }
        _ => {}
    }
    change(
        server,
        &agreed.consent,
        &agreed.loosening,
        async |client, step| {
            let request = NotificationsChange {
                dry_run: step.dry_run,
                accept_loosening: step.accept_loosening,
                ..request.clone()
            };
            client.set_notifications(&request).await
        },
    )
}

fn describe(out: &mut dyn Write, found: &Notifications) -> io::Result<()> {
    let mut channel = |name: &str, target: Option<(String, &ChannelStatus)>| match target {
        None => writeln!(out, "{name:<9} ○ not set up"),
        Some((target, status)) => {
            let state = match (&status.error, status.last_sent) {
                (Some(error), _) => format!("✕ {}", one_line(error)),
                (None, Some(time)) => format!("✓ last sent {}", date(time)),
                (None, None) => "no messages yet".into(),
            };
            writeln!(out, "{name:<9} ● {}  {state}", one_line(&target))
        }
    };
    let telegram = found.telegram.as_ref();
    channel(
        "Telegram",
        telegram.map(|telegram| (format!("chat {}", telegram.chat_id), &telegram.status)),
    )?;
    for (name, place) in [("Discord", &found.discord), ("Webhook", &found.webhook)] {
        let place = place.as_ref().map(|place| {
            let server = place.server.clone();
            let server = server.unwrap_or_else(|| "address cannot be read".into());
            (server, &place.status)
        });
        channel(name, place)?;
    }
    writeln!(out)?;
    for (name, on) in [
        ("Block spike", found.block_spikes),
        ("Upstream down", found.upstreams),
        ("Certificate", found.certificates),
        ("Every block", found.every_block),
    ] {
        writeln!(out, "{} {name}", if on { "●" } else { "○" })?;
    }
    writeln!(out, "Pause: {} minutes", found.pause_minutes)
}

fn test(server: &Server, target: &str) -> Result<bool> {
    let done = ask(server, async |client| client.test_integration(target).await)?;
    print(server, &done, |out| {
        writeln!(out, "✓ {}", localize(&done.message))
    })?;
    Ok(true)
}

pub fn syslog(command: &SyslogCommand) -> Result<bool> {
    let nothing = SyslogChange {
        enabled: false,
        address: String::new(),
        protocol: SyslogProtocol::default(),
        format: SyslogFormat::default(),
        ca: None,
        dry_run: true,
        accept_loosening: false,
    };
    let (request, agreed) = match command {
        SyslogCommand::Status { server } => {
            let found = ask(server, async |client| client.integrations().await)?.syslog;
            print(server, &found, |out| match &found {
                None => writeln!(out, "Syslog is off."),
                Some(syslog) => {
                    let status = &syslog.status;
                    writeln!(out, "Target   {}", one_line(&syslog.address))?;
                    let state = match (&status.error, status.connected) {
                        (Some(error), _) => format!("✕ {}", one_line(error)),
                        (None, true) => "✓ connected".into(),
                        (None, false) => "connecting".into(),
                    };
                    writeln!(out, "Status   {state}")?;
                    writeln!(out, "Sent     {}", status.sent)?;
                    writeln!(out, "Queued   {}", status.waiting)?;
                    writeln!(out, "Dropped  {}", status.dropped)
                }
            })?;
            return Ok(true);
        }
        SyslogCommand::Test { server } => return test(server, "syslog"),
        SyslogCommand::Set {
            address,
            protocol,
            format,
            ca,
            agreed,
        } => {
            let request = SyslogChange {
                enabled: true,
                address: address.clone(),
                protocol: match protocol {
                    Protocol::Tls => SyslogProtocol::Tls,
                    Protocol::Tcp => SyslogProtocol::Tcp,
                    Protocol::Udp => SyslogProtocol::Udp,
                },
                format: match format {
                    Format::Json => SyslogFormat::Json,
                    Format::Cef => SyslogFormat::Cef,
                },
                ca: ca.clone(),
                ..nothing
            };
            (request, agreed)
        }
        SyslogCommand::Off { agreed } => (nothing, agreed),
    };
    change(
        &agreed.server,
        &agreed.consent,
        &agreed.loosening,
        async |client, step| {
            let request = SyslogChange {
                dry_run: step.dry_run,
                accept_loosening: step.accept_loosening,
                ..request.clone()
            };
            client.set_syslog(&request).await
        },
    )
}
