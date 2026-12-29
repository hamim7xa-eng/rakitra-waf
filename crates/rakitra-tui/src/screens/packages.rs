// SPDX-License-Identifier: AGPL-3.0-only
//! Rule sets, virtual patches and threat feeds (W20, W23).

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::{Feeds, RuleSetInfo};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;

use super::moment;
use crate::review::Review;
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, List, Screen, Slot, Text, above, clean, span, verdict};
use crate::words::count;

#[derive(Default)]
pub struct Packages {
    sets: Slot<Vec<RuleSetInfo>>,
    feeds: Slot<Feeds>,
    list: List,
}

/// One line of the list.
struct Item {
    kind: &'static str,
    name: String,
    /// `None` when it is not in use.
    mode: Option<String>,
    note: String,
    /// The id of a fix, which can be installed and removed here.
    fix: Option<String>,
}

impl Packages {
    /// What can be changed here comes first.
    fn items(&self) -> Vec<Item> {
        let mut items = Vec::new();
        if let Some(feeds) = &self.feeds.value {
            for patch in &feeds.patches {
                let new = if patch.changed {
                    "New version available. "
                } else {
                    ""
                };
                let note = patch.note.as_deref().unwrap_or_default();
                items.push(Item {
                    kind: "Fix",
                    name: patch.name.clone(),
                    mode: patch.applied.clone(),
                    note: format!("{new}{note}"),
                    fix: Some(patch.id.clone()),
                });
            }
            for feed in &feeds.threat {
                let updated = feed.updated.map_or_else(
                    || "not downloaded yet".into(),
                    |time| format!("updated {} UTC", moment(time * 1000)),
                );
                items.push(Item {
                    kind: "Bad IPs",
                    name: feed.name.clone(),
                    mode: Some(feed.mode.clone()),
                    note: format!(
                        "{}, {updated}",
                        count(feed.addresses, "address", "addresses")
                    ),
                    fix: None,
                });
            }
        }
        for set in self.sets.value.iter().flatten() {
            let skipped = match set.skipped.len() {
                0 => String::new(),
                lines => format!(". {lines} lines are not supported and not used"),
            };
            items.push(Item {
                kind: "Public rules",
                name: set.id.clone(),
                mode: Some(set.mode.clone()),
                note: set.error.clone().unwrap_or_else(|| {
                    format!(
                        "{}, strictness (paranoia level) {} of 4{skipped}",
                        count(set.rules, "rule", "rules"),
                        set.paranoia
                    )
                }),
                fix: None,
            });
        }
        items
    }
}

impl Screen for Packages {
    fn title(&self) -> String {
        "Rule packages".into()
    }

    fn about(&self) -> &'static str {
        "Rules and lists that others keep up to date. All of them are optional, and nothing \
         installs itself."
    }

    fn keys(&self) -> Keys {
        vec![
            ("u", "check for new fixes"),
            ("p", "install, only record"),
            ("b", "install, block"),
            ("x", "remove"),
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
        if key.code == KeyCode::Char('u') {
            let about =
                "The package is downloaded and its signature checked. Nothing is installed.";
            let review = Review::act("Check for new fixes", "", about, async move |client| {
                client.check_patches().await
            });
            cx.push(review);
            return true;
        }
        let mode = match key.code {
            KeyCode::Char('p') => Some("detect"),
            KeyCode::Char('b') => Some("block"),
            KeyCode::Char('x') => None,
            _ => return false,
        };
        let items = self.items();
        let Some(item) = self.list.of(&items) else {
            return false;
        };
        let Some(id) = item.fix.clone() else {
            let text = "This is set up in the configuration file, under Settings, Configuration.";
            cx.say(Tone::Attention, text);
            return true;
        };
        let name = &item.name;
        let title = match mode {
            Some("block") => format!("Start to block: {name}"),
            Some(_) => format!("Only record: {name}"),
            None => format!("Remove {name}"),
        };
        let about = "It works from the next request on.";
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
        let items = self.items();
        if items.is_empty() {
            let title = "Nothing is used yet";
            let text = "You can add fixes for known holes and lists of dangerous IPs under `feeds` in \
                        the configuration file, and public rules such as OWASP CRS under \
                        `rule_sets`. The user guide has an example of each.";
            above(frame, area, theme, verdict(theme, Tone::Muted, title, text));
            return;
        }
        let [table, below] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(4)]).areas(area);
        let rows = items.iter().map(|item| {
            let mode = match &item.mode {
                Some(mode) => theme.rule_mode(mode),
                None => theme.span("- Not installed", Tone::Muted),
            };
            vec![span(item.name.clone()), mode, span(item.kind)]
        });
        let columns = [
            ("NAME", Constraint::Fill(1)),
            ("STATUS", Constraint::Length(15)),
            ("KIND", Constraint::Length(12)),
        ];
        self.list
            .draw(frame, table, theme, &columns, rows.collect(), "");
        if let Some(item) = self.list.of(&items) {
            let line = theme.span(clean(&item.note), Tone::Muted);
            Text::new(vec![Line::default(), line.into()]).draw(frame, below, theme);
        }
    }
}
