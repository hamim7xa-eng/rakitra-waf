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
use crate::ui::{
    Cx, Keys, List, Screen, Slot, Text, clean, number, pair, rule, span, verdict, wrap,
};
use crate::words::{read_seconds, seconds};

const NEEDS_ONE: &str =
    "Can only be left empty if it was filled in before. It is never shown again.";

#[derive(Default)]
pub struct Metrics {
    all: Slot<Integrations>,
}

fn change_metrics(change: MetricsChange) -> Review {
    Review::new("Monitoring", "metrics", async move |client, step: Step| {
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
        "Keep the one it has"
    } else {
        "No token"
    };
    let tokens = [
        ("keep", keep),
        ("new", "Make a new one"),
        ("none", "Do not ask for one"),
    ];
    let form = Form::default()
        .text(
            "Address",
            "IP of this server and a port. 127.0.0.1 means only programs on this server.",
            listen,
        )
        .choice(
            "Token",
            "Needed when other computers can reach the address. The connection is not encrypted.",
            tokens,
            "keep",
        );
    FormWindow::new("Share the numbers", form, |form, cx| {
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
        "Monitoring".into()
    }

    fn about(&self) -> &'static str {
        "Do you use Prometheus or Grafana? Let them read how busy this server is, how much it \
         blocks, and if your applications answer."
    }

    fn keys(&self) -> Keys {
        vec![("e", "turn on or change"), ("d", "turn off")]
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
        let Some(all) = &self.all.value else {
            let line = self.all.missing(theme).unwrap_or_default();
            frame.render_widget(line, area);
            return;
        };
        let Some(metrics) = &all.metrics else {
            let text = "Nothing is shared. Press e to turn it on. Only totals are shared, for \
                        example the number of requests per application, and nothing about single \
                        visitors or what they sent.";
            let lines = verdict(theme, Tone::Muted, "This is off", text);
            Text::new(lines).draw(frame, area, theme);
            return;
        };
        let mut lines = match (&metrics.error, metrics.listening) {
            (Some(error), _) => verdict(theme, Tone::Bad, "Monitoring cannot start", error),
            (None, true) => verdict(
                theme,
                Tone::Good,
                "Ready to be read",
                "Add this address to prometheus.yml, and restart Prometheus. Grafana then reads \
                 from Prometheus.",
            ),
            (None, false) => verdict(
                theme,
                Tone::Muted,
                "Starting…",
                "The address opens in a moment.",
            ),
        };
        let address = format!("http://{}/metrics", metrics.listen);
        let token = if metrics.token {
            "required"
        } else {
            "not needed"
        };
        lines.extend([
            Line::default(),
            pair(theme, "Address", address),
            pair(theme, "Token", token),
        ]);
        Text::new(lines).draw(frame, area, theme);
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
    ("webhook", "Another program"),
    ("syslog", "Log server"),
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
    Review::new("Log server", "syslog", async move |client, step: Step| {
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
        .text(
            "Chat",
            "The number of the chat, or the @name of a channel.",
            chat,
        )
        .secret("Bot token", NEEDS_ONE);
    let now = now.unchanged();
    FormWindow::new("Telegram", form, move |form, cx| {
        let telegram = TelegramChange {
            chat_id: form.needs("Chat")?,
            token: form.some("Bot token"),
        };
        cx.push(change_notifications(NotificationsChange {
            telegram: Some(telegram),
            ..now.clone()
        }));
        Ok(())
    })
    .about("Talk to @BotFather in Telegram to make a bot. It gives you the token.")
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
    .about(if is_discord {
        "In Discord, open Server Settings, Integrations, Webhooks, and copy the address of a webhook."
    } else {
        "For your own script or another tool. It must accept JSON over POST."
    })
}

fn moments_form(now: &Notifications) -> FormWindow {
    let form = Form::default()
        .yes_no(
            "An attack is going on",
            "At least 50 blocked requests in a minute, and 5 times more than usual.",
            now.block_spikes,
        )
        .yes_no(
            "An application is down",
            "And again when it is back.",
            now.upstreams,
        )
        .yes_no(
            "A certificate needs you",
            "It ends within 14 days, or a new one could not be requested.",
            now.certificates,
        )
        .yes_no(
            "Every blocked request",
            "This can be a lot. The messages contain the IP of the visitor.",
            now.every_block,
        )
        .text(
            "Wait in between",
            "Before another message about the same thing, so that one problem does not fill your phone.",
            &seconds(u64::from(now.pause_minutes) * 60),
        );
    let now = now.unchanged();
    FormWindow::new("When do you want a message?", form, move |form, cx| {
        let pause = read_seconds(form.get("Wait in between"))?;
        if pause == 0 || !pause.is_multiple_of(60) {
            return Err("wait a whole number of minutes, such as 10 minutes".into());
        }
        let pause = u32::try_from(pause / 60);
        cx.push(change_notifications(NotificationsChange {
            block_spikes: form.is("An attack is going on"),
            upstreams: form.is("An application is down"),
            certificates: form.is("A certificate needs you"),
            every_block: form.is("Every blocked request"),
            pause_minutes: pause.map_err(|_| "that is too long")?,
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
            "Address",
            "The name or IP, a colon, and the port, e.g. siem.example.com:6514.",
            present.map_or("", |syslog| &syslog.address),
        )
        .choice(
            "Connection",
            "With TCP and UDP, others on the network can read along.",
            [("tls", "Encrypted (TLS)"), ("tcp", "TCP"), ("udp", "UDP")],
            &protocol,
        )
        .choice("Format", "", [("json", "JSON"), ("cef", "CEF")], &format)
        .text(
            "CA file",
            "Your own certificate authority: a PEM file on the server. Empty for a public one.",
            present
                .and_then(|syslog| syslog.ca.as_deref())
                .unwrap_or_default(),
        );
    FormWindow::new("Log server (SIEM)", form, |form, cx| {
        let read = |label| serde_json::Value::from(form.get(label));
        let wrong = |_| "unknown choice".to_owned();
        cx.push(change_syslog(SyslogChange {
            enabled: true,
            address: form.needs("Address")?,
            protocol: serde_json::from_value(read("Connection")).map_err(wrong)?,
            format: serde_json::from_value(read("Format")).map_err(wrong)?,
            ca: form.some("CA file"),
            dry_run: true,
            accept_loosening: false,
        }));
        Ok(())
    })
    .about("Sends every event, and who did what, to a program such as Splunk, Wazuh, or Graylog. Passwords and tokens are masked, but the IPs of visitors are included.")
}

fn channel_state(theme: Theme, status: &ChannelStatus) -> Span<'static> {
    match (&status.error, status.last_sent) {
        (Some(error), _) => theme.span(format!("✕ {}", clean(error)), Tone::Bad),
        (None, Some(time)) => {
            theme.span(format!("● On, last sent {} UTC", moment(time)), Tone::Good)
        }
        (None, None) => theme.span("● On, nothing sent yet", Tone::Good),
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
                    "{} sent, {} waiting, {} lost",
                    number(status.sent),
                    status.waiting,
                    number(status.dropped)
                );
                let state = match (&status.error, status.connected) {
                    (Some(error), _) => theme.span(format!("✕ {}", clean(error)), Tone::Bad),
                    (None, true) => theme.span(format!("● {counts}"), Tone::Good),
                    (None, false) => theme.span("◐ Connecting", Tone::Attention),
                };
                (syslog.address.clone(), state)
            }),
        ]
    }
}

impl Screen for Outlets {
    fn title(&self) -> String {
        "Notifications".into()
    }

    fn about(&self) -> &'static str {
        "Get a message when something needs you. Everything is off until you turn it on."
    }

    fn keys(&self) -> Keys {
        vec![
            ("Enter", "set up"),
            ("u", "send a test"),
            ("w", "when"),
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
                let about = format!(
                    "One test message is sent to {name}, with the settings that are in use."
                );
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
            (now.block_spikes, "an attack is going on"),
            (now.upstreams, "an application is down"),
            (now.certificates, "a certificate needs you"),
            (now.every_block, "every blocked request"),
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
        let when = format!(
            "You get a message when: {on}. Between two about the same thing: {} min.",
            now.pause_minutes
        );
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
            ("SEND TO", Constraint::Length(15)),
            ("WHERE", Constraint::Fill(2)),
            ("STATUS", Constraint::Fill(3)),
        ];
        let rows = Self::rows(theme, all).into_iter().zip(TARGETS);
        let rows = rows.map(|(row, (_, name))| {
            let (to, state) = row.unwrap_or_else(|| {
                let state = theme.span("○ Off", Tone::Muted);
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
            "Latest messages (UTC)",
        );
        let alerts = self.alerts.value.as_deref().unwrap_or_default();
        let lines: Vec<Line> = if alerts.is_empty() {
            let none = "Nothing happened since the service started.";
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
