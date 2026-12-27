// SPDX-License-Identifier: AGPL-3.0-only
//! T10: how long data is kept, what is recorded and what is masked.

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::{DataChange, DataOverview, DataSettings};
use ratatui::Frame;
use ratatui::layout::Rect;

use crate::form::{Form, FormWindow};
use crate::review::{Review, Step};
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, Screen, Slot, Text, clean, number, pair};

#[derive(Default)]
pub struct Data {
    overview: Slot<DataOverview>,
}

fn change(settings: DataSettings) -> Review {
    Review::new(
        "Data and privacy",
        "data",
        async move |client, step: Step| {
            let change = DataChange {
                settings: settings.clone(),
                dry_run: step.dry_run,
                accept_loosening: step.accept_loosening,
            };
            client.set_data(&change).await
        },
    )
}

fn settings_form(now: &DataSettings) -> FormWindow {
    let form = Form::default()
        .text("Events (days)", "", &now.event_days.to_string())
        .yes_no("Record requests", "Used for replay.", now.recording)
        .text("Recordings (days)", "", &now.recording_days.to_string())
        .text(
            "Sampling (%)",
            "Share of normal requests to record. Requests that match a rule are always recorded.",
            &now.sample_percent.to_string(),
        )
        .text(
            "Audit log (days)",
            "At least 30.",
            &now.audit_days.to_string(),
        )
        .text(
            "Disk limit (MB)",
            "The oldest data is deleted when the database grows larger.",
            &now.max_mb.to_string(),
        )
        .text(
            "Also mask",
            "Extra names, separated by commas. Passwords, tokens, and the like are already included.",
            &now.mask.join(", "),
        );
    FormWindow::new("Data and privacy", form, |form, cx| {
        let number = |label: &str| {
            form.get(label)
                .trim()
                .parse::<u32>()
                .map_err(|_| format!("{label} must be a number"))
        };
        cx.push(change(DataSettings {
            event_days: number("Events (days)")?,
            recording: form.is("Record requests"),
            recording_days: number("Recordings (days)")?,
            sample_percent: number("Sampling (%)")?,
            audit_days: number("Audit log (days)")?,
            max_mb: number("Disk limit (MB)")?,
            mask: form
                .get("Also mask")
                .split(',')
                .map(|name| name.trim().to_owned())
                .filter(|name| !name.is_empty())
                .collect(),
        }));
        Ok(())
    })
}

impl Screen for Data {
    fn title(&self) -> String {
        "Data and privacy".into()
    }

    fn keys(&self) -> Keys {
        vec![("e", "set up")]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.overview.load(cx, async |client| client.data().await);
    }

    fn tick(&mut self, cx: &mut Cx) {
        if !self.overview.is_running() {
            self.load(cx);
        }
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.overview.poll();
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        match (key.code, &self.overview.value) {
            (KeyCode::Char('e'), Some(overview)) => {
                cx.push(settings_form(&overview.settings));
                true
            }
            _ => false,
        }
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let Some(found) = &self.overview.value else {
            let line = self.overview.missing(theme).unwrap_or_default();
            frame.render_widget(line, area);
            return;
        };
        let now = &found.settings;
        let kept = |days: u32, count: u64| format!("{days} days, {} stored", number(count));
        let recording = if now.recording {
            format!(
                "{}, {}% of normal requests",
                kept(now.recording_days, found.recordings),
                now.sample_percent
            )
        } else {
            format!("off, {} stored", number(found.recordings))
        };
        let used = found.bytes.div_ceil(1024 * 1024);
        let mask = if now.mask.is_empty() {
            "none".into()
        } else {
            clean(&now.mask.join(", "))
        };
        let note = "Passwords, tokens, cookies, and authorization headers are always masked.";
        let lines = vec![
            Default::default(),
            pair(theme, "Events", kept(now.event_days, found.events)),
            pair(theme, "Recordings", recording),
            pair(
                theme,
                "Audit log",
                kept(now.audit_days, found.audit_entries),
            ),
            pair(theme, "Database", format!("{used} MB of {} MB", now.max_mb)),
            pair(theme, "Also mask", mask),
            pair(theme, "Telemetry", "none"),
            Default::default(),
            theme.span(note, Tone::Muted).into(),
        ];
        Text::new(lines).draw(frame, area, theme);
    }
}
