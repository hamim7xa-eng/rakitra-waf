// SPDX-License-Identifier: AGPL-3.0-only
//! T10: the menu.

use crossterm::event::{KeyCode, KeyEvent};
use ratatui::Frame;
use ratatui::layout::{Constraint, Rect};

use super::accounts::{Tokens, Users};
use super::audit::Audit;
use super::backup::Backup;
use super::data::Data;
use super::history::History;
use super::integrations::Outlets;
use super::update::Update;
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, List, Screen, span};

const MENU: [(&str, &str); 8] = [
    ("Users and roles", "Invite, change role, reset, disable"),
    ("API tokens", "Create, shown once, and revoke"),
    (
        "Configuration history",
        "Changes, restore, export, edit YAML",
    ),
    ("Audit log", "Who changed what"),
    (
        "Notifications and SIEM",
        "Set up, send test, latest notifications",
    ),
    ("Data and privacy", "Retention, sampling, masking"),
    ("Backup", "Create, schedule, and restore"),
    ("Updates", "Check, upload, and prepare"),
];

#[derive(Default)]
pub struct Settings {
    list: List,
}

impl Screen for Settings {
    fn title(&self) -> String {
        "Settings".into()
    }

    fn keys(&self) -> Keys {
        vec![("Enter", "open")]
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        match (key.code, self.list.selected()) {
            (KeyCode::Enter, Some(0)) => cx.push(Users::default()),
            (KeyCode::Enter, Some(1)) => cx.push(Tokens::default()),
            (KeyCode::Enter, Some(2)) => cx.push(History::default()),
            (KeyCode::Enter, Some(3)) => cx.push(Audit::default()),
            (KeyCode::Enter, Some(4)) => cx.push(Outlets::default()),
            (KeyCode::Enter, Some(5)) => cx.push(Data::default()),
            (KeyCode::Enter, Some(6)) => cx.push(Backup::default()),
            (KeyCode::Enter, Some(7)) => cx.push(Update::default()),
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let menu = area;
        let rows = MENU.map(|(name, about)| vec![span(name), theme.span(about, Tone::Muted)]);
        let columns = [("", Constraint::Length(22)), ("", Constraint::Fill(1))];
        self.list
            .draw(frame, menu, theme, &columns, rows.into(), "");
    }
}
