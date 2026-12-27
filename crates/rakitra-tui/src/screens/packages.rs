// SPDX-License-Identifier: AGPL-3.0-only
//! Rule sets, virtual patches and threat feeds (W20, W23).

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::{Feeds, RuleSetInfo};
use ratatui::Frame;
use ratatui::layout::{Constraint, Rect};

use crate::review::Review;
use crate::theme::Theme;
use crate::ui::{Cx, Keys, List, Screen, Slot, clean, span};

#[derive(Default)]
pub(crate) struct Packages {
    sets: Slot<Vec<RuleSetInfo>>,
    feeds: Slot<Feeds>,
    list: List,
}

impl Packages {
    /// Rule sets first, then threat feeds, then patches. Only patches can be acted on.
    fn rows(&self) -> Vec<[String; 3]> {
        let mut rows = Vec::new();
        for set in self.sets.value.iter().flatten() {
            let state = match &set.error {
                Some(error) => error.clone(),
                None => format!(
                    "{}, rules: {}, unused lines: {}",
                    set.mode,
                    set.rules,
                    set.skipped.len()
                ),
            };
            rows.push(["rule set".into(), set.id.clone(), state]);
        }
        if let Some(feeds) = &self.feeds.value {
            for feed in &feeds.threat {
                let state = format!("{}, addresses: {}", feed.mode, feed.addresses);
                rows.push(["threat".into(), feed.name.clone(), state]);
            }
            for patch in &feeds.patches {
                let mut state = patch
                    .applied
                    .clone()
                    .unwrap_or_else(|| "not installed".into());
                if patch.changed {
                    state.push_str(", new version available");
                }
                rows.push(["patch".into(), patch.id.clone(), state]);
            }
        }
        rows
    }
}

impl Screen for Packages {
    fn title(&self) -> String {
        "CRS, virtual patch, and feeds".into()
    }

    fn keys(&self) -> Keys {
        vec![
            ("k", "check patch packages"),
            ("p", "install (detect)"),
            ("b", "install (block)"),
            ("x", "remove"),
            ("Esc", "close"),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.sets
            .load(cx, async move |client| client.rule_sets().await);
        self.feeds
            .load(cx, async move |client| client.feeds().await);
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.sets.poll();
        self.feeds.poll();
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        if key.code == KeyCode::Char('k') {
            let about =
                "The package is downloaded and its signature checked. Nothing is installed.";
            let review = Review::act(
                "Check patch packages",
                String::new(),
                about,
                async move |client| client.check_patches().await,
            );
            cx.push(review);
            return true;
        }
        let mode = match key.code {
            KeyCode::Char('p') => Some("detect"),
            KeyCode::Char('b') => Some("block"),
            KeyCode::Char('x') => None,
            _ => return false,
        };
        let rows = self.rows();
        let Some([kind, id, _]) = self.list.of(&rows) else {
            return false;
        };
        if kind != "patch" {
            return false;
        }
        let id = id.clone();
        let title = match mode {
            Some(mode) => format!("Install {id} ({mode})"),
            None => format!("Lepas {id}"),
        };
        let about = "Applies to the next request.";
        let review = Review::act(title, id.clone(), about, async move |client| {
            client.set_patch(&id, mode.map(str::to_owned)).await
        });
        cx.push(review);
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        if let Some(line) = self.feeds.missing(theme) {
            frame.render_widget(line, area);
            return;
        }
        let rows = self
            .rows()
            .into_iter()
            .map(|row| row.into_iter().map(|cell| span(clean(&cell))).collect())
            .collect();
        let columns = [
            ("KIND", Constraint::Length(10)),
            ("NAME", Constraint::Fill(1)),
            ("STATE", Constraint::Fill(2)),
        ];
        self.list
            .draw(frame, area, theme, &columns, rows, "None yet.");
    }
}
