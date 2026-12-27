// SPDX-License-Identifier: AGPL-3.0-only
//! T09

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::{Finding, Health};
use ratatui::Frame;
use ratatui::layout::{Constraint, Rect};
use ratatui::text::Line;

use super::app::AppView;
use super::duration;
use crate::review::{Outcome, Review};
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, List, Reader, Screen, Slot, clean, pair, span};

#[derive(Default)]
pub struct Node {
    health: Slot<Health>,
}

/// Reads the configuration file again, for changes made outside of the program.
pub fn reload() -> Review {
    let about = "The configuration file is read again without dropping connections. If it has an \
                 error, the old one stays in use.";
    Review::act("Reload configuration", "", about, async |client| {
        let done = client.reload().await?;
        Ok(Outcome {
            message: match done.warnings.first() {
                None => format!("Reloaded. Applications: {}.", done.apps),
                Some(warning) => format!("Reloaded with a warning: {warning}"),
            },
            ..Outcome::default()
        })
    })
}

impl Screen for Node {
    fn title(&self) -> String {
        "Node".into()
    }

    fn keys(&self) -> Keys {
        vec![("r", "reload configuration")]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.health.load(cx, async |client| client.health().await);
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.health.poll();
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if key.code == KeyCode::Char('r') {
            cx.push(reload());
        }
        key.code == KeyCode::Char('r')
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let mut lines: Vec<Line> = self.health.missing(theme).into_iter().collect();
        if let Some(health) = &self.health.value {
            lines = vec![
                Line::default(),
                pair(theme, "Status", theme.span("● Online", Tone::Good)),
                pair(theme, "Version", health.version.clone()),
                pair(theme, "Applications", health.apps.to_string()),
                pair(theme, "Uptime", duration(health.uptime_seconds)),
            ];
        }
        for (line, row) in lines.iter().zip(area.rows()) {
            frame.render_widget(line, row);
        }
    }
}

/// Ways around the protection (EZ-01).
#[derive(Default)]
pub struct Doctor {
    findings: Slot<Vec<Finding>>,
    list: List,
}

fn describe(theme: Theme, finding: &Finding) -> Vec<Line<'static>> {
    let mut lines = vec![
        theme.badge(&finding.level).into(),
        Line::from(span(clean(&finding.title))),
    ];
    let parts = [
        ("Evidence", &finding.evidence),
        ("Impact", &finding.impact),
        ("Fix", &finding.fix),
    ];
    for (name, text) in parts.into_iter().filter(|(_, text)| !text.is_empty()) {
        lines.push(Line::default());
        lines.push(theme.span(name, Tone::Muted).into());
        lines.extend(crate::ui::lines(text));
    }
    lines
}

impl Screen for Doctor {
    fn title(&self) -> String {
        "Doctor".into()
    }

    fn keys(&self) -> Keys {
        vec![
            ("Enter", "details"),
            ("a", "open application"),
            ("R", "run again"),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.findings.load(cx, async |client| client.doctor().await);
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.findings.poll();
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        if key.code == KeyCode::Char('R') {
            self.findings.value = None;
            self.load(cx);
            return true;
        }
        let findings = self.findings.value.as_deref().unwrap_or_default();
        match (key.code, self.list.of(findings)) {
            (KeyCode::Enter, Some(finding)) => {
                cx.push(Reader::new("Finding", describe(cx.theme, finding)).window());
            }
            (KeyCode::Char('a'), Some(Finding { app: Some(app), .. })) => {
                cx.push(AppView::new(app));
            }
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let Some(findings) = &self.findings.value else {
            let line = self.findings.missing(theme).unwrap_or_default();
            frame.render_widget(line, area);
            return;
        };
        let columns = [
            ("LEVEL", Constraint::Length(9)),
            ("APPLICATION", Constraint::Fill(1)),
            ("FINDING", Constraint::Fill(4)),
        ];
        let rows = findings.iter().map(|finding| {
            vec![
                theme.badge(&finding.level),
                span(finding.app.clone().unwrap_or_else(|| "server".into())),
                span(finding.title.clone()),
            ]
        });
        self.list
            .draw(frame, area, theme, &columns, rows.collect(), "No findings.");
    }
}
