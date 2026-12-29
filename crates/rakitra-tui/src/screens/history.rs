// SPDX-License-Identifier: AGPL-3.0-only
//! T10: the versions of the configuration (EZ-07).

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::{Rollback, Version, VersionDetail};
use ratatui::Frame;
use ratatui::layout::{Constraint, Rect};
use ratatui::text::Line;

use super::replay::{active, apply};
use super::server::reload;
use super::{export, moment, read};
use crate::form::{Form, FormWindow};
use crate::review::{Review, Step, colored};
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, List, Screen, Slot, Text, clean, lines, span};

#[derive(Default)]
pub struct History {
    versions: Slot<Vec<Version>>,
    /// The active one, on its way to the editor.
    yaml: Slot<String>,
    list: List,
}

fn rollback(version: i64) -> Review {
    let title = format!("Go back to version {version}");
    Review::new(
        title,
        version.to_string(),
        async move |client, step: Step| {
            let change = Rollback {
                version,
                dry_run: step.dry_run,
                accept_loosening: step.accept_loosening,
            };
            client.rollback(&change).await
        },
    )
}

impl Screen for History {
    fn title(&self) -> String {
        "Configuration".into()
    }

    fn about(&self) -> &'static str {
        "All settings of this server are in one file. Every change, also one made elsewhere, \
         becomes a new version. You can always go back."
    }

    fn keys(&self) -> Keys {
        vec![
            ("Enter", "what changed"),
            ("b", "go back to it"),
            ("e", "edit as text"),
            ("i", "use a file"),
            ("r", "load file again"),
            ("/", "search"),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.versions
            .load(cx, async |client| client.versions().await);
    }

    fn poll(&mut self, cx: &mut Cx) {
        self.versions.poll();
        if self.yaml.poll() {
            match self.yaml.value.take() {
                Some(yaml) => cx.edit(".yaml", yaml, |text, cx| {
                    cx.push(apply(text.into(), ""));
                    Ok(())
                }),
                None => {
                    let error = self.yaml.error.clone().unwrap_or_default();
                    cx.say(Tone::Bad, format!("✕ {error}"));
                }
            }
        }
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        let versions = self.versions.value.as_deref().unwrap_or_default();
        match (key.code, self.list.selected()) {
            (KeyCode::Char('e'), _) => self.yaml.load(cx, active),
            (KeyCode::Char('r'), _) => cx.push(reload()),
            (KeyCode::Char('i'), _) => {
                let form = Form::default()
                    .text("File", "A complete configuration in YAML.", "")
                    .text(
                        "Why",
                        "Shown in the history. It helps to find this version later.",
                        "",
                    );
                cx.push(FormWindow::new("Use a file", form, |form, cx| {
                    let yaml = read(&form.needs("File")?)?;
                    cx.push(apply(yaml, form.get("Why")));
                    Ok(())
                }));
            }
            (KeyCode::Enter, Some(index)) => {
                if let Some(version) = versions.get(index) {
                    let before = versions.get(index + 1).map(|version| version.id);
                    cx.push(VersionView::new(version.id, before));
                }
            }
            (KeyCode::Char('b'), Some(0)) => cx.say(Tone::Muted, "This version is in use already."),
            (KeyCode::Char('b'), Some(index)) => {
                if let Some(version) = versions.get(index) {
                    cx.push(rollback(version.id));
                }
            }
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let Some(versions) = &self.versions.value else {
            let line = self.versions.missing(theme).unwrap_or_default();
            frame.render_widget(line, area);
            return;
        };
        let columns = [
            ("VERSION", Constraint::Length(13)),
            ("TIME UTC", Constraint::Length(11)),
            ("WHO", Constraint::Fill(1)),
            ("WHY", Constraint::Fill(3)),
        ];
        let rows = versions.iter().enumerate().map(|(index, version)| {
            let active = if index == 0 { " ● in use" } else { "" };
            vec![
                span(format!("{}{active}", version.id)),
                span(moment(version.time)),
                span(version.actor.clone()),
                span(version.note.clone()),
            ]
        });
        self.list.draw(
            frame,
            area,
            theme,
            &columns,
            rows.collect(),
            "No versions yet.",
        );
    }
}

/// One version: what it changed, or all of it.
struct VersionView {
    id: i64,
    before: Option<i64>,
    detail: Slot<(VersionDetail, Option<String>)>,
    /// All of it, instead of only the changes.
    whole: bool,
    text: Text,
}

impl VersionView {
    fn new(id: i64, before: Option<i64>) -> Self {
        Self {
            id,
            before,
            detail: Slot::default(),
            whole: before.is_none(),
            text: Text::default(),
        }
    }

    fn describe(&mut self, theme: Theme) {
        let Some((detail, before)) = &self.detail.value else {
            return;
        };
        let mut all = match (before, self.whole) {
            (Some(before), false) => {
                let diff = similar::TextDiff::from_lines(before.as_str(), &detail.yaml);
                let diff = diff.unified_diff().to_string();
                let empty = "This is the same as the version before it.";
                colored(if diff.is_empty() { empty } else { &diff }, theme)
            }
            _ => lines(&detail.yaml),
        };
        if !detail.exceptions.is_empty() {
            all.push(Line::default());
            let title = "Exceptions at that time";
            all.push(theme.span(title, Tone::Muted).into());
            all.extend(detail.exceptions.iter().map(|line| Line::from(clean(line))));
        }
        self.text = Text::new(all);
    }
}

impl Screen for VersionView {
    fn title(&self) -> String {
        format!("Version {}", self.id)
    }

    fn keys(&self) -> Keys {
        vec![
            (
                "Tab",
                if self.whole {
                    "what changed"
                } else {
                    "whole file"
                },
            ),
            ("x", "export"),
            ("b", "go back to it"),
            ("Esc", "back"),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        let (id, before) = (self.id, self.before);
        self.detail.load(cx, async move |client| {
            let detail = client.version(id).await?;
            let before = match before {
                Some(before) => Some(client.version(before).await?.yaml),
                None => None,
            };
            Ok((detail, before))
        });
    }

    fn poll(&mut self, cx: &mut Cx) {
        if self.detail.poll() {
            self.describe(cx.theme);
        }
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        match (key.code, &self.detail.value) {
            (KeyCode::Tab, Some(_)) => {
                self.whole = !self.whole || self.before.is_none();
                self.describe(cx.theme);
            }
            (KeyCode::Char('x'), Some((detail, _))) => {
                let name = format!("rakitra-waf-{}.yaml", self.id);
                export(cx, &name, detail.yaml.clone());
            }
            (KeyCode::Char('b'), _) => cx.push(rollback(self.id)),
            _ => return self.text.key(key),
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        match self.detail.missing(theme) {
            Some(line) => frame.render_widget(line, area),
            None => self.text.draw(frame, area, theme),
        }
    }
}
