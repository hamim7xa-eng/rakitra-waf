// SPDX-License-Identifier: AGPL-3.0-only
//! Metrics (T09), notifications and SIEM (T10).

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::{
    Alert, ChannelChange, ChannelStatus, Integrations, MetricsChange, Notifications,
    NotificationsChange, SyslogChange, TelegramChange,
};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};

use super::moment;
use crate::form::{Form, FormWindow};
use crate::review::{Review, Step};
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, List, Screen, Slot, Text, clean, number, pair, rule, span, wrap};

const NEEDS_ONE: &str = "Can only be left empty if it was filled in before.";

#[derive(Default)]
pub struct Metrics {
    all: Slot<Integrations>,
}

fn change_metrics(change: MetricsChange) -> Review {
    Review::new("Metrics", "metrics", async move |client, step: Step| {
        let change = MetricsChange {
            dry_run: step.dry_run,
            accept_loosening: step.accept_loosening,
            ..change.clone()
        };
        client.set_metrics(&change).await
    })
}

fn metrics_form(present: Option<&rakitra_client::Metrics>) -> FormWindow {
    let listen = present.map_or("127.0.0.1:9100", |metrics| &metrics.listen);
    let keep = if present.is_some_and(|metrics| metrics.token) {
        "Keep the current one"
    } else {
        "No token"
    };
    let tokens = [("keep", keep), ("new", "Create new"), ("none", "Remove")];
    let form = Form::default()
        .text("Address", "IP and port for Prometheus.", listen)
        .choice(
            "Token",
            "Required if other computers can reach the address. The connection does not use TLS.",
            tokens,
            "keep",
        );
    FormWindow::new("Prometheus metrics", form, |form, cx| {
        cx.push(change_metrics(MetricsChange {
            enabled: true,
            listen: form.needs("Address")?,
            token: form.get("Token").into(),
            dry_run: true,
            accept_loosening: false,
        }));
        Ok(())
    })
}

impl Screen for Metrics {
    fn title(&self) -> String {
        "Metrics".into()
    }

    fn keys(&self) -> Keys {
        vec![("e", "set up"), ("d", "turn off")]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.all
            .load(cx, async |client| client.integrations().await);
    }

    fn tick(&mut self, cx: &mut Cx) {
        if !self.all.is_running() {
            self.load(cx);
        }
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.all.poll();
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        let Some(all) = &self.all.value else {
            return false;
        };
        match (key.code, &all.metrics) {
            (KeyCode::Char('e'), present) => cx.push(metrics_form(present.as_ref())),
            (KeyCode::Char('d'), Some(present)) => cx.push(change_metrics(MetricsChange {
                enabled: false,
                listen: present.listen.clone(),
                token: "keep".into(),
                dry_run: true,
                accept_loosening: false,
            })),
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let mut lines: Vec<Line> = self.all.missing(theme).into_iter().collect();
        if let Some(all) = &self.all.value {
            lines = vec![Line::default()];
            match &all.metrics {
                None => lines.push(pair(theme, "Prometheus", theme.span("○ Off", Tone::Muted))),
                Some(metrics) => {
                    let state = match (&metrics.error, metrics.listening) {
                        (Some(error), _) => theme.span(format!("✕ {}", clean(error)), Tone::Bad),
                        (None, true) => theme.span("● Ready to read", Tone::Good),
                        (None, false) => theme.span("◐ Opening", Tone::Attention),
                    };
                    let token = if metrics.token { "required" } else { "none" };
                    lines.push(pair(theme, "Prometheus", state));
                    let address = format!("http://{}/metrics", metrics.listen);
                    lines.push(pair(theme, "Address", address));
                    lines.push(pair(theme, "Token", token));
                }
            }
            lines.push(Line::default());
            let later = "Network metrics from eBPF arrive in stage 7.";
            lines.push(theme.span(later, Tone::Muted).into());
        }
        for (line, row) in lines.iter().zip(area.rows()) {
            frame.render_widget(line, row);
        }
    }
}

/// Where messages go, and what was told lately.
#[derive(Default)]
pub struct Outlets {
    all: Slot<Integrations>,
    alerts: Slot<Vec<Alert>>,
    list: List,
}

/// In the order of the list.
const TARGETS: [(&str, &str); 4] = [
    ("telegram", "Telegram"),
    ("discord", "Discord"),
    ("webhook", "Webhook"),
    ("syslog", "Syslog"),
];

fn change_notifications(change: NotificationsChange) -> Review {
    Review::new(
        "Notifications",
        "notifications",
        async move |client, step: Step| {
            let change = NotificationsChange {
                dry_run: step.dry_run,
                accept_loosening: step.accept_loosening,
                ..change.clone()
            };
            client.set_notifications(&change).await
        },
    )
}

fn change_syslog(change: SyslogChange) -> Review {
    Review::new("SIEM", "syslog", async move |client, step: Step| {
        let change = SyslogChange {
            dry_run: step.dry_run,
            accept_loosening: step.accept_loosening,
            ..change.clone()
        };
        client.set_syslog(&change).await
    })
}

fn telegram_form(now: &Notifications) -> FormWindow {
    let present = now.telegram.as_ref();
    let chat = present.map_or("", |telegram| &telegram.chat_id);
    let form = Form::default()
        .text("Chat", "Chat ID, or @channel_name.", chat)
        .secret("Token bot", NEEDS_ONE);
    let now = now.unchanged();
    FormWindow::new("Telegram", form, move |form, cx| {
        let telegram = TelegramChange {
            chat_id: form.needs("Chat")?,
            token: form.some("Token bot"),
        };
        cx.push(change_notifications(NotificationsChange {
            telegram: Some(telegram),
            ..now.clone()
        }));
        Ok(())
    })
    .about("The bot token comes from @BotFather and is never shown again.")
}

fn address_form(now: &Notifications, name: &'static str) -> FormWindow {
    let form = Form::default().secret("Address", NEEDS_ONE);
    let now = now.unchanged();
    let is_discord = name == "Discord";
    FormWindow::new(name, form, move |form, cx| {
        let mut change = now.clone();
        let place = if is_discord {
            &mut change.discord
        } else {
            &mut change.webhook
        };
        *place = Some(ChannelChange {
            url: form.some("Address"),
        });
        cx.push(change_notifications(change));
        Ok(())
    })
    .about("The webhook address is secret and is never shown again.")
}

fn moments_form(now: &Notifications) -> FormWindow {
    let form = Form::default()
        .yes_no(
            "Block spike",
            "At least 50 in 1 minute, and 5 times more than usual.",
            now.block_spikes,
        )
        .yes_no("Upstream down", "And when it recovers.", now.upstreams)
        .yes_no(
            "Certificate",
            "Expires within 14 days, or could not be issued.",
            now.certificates,
        )
        .yes_no(
            "Every block",
            "Grouped during the pause. Includes visitor IP addresses.",
            now.every_block,
        )
        .text(
            "Pause (minutes)",
            "The shortest time between two messages about the same thing.",
            &now.pause_minutes.to_string(),
        );
    let now = now.unchanged();
    FormWindow::new("When to send notifications", form, move |form, cx| {
        let pause = form.get("Pause (minutes)").parse();
        cx.push(change_notifications(NotificationsChange {
            block_spikes: form.is("Block spike"),
            upstreams: form.is("Upstream down"),
            certificates: form.is("Certificate"),
            every_block: form.is("Every block"),
            pause_minutes: pause.map_err(|_| "Pause must be a number of minutes")?,
            ..now.clone()
        }));
        Ok(())
    })
}

fn syslog_form(present: Option<&rakitra_client::Syslog>) -> FormWindow {
    let text = |value: serde_json::Value| value.as_str().unwrap_or_default().to_owned();
    let (protocol, format) = present.map_or(("tls".into(), "json".into()), |syslog| {
        let protocol = serde_json::to_value(syslog.protocol).unwrap_or_default();
        let format = serde_json::to_value(syslog.format).unwrap_or_default();
        (text(protocol), text(format))
    });
    let form = Form::default()
        .text(
            "Server",
            "host:port, e.g. siem.example.com:6514.",
            present.map_or("", |syslog| &syslog.address),
        )
        .choice(
            "Connection",
            "TCP and UDP are not encrypted.",
            [("tls", "TLS"), ("tcp", "TCP"), ("udp", "UDP")],
            &protocol,
        )
        .choice("Format", "", [("json", "JSON"), ("cef", "CEF")], &format)
        .text(
            "File CA",
            "Path to a PEM file on the WAF server. Empty if the certificate is from a public CA.",
            present
                .and_then(|syslog| syslog.ca.as_deref())
                .unwrap_or_default(),
        );
    FormWindow::new("SIEM over syslog", form, |form, cx| {
        let read = |label| serde_json::Value::from(form.get(label));
        let wrong = |_| "unknown choice".to_owned();
        cx.push(change_syslog(SyslogChange {
            enabled: true,
            address: form.needs("Server")?,
            protocol: serde_json::from_value(read("Connection")).map_err(wrong)?,
            format: serde_json::from_value(read("Format")).map_err(wrong)?,
            ca: form.some("File CA"),
            dry_run: true,
            accept_loosening: false,
        }));
        Ok(())
    })
    .about("Events and the audit log are sent. Secrets are masked, visitor IPs are not.")
}

fn channel_state(theme: Theme, status: &ChannelStatus) -> Span<'static> {
    match (&status.error, status.last_sent) {
        (Some(error), _) => theme.span(format!("✕ {}", clean(error)), Tone::Bad),
        (None, Some(time)) => theme.span(format!("✓ sent {} UTC", moment(time)), Tone::Good),
        (None, None) => theme.span("no messages yet", Tone::Muted),
    }
}

impl Outlets {
    /// Of each target: where it goes and how it is. `None` when it is off.
    fn rows(theme: Theme, all: &Integrations) -> [Option<(String, Span<'static>)>; 4] {
        let now = &all.notifications;
        let channel = |channel: &Option<rakitra_client::Channel>| {
            channel.as_ref().map(|channel| {
                let server = channel.server.clone();
                let server = server.unwrap_or_else(|| "address cannot be read".into());
                (server, channel_state(theme, &channel.status))
            })
        };
        [
            now.telegram.as_ref().map(|telegram| {
                let state = channel_state(theme, &telegram.status);
                (format!("chat {}", telegram.chat_id), state)
            }),
            channel(&now.discord),
            channel(&now.webhook),
            all.syslog.as_ref().map(|syslog| {
                let status = &syslog.status;
                let counts = format!(
                    "sent {}, queued {}, dropped {}",
                    number(status.sent),
                    status.waiting,
                    number(status.dropped)
                );
                let state = match (&status.error, status.connected) {
                    (Some(error), _) => theme.span(format!("✕ {}", clean(error)), Tone::Bad),
                    (None, true) => theme.span(format!("✓ {counts}"), Tone::Good),
                    (None, false) => theme.span("◐ connecting", Tone::Attention),
                };
                (syslog.address.clone(), state)
            }),
        ]
    }
}

impl Screen for Outlets {
    fn title(&self) -> String {
        "Notifications and SIEM".into()
    }

    fn keys(&self) -> Keys {
        vec![
            ("Enter", "set up"),
            ("u", "send test"),
            ("w", "when to send"),
            ("d", "turn off"),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.all
            .load(cx, async |client| client.integrations().await);
        self.alerts.load(cx, async |client| client.alerts().await);
    }

    fn tick(&mut self, cx: &mut Cx) {
        if !self.all.is_running() && !self.alerts.is_running() {
            self.load(cx);
        }
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.all.poll();
        self.alerts.poll();
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        let Some(all) = &self.all.value else {
            return false;
        };
        let now = &all.notifications;
        let chosen = self.list.selected().unwrap_or(0);
        let Some((target, name)) = TARGETS.get(chosen).copied() else {
            return false;
        };
        let is_on = Self::rows(cx.theme, all)[chosen].is_some();
        match key.code {
            KeyCode::Char('w') => cx.push(moments_form(now)),
            KeyCode::Enter => cx.push(match target {
                "telegram" => telegram_form(now),
                "syslog" => syslog_form(all.syslog.as_ref()),
                _ => address_form(now, name),
            }),
            KeyCode::Char('u') if is_on => {
                let about =
                    format!("One test message is sent to {name}, using the current settings.");
                cx.push(Review::act("Send test", "", about, async move |client| {
                    client.test_integration(target).await
                }));
            }
            KeyCode::Char('d') if is_on => {
                let mut change = now.unchanged();
                match target {
                    "telegram" => change.telegram = None,
                    "discord" => change.discord = None,
                    "webhook" => change.webhook = None,
                    _ => {
                        cx.push(change_syslog(SyslogChange {
                            enabled: false,
                            address: String::new(),
                            protocol: Default::default(),
                            format: Default::default(),
                            ca: None,
                            dry_run: true,
                            accept_loosening: false,
                        }));
                        return true;
                    }
                }
                cx.push(change_notifications(change));
            }
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let Some(all) = &self.all.value else {
            let line = self.all.missing(theme).unwrap_or_default();
            frame.render_widget(line, area);
            return;
        };
        let now = &all.notifications;
        let on = [
            (now.block_spikes, "block spike"),
            (now.upstreams, "upstream down"),
            (now.certificates, "certificate"),
            (now.every_block, "every block"),
        ];
        let on: Vec<_> = on
            .iter()
            .filter(|(on, _)| *on)
            .map(|(_, name)| *name)
            .collect();
        let on = if on.is_empty() {
            "never".into()
        } else {
            on.join(", ")
        };
        let when = format!("Notifications: {on}. Pause: {} minutes.", now.pause_minutes);
        let when = wrap(&[theme.span(when, Tone::Muted).into()], area.width);
        let when_height = u16::try_from(when.len()).unwrap_or(1);
        let [table, moments, head, recent] = Layout::vertical([
            Constraint::Length(6),
            Constraint::Length(when_height),
            Constraint::Length(2),
            Constraint::Fill(1),
        ])
        .areas(area);
        let columns = [
            ("TARGET", Constraint::Length(9)),
            ("TO", Constraint::Fill(1)),
            ("STATE", Constraint::Fill(2)),
        ];
        let rows = Self::rows(theme, all).into_iter().zip(TARGETS);
        let rows = rows.map(|(row, (_, name))| {
            let (to, state) = row.unwrap_or_else(|| {
                let state = theme.span("○ not set", Tone::Muted);
                (String::new(), state)
            });
            vec![span(name), span(clean(&to)), state]
        });
        self.list
            .draw(frame, table, theme, &columns, rows.collect(), "");
        for (line, row) in when.iter().zip(moments.rows()) {
            frame.render_widget(line, row);
        }
        rule(
            frame,
            Rect {
                y: head.y + 1,
                height: 1,
                ..head
            },
            theme,
            "Latest notifications (UTC)",
        );
        let alerts = self.alerts.value.as_deref().unwrap_or_default();
        let lines: Vec<Line> = if alerts.is_empty() {
            let none = "None since the service started.";
            vec![theme.span(none, Tone::Muted).into()]
        } else {
            let line = |alert: &Alert| {
                let time = theme.span(format!("{}  ", moment(alert.time)), Tone::Muted);
                Line::from(vec![time, span(clean(&alert.text))])
            };
            alerts.iter().map(line).collect()
        };
        Text::new(lines).draw(frame, recent, theme);
    }
}
