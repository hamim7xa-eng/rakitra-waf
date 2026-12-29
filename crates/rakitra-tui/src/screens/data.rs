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
use crate::words::count;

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
        .text(
            "Events (days)",
            "What was blocked or found suspicious.",
            &now.event_days.to_string(),
        )
        .yes_no(
            "Record requests",
            "With recorded requests you can see what a new rule would have done.",
            now.recording,
        )
        .text(
            "Requests (days)",
            "How long recorded requests are kept.",
            &now.recording_days.to_string(),
        )
        .text(
            "Normal requests (%)",
            "The share of them to record. What a rule finds is always recorded.",
            &now.sample_percent.to_string(),
        )
        .text(
            "Audit log (days)",
            "Who did what. At least 30 days.",
            &now.audit_days.to_string(),
        )
        .text(
            "Disk limit (MB)",
            "When it is reached, the oldest data is deleted first, even if it is not that old yet.",
            &now.max_mb.to_string(),
        )
        .text(
            "Hide these too",
            "Names of fields in your forms or addresses, e.g. national_id. Passwords, tokens, and cookies are always hidden.",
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
            recording_days: number("Requests (days)")?,
            sample_percent: number("Normal requests (%)")?,
            audit_days: number("Audit log (days)")?,
            max_mb: number("Disk limit (MB)")?,
            mask: form
                .get("Hide these too")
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

    fn about(&self) -> &'static str {
        "What this server remembers about visitors, how long, and what it hides. Nothing is sent to \
         the makers of Rakitra WAF."
    }

    fn keys(&self) -> Keys {
        vec![("e", "change")]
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
        let kept = |days: u32, stored: u64| {
            let days = count(u64::from(days), "day", "days");
            format!("kept {days}, {} now", number(stored))
        };
        let recording = if now.recording {
            format!(
                "{}, with {}% of the normal ones",
                kept(now.recording_days, found.recordings),
                now.sample_percent
            )
        } else {
            format!("not recorded, {} now", number(found.recordings))
        };
        let used = found.bytes.div_ceil(1024 * 1024);
        let mask = if now.mask.is_empty() {
            "nothing extra".into()
        } else {
            clean(&now.mask.join(", "))
        };
        let note = "Passwords, tokens, cookies, and authorization headers are always hidden, before anything is stored. Older data is deleted by itself.";
        let lines = vec![
            pair(theme, "Events", kept(now.event_days, found.events)),
            pair(theme, "Requests", recording),
            pair(
                theme,
                "Audit log",
                kept(now.audit_days, found.audit_entries),
            ),
            pair(
                theme,
                "Disk space",
                format!("{used} MB of at most {} MB", now.max_mb),
            ),
            pair(theme, "Hidden too", mask),
            Default::default(),
            theme.span(note, Tone::Muted).into(),
        ];
        Text::new(lines).draw(frame, area, theme);
    }
}
