// SPDX-License-Identifier: AGPL-3.0-only
//! Servers of a cluster, and rules that a language model suggests.

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::{ClusterStatus, Suggestion, Suggestions};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;

use super::moment;
use crate::review::{Outcome, Review};
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, List, Reader, Screen, Slot, clean, pair, span};

#[derive(Default)]
pub struct Cluster {
    status: Slot<ClusterStatus>,
    list: List,
}

fn about(theme: Theme, status: &ClusterStatus) -> Vec<Line<'static>> {
    let role = match status.role.as_deref() {
        Some("controller") => "Controller",
        Some("node") => "Node",
        _ => "Single server",
    };
    let mut lines = vec![pair(theme, "Role", role)];
    if status.role.is_some() {
        lines.push(pair(theme, "Revision", clean(&status.revision)));
    }
    if let Some(controller) = &status.controller {
        lines.push(pair(theme, "Controller", clean(controller)));
        let synced = status.synced.map_or_else(|| "never".into(), moment);
        lines.push(pair(theme, "Last fetch", synced));
    }
    if !status.problem.is_empty() {
        lines.push(pair(
            theme,
            "Problem",
            theme.span(clean(&status.problem), Tone::Bad),
        ));
    }
    lines
}

impl Screen for Cluster {
    fn title(&self) -> String {
        "Cluster".into()
    }

    fn keys(&self) -> Keys {
        vec![("R", "reload")]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.status.load(cx, async |client| client.cluster().await);
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.status.poll();
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        if key.code == KeyCode::Char('R') {
            self.load(cx);
            return true;
        }
        false
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let Some(status) = &self.status.value else {
            let line = self.status.missing(theme).unwrap_or_default();
            frame.render_widget(line, area);
            return;
        };
        let lines = about(theme, status);
        let [top, rest] = Layout::vertical([
            Constraint::Length(lines.len() as u16 + 1),
            Constraint::Fill(1),
        ])
        .areas(area);
        for (line, row) in lines.iter().zip(top.rows()) {
            frame.render_widget(line, row);
        }
        if status.role.as_deref() != Some("controller") {
            return;
        }
        let columns = [
            ("NODE", Constraint::Fill(2)),
            ("CONFIG", Constraint::Length(12)),
            ("LAST SEEN", Constraint::Length(12)),
            ("VERSION", Constraint::Length(16)),
            ("PROBLEM", Constraint::Fill(3)),
        ];
        let rows = status.nodes.iter().map(|node| {
            vec![
                span(clean(&node.name)),
                if node.current {
                    theme.span("current", Tone::Good)
                } else {
                    theme.span("behind", Tone::Attention)
                },
                span(node.seen.map_or_else(|| "not yet".into(), moment)),
                span(clean(&node.version)),
                span(clean(&node.problem)),
            ]
        });
        self.list.draw(
            frame,
            rest,
            theme,
            &columns,
            rows.collect(),
            "No nodes yet.",
        );
    }
}

#[derive(Default)]
pub struct Suggested {
    suggestions: Slot<Suggestions>,
    list: List,
}

/// The reason is written by the model and the rule may quote requests, so both are cleaned.
fn describe(suggestion: &Suggestion) -> Vec<Line<'static>> {
    let mut text = format!(
        "Reason (written by the model, may be wrong):\n{}\n\n",
        suggestion.reason
    );
    let rule = serde_json::to_string_pretty(&suggestion.rule).unwrap_or_default();
    text.push_str(&format!("Rule:\n{rule}\n"));
    if let Some(replay) = &suggestion.replay {
        text.push_str(&format!(
            "\nIf it blocked, of {} recordings: {} newly blocked.\n",
            replay.examined, replay.newly_blocked
        ));
    }
    if let Some(problem) = &suggestion.problem {
        text.push_str(&format!("\nCannot be approved: {problem}\n"));
    }
    crate::ui::lines(&text)
}

impl Screen for Suggested {
    fn title(&self) -> String {
        "AI suggestions".into()
    }

    fn keys(&self) -> Keys {
        vec![
            ("Enter", "details"),
            ("u", "ask"),
            ("y", "approve"),
            ("x", "discard"),
            ("R", "reload"),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.suggestions
            .load(cx, async |client| client.suggestions().await);
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.suggestions.poll();
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        match key.code {
            KeyCode::Char('R') => self.load(cx),
            KeyCode::Char('u') => {
                let about = "Masked requests are sent to the configured model. No rules are \
                             changed.";
                cx.push(Review::act(
                    "Ask for suggestions",
                    "",
                    about,
                    async |client| {
                        let answer = client.suggest(None).await?;
                        Ok(Outcome {
                            message: format!("Suggestions: {}.", answer.items.len()),
                            ..Outcome::default()
                        })
                    },
                ));
            }
            KeyCode::Enter | KeyCode::Char('y' | 'x') => {
                let items = self
                    .suggestions
                    .value
                    .as_ref()
                    .map(|found| found.items.as_slice())
                    .unwrap_or_default();
                let Some(suggestion) = self.list.of(items) else {
                    return true;
                };
                let id = suggestion.id;
                match key.code {
                    KeyCode::Enter => {
                        cx.push(Reader::new("Suggestion", describe(suggestion)).window());
                    }
                    KeyCode::Char('y') if suggestion.passed => {
                        let about = "The rule is added in detect mode.";
                        let title = format!("Approve suggestion {id}");
                        cx.push(Review::act(
                            title,
                            id.to_string(),
                            about,
                            async move |client| client.approve_suggestion(id).await,
                        ));
                    }
                    KeyCode::Char('x') => {
                        let title = format!("Discard suggestion {id}");
                        cx.push(Review::act(
                            title,
                            id.to_string(),
                            "Suggestion discarded.",
                            async move |client| {
                                client.remove_suggestion(id).await?;
                                Ok(Outcome {
                                    message: "Suggestion discarded.".into(),
                                    ..Outcome::default()
                                })
                            },
                        ));
                    }
                    _ => {}
                }
            }
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let Some(found) = &self.suggestions.value else {
            let line = self.suggestions.missing(theme).unwrap_or_default();
            frame.render_widget(line, area);
            return;
        };
        if !found.enabled {
            let line = theme.span(
                "AI suggestions are not enabled. Set up the `ai` section in the configuration file.",
                Tone::Muted,
            );
            frame.render_widget(Line::from(line), area);
            return;
        }
        let columns = [
            ("NO", Constraint::Length(5)),
            ("PASSED", Constraint::Length(10)),
            ("REASON", Constraint::Fill(1)),
        ];
        let rows = found.items.iter().map(|suggestion| {
            vec![
                span(suggestion.id.to_string()),
                if suggestion.passed {
                    theme.span("yes", Tone::Good)
                } else {
                    theme.span("no", Tone::Attention)
                },
                span(clean(&suggestion.reason)),
            ]
        });
        self.list.draw(
            frame,
            area,
            theme,
            &columns,
            rows.collect(),
            "No suggestions yet. Press u to ask for some.",
        );
    }
}
