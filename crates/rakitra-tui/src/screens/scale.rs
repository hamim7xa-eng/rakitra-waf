// SPDX-License-Identifier: AGPL-3.0-only
//! Servers of a cluster.

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::{ClusterStatus, Health, NodeStatus};
use ratatui::Frame;
use ratatui::layout::{Constraint, Rect};
use ratatui::text::Line;

use super::server::reload;
use super::{duration, moment};
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, List, Screen, Slot, above, pair, span, verdict};

#[derive(Default)]
pub struct Servers {
    status: Slot<ClusterStatus>,
    health: Slot<Health>,
    list: List,
}

/// How the servers are doing together.
fn state(theme: Theme, status: &ClusterStatus) -> Vec<Line<'static>> {
    if !status.problem.is_empty() {
        return verdict(
            theme,
            Tone::Attention,
            "The servers are not in step",
            &status.problem,
        );
    }
    let total = status.nodes.len();
    let behind = |node: &&NodeStatus| !node.current || !node.problem.is_empty();
    let behind = status.nodes.iter().filter(behind).count();
    match status.role.as_deref() {
        Some("node") => {
            let title = match status.synced {
                Some(time) => format!(
                    "This server follows the main one, last at {} UTC",
                    moment(time)
                ),
                None => "This server follows the main one, but has not reached it yet".into(),
            };
            let text = "Change settings on the main server. They arrive here by themselves. When \
                        the main server is away, this one keeps protecting with its last settings.";
            let tone = if status.synced.is_some() {
                Tone::Good
            } else {
                Tone::Attention
            };
            verdict(theme, tone, title, text)
        }
        Some(_) if total == 0 => verdict(
            theme,
            Tone::Note,
            "This is the main server, without others yet",
            "Add their names to `cluster.nodes` in the configuration file.",
        ),
        Some(_) if behind > 0 => verdict(
            theme,
            Tone::Attention,
            format!("{behind} of {total} servers need attention"),
            "They keep protecting with their last settings.",
        ),
        Some(_) => verdict(
            theme,
            Tone::Good,
            if total == 1 {
                "The other server is up to date".into()
            } else {
                format!("All {total} servers are up to date")
            },
            "This is the main server. What you change here is sent to the others.",
        ),
        None => verdict(
            theme,
            Tone::Good,
            "This server works on its own",
            "Fine for most websites. More servers help when there is too much traffic for one, or \
             when it must go on when one stops. See `cluster` in the user guide.",
        ),
    }
}

fn node_state(node: &NodeStatus) -> (&'static str, Tone) {
    match (node.problem.is_empty(), node.seen, node.current) {
        (false, ..) => ("✕ Has a problem", Tone::Bad),
        (_, None, _) => ("○ Not connected yet", Tone::Muted),
        (.., false) => ("◐ Uses older settings", Tone::Attention),
        _ => ("● Up to date", Tone::Good),
    }
}

impl Screen for Servers {
    fn title(&self) -> String {
        "Servers".into()
    }

    fn about(&self) -> &'static str {
        "Use several servers together: you change settings on one, and all of them protect your \
         visitors."
    }

    fn keys(&self) -> Keys {
        vec![("R", "refresh"), ("r", "load configuration file again")]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.status.load(cx, async |client| client.cluster().await);
        self.health.load(cx, async |client| client.health().await);
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.status.poll();
        self.health.poll();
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
            KeyCode::Char('r') => cx.push(reload()),
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let Some(status) = &self.status.value else {
            let line = self.status.missing(theme).unwrap_or_default();
            frame.render_widget(line, area);
            return;
        };
        let mut lines = state(theme, status);
        lines.push(Line::default());
        if let Some(health) = &self.health.value {
            let running = duration(health.uptime_seconds);
            lines.push(pair(theme, "Version", health.version.clone()));
            lines.push(pair(theme, "Applications", health.apps.to_string()));
            lines.push(pair(theme, "Running for", running));
        }
        if let Some(controller) = &status.controller {
            lines.push(pair(theme, "Main server", controller.clone()));
        }
        let area = above(frame, area, theme, lines);
        if status.nodes.is_empty() {
            return;
        }
        let columns = [
            ("SERVER", Constraint::Fill(2)),
            ("STATUS", Constraint::Length(22)),
            ("LAST SEEN", Constraint::Length(12)),
            ("VERSION", Constraint::Length(12)),
            ("PROBLEM", Constraint::Fill(2)),
        ];
        let rows = status.nodes.iter().map(|node| {
            let (text, tone) = node_state(node);
            vec![
                span(node.name.clone()),
                theme.span(text, tone),
                span(node.seen.map_or_else(|| "never".into(), moment)),
                span(node.version.clone()),
                span(node.problem.clone()),
            ]
        });
        self.list
            .draw(frame, area, theme, &columns, rows.collect(), "");
    }
}
