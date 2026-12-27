// SPDX-License-Identifier: AGPL-3.0-only
//! Adds an application in the same five steps as the panel (EZ-08).

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::{
    AcmeConsent, AppChange, AppOptions, CertificateUpload, UpstreamAnswer, UpstreamTest,
};
use rakitra_rules::Profile;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;
use serde_json::{Value, json};

use super::app::AppView;
use super::apps::Check;
use super::read;
use crate::form::{Answer, FORM_KEYS, Form};
use crate::review::{Review, Step};
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, Reader, Screen, Slot, clean, span, wrap};

const STEPS: [&str; 5] = ["Address", "Type", "Certificate", "Protection", "Test"];

pub struct Wizard {
    options: Slot<AppOptions>,
    /// Of the first four steps. The last one is a window after the application was added.
    forms: Vec<Form>,
    step: usize,
    upstreams: Slot<Vec<(String, UpstreamAnswer)>>,
    error: String,
}

impl Default for Wizard {
    fn default() -> Self {
        let address = Form::default()
            .text(
                "Name",
                "Lowercase letters, numbers, and hyphens. Cannot be changed later.",
                "",
            )
            .text(
                "Domain",
                "E.g. shop.example.com. Separate with commas if there is more than one.",
                "",
            )
            .text(
                "Upstream",
                "Your application's address: host:port, http://host, or https://host.",
                "",
            )
            .yes_no(
                "HTTP/2 to upstream",
                "Only if your application supports it.",
                false,
            )
            .text(
                "Trusted proxies",
                "IP or CIDR of a load balancer in front of this server. Leave empty if there is none.",
                "",
            );
        Self {
            options: Slot::default(),
            forms: vec![address],
            step: 0,
            upstreams: Slot::default(),
            error: String::new(),
        }
    }
}

impl Wizard {
    fn form(&self, step: usize) -> Form {
        let options = self.options.value.as_ref();
        match step {
            1 => {
                let profiles = options
                    .map(|options| &*options.profiles)
                    .unwrap_or_default();
                let profiles = profiles.iter().map(|profile| {
                    let id = serde_json::to_value(profile.id).unwrap_or_default();
                    (
                        id.as_str().unwrap_or_default().to_owned(),
                        profile.title.clone(),
                    )
                });
                Form::default().choice(
                    "Application type",
                    "Adds matching rules, starting in detect mode.",
                    profiles.collect::<Vec<_>>(),
                    "general",
                )
            }
            2 => {
                let mut sources = vec![("none", "No TLS")];
                if options.is_some_and(|options| options.https) {
                    if options.is_some_and(|options| options.http) {
                        sources.push(("acme", "Automatic from Let's Encrypt"));
                    }
                    sources.push(("file", "Your own certificate file"));
                }
                Form::default()
                    .choice(
                        "Source",
                        "Needs proxy.listen_tls in the configuration file.",
                        sources,
                        "none",
                    )
                    .text("Email", "For Let's Encrypt. Optional.", "")
                    .yes_no(
                        "Accept terms",
                        "Let's Encrypt terms of service, once per server.",
                        options.is_some_and(|options| options.acme),
                    )
                    .text(
                        "Certificate file",
                        "PEM on this server, with its intermediates. It is copied.",
                        "",
                    )
                    .text("Key file", "PEM on this server. Never shown again.", "")
            }
            _ => Form::default().choice(
                "Starting mode",
                "New rules still start in detect mode, so choosing to protect is safe.",
                [
                    (
                        "block",
                        "Protect: block with the rules that are already active",
                    ),
                    ("detect", "Detect: record only"),
                ],
                "block",
            ),
        }
    }

    fn check(&self) -> Result<(), String> {
        let form = &self.forms[self.step];
        match self.step {
            0 => {
                for label in ["Name", "Domain", "Upstream"] {
                    form.needs(label)?;
                }
            }
            2 => match form.get("Source") {
                "acme" if !form.is("Accept terms") => {
                    return Err("Let's Encrypt needs you to accept its terms".into());
                }
                "file" => {
                    form.needs("Certificate file")?;
                    form.needs("Key file")?;
                }
                _ => {}
            },
            _ => {}
        }
        Ok(())
    }

    fn settings(&self) -> Value {
        let address = &self.forms[0];
        let mut settings = json!({
            "name": address.get("Name"),
            "domains": address.list("Domain"),
            "upstreams": address.list("Upstream"),
            "upstream_http2": address.is("HTTP/2 to upstream"),
            "client_ip": { "trusted_proxies": address.list("Trusted proxies") },
        });
        if self
            .forms
            .get(2)
            .is_some_and(|form| form.get("Source") == "acme")
        {
            settings["tls"] = json!({ "acme": true });
        }
        if let Some(form) = self.forms.get(3) {
            settings["mode"] = form.get("Starting mode").into();
        }
        settings
    }

    fn review(&self) -> Result<Review, String> {
        let tls = &self.forms[2];
        let certificate = match tls.get("Source") {
            "file" => Some(CertificateUpload {
                certificate: read(tls.get("Certificate file"))?,
                key: read(tls.get("Key file"))?,
            }),
            _ => None,
        };
        let new_consent = self
            .options
            .value
            .as_ref()
            .is_some_and(|options| !options.acme);
        let acme = (tls.get("Source") == "acme" && new_consent).then(|| AcmeConsent {
            email: tls.get("Email").into(),
            accept_terms: true,
        });
        let profile = Value::from(self.forms[1].get("Application type"));
        let change = AppChange {
            settings: self.settings(),
            profile: serde_json::from_value::<Profile>(profile).ok(),
            acme,
            certificate,
            ..AppChange::default()
        };
        let name = self.forms[0].get("Name").to_owned();
        let domains = self.forms[0].list("Domain").join(", ");
        let title = format!("Add application {name}");
        Ok(
            Review::new(title, name.clone(), async move |client, step: Step| {
                let change = AppChange {
                    dry_run: step.dry_run,
                    accept_loosening: step.accept_loosening,
                    ..change.clone()
                };
                client.add_app(&change).await
            })
            .then(move |cx| {
                // The wizard makes way for the application.
                cx.close();
                cx.push(AppView::new(&name));
                cx.push(Check::new(name));
                let lines = vec![
                    Line::from(format!(
                        "In your DNS manager, create an A record (and AAAA for IPv6) for {} with \
                     this server's public address.",
                        clean(&domains)
                    )),
                    Line::default(),
                    "The automatic certificate is requested once the domain points here.".into(),
                ];
                cx.push(Reader::new("Point your DNS", lines).window());
            }),
        )
    }

    fn next(&mut self, cx: &mut Cx) -> Result<(), String> {
        self.check()?;
        if self.options.value.is_none() {
            return Err("the choices are not loaded yet, try again".into());
        }
        if self.step == 0 {
            self.test(cx);
        }
        if self.step == 3 {
            cx.push(self.review()?);
            return Ok(());
        }
        self.step += 1;
        if self.forms.len() == self.step {
            self.forms.push(self.form(self.step));
        }
        Ok(())
    }

    /// The result is shown during the next steps. It is a hint, not a condition.
    fn test(&mut self, cx: &Cx) {
        let settings = self.settings();
        let addresses = self.forms[0].list("Upstream");
        self.upstreams.value = None;
        self.upstreams.load(cx, async move |client| {
            let mut answers = Vec::new();
            for address in addresses {
                let request = UpstreamTest {
                    settings: settings.clone(),
                    address: address.clone(),
                };
                answers.push((address, client.test_upstream(&request).await?));
            }
            Ok(answers)
        });
    }
}

pub fn answer_line(theme: Theme, address: &str, answer: &UpstreamAnswer) -> Line<'static> {
    let time = match (answer.status, answer.milliseconds) {
        (Some(status), Some(time)) => format!(" (HTTP {status}, {time} ms)"),
        _ => String::new(),
    };
    let (symbol, tone, text) = match &answer.problem {
        Some(problem) => ("✕", Tone::Attention, problem.clone()),
        None => ("✓", Tone::Good, "connected".into()),
    };
    let text = format!(" {}: {}{time}", clean(address), clean(&text));
    vec![theme.span(symbol, tone), span(text)].into()
}

impl Screen for Wizard {
    fn title(&self) -> String {
        "Add application".into()
    }

    fn keys(&self) -> Keys {
        let mut keys = FORM_KEYS.to_vec();
        keys.push((
            "Esc",
            if self.step == 0 {
                "cancel"
            } else {
                "previous step"
            },
        ));
        keys
    }

    fn typing(&self) -> bool {
        true
    }

    fn load(&mut self, cx: &mut Cx) {
        self.options
            .load(cx, async |client| client.app_options().await);
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.options.poll();
        self.upstreams.poll();
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if key.code == KeyCode::Esc && self.step > 0 {
            self.step -= 1;
            self.error.clear();
            return true;
        }
        match self.forms[self.step].key(key) {
            Answer::Submit => self.error = self.next(cx).err().unwrap_or_default(),
            Answer::Cancel => cx.close(),
            Answer::None => {}
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let [steps, _, form, below] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(9),
            Constraint::Fill(1),
        ])
        .areas(area);
        let names = STEPS.iter().enumerate().map(|(index, name)| {
            let mark = if index < self.step {
                "✓".into()
            } else {
                (index + 1).to_string()
            };
            let text = format!("{mark} {name}   ");
            if index == self.step {
                ratatui::text::Span::styled(text, theme.heading())
            } else {
                theme.span(text, Tone::Muted)
            }
        });
        frame.render_widget(Line::from(names.collect::<Vec<_>>()), steps);
        self.forms[self.step].draw(frame, form, theme);
        let mut lines = Vec::new();
        if !self.error.is_empty() {
            let text = format!("✕ {}", clean(&self.error));
            lines.push(Line::from(theme.span(text, Tone::Bad)));
        }
        if let Some(error) = &self.options.error {
            let text = format!("✕ {}", clean(error));
            lines.push(theme.span(text, Tone::Bad).into());
        }
        if self.step == 1
            && let Some(options) = &self.options.value
        {
            let chosen = self.forms[1].get("Application type");
            let profile = options
                .profiles
                .iter()
                .find(|profile| serde_json::to_value(profile.id).is_ok_and(|id| id == chosen));
            lines.push(theme.span("Rules that are added:", Tone::Muted).into());
            let rules = profile.iter().flat_map(|profile| &profile.rules);
            lines.extend(rules.map(|rule| Line::from(format!("  {}", clean(rule)))));
        }
        if self.step > 0 {
            lines.push(Line::default());
            lines.push(theme.span("Upstream connection test", Tone::Muted).into());
            match &self.upstreams.value {
                Some(answers) => lines.extend(
                    answers
                        .iter()
                        .map(|(address, answer)| answer_line(theme, address, answer)),
                ),
                None => lines.extend(self.upstreams.missing(theme)),
            }
        }
        for (line, row) in wrap(&lines, below.width).iter().zip(below.rows()) {
            frame.render_widget(line, row);
        }
    }
}
