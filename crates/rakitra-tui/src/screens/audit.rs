// SPDX-License-Identifier: AGPL-3.0-only
//! T10: who changed what (SC-05).

use std::cell::RefCell;
use std::rc::Rc;

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::text::{date, hours};
use rakitra_client::{AuditEntry, AuditQuery};
use ratatui::Frame;
use ratatui::layout::{Constraint, Rect};

use super::{Everything, export_all, moment};
use crate::form::{Form, FormWindow};
use crate::theme::Theme;
use crate::ui::{Cx, Keys, List, Reader, Screen, Slot, clean, pair, span};
use crate::words::{AREAS, did, interface};

const PAGE: u32 = 200;

#[derive(Default)]
pub struct Audit {
    entries: Vec<AuditEntry>,
    page: Slot<Vec<AuditEntry>>,
    /// Shared with the window that changes it.
    filter: Rc<RefCell<AuditQuery>>,
    used: AuditQuery,
    list: List,
}

/// The results have other names than the statuses of events.
fn result(entry: &AuditEntry) -> &str {
    match entry.result.as_str() {
        "ok" => "succeeded",
        other => other,
    }
}

impl Screen for Audit {
    fn title(&self) -> String {
        "Audit log".into()
    }

    fn about(&self) -> &'static str {
        "Who did what, and when. Nobody can change it, not even an admin."
    }

    fn keys(&self) -> Keys {
        vec![
            ("Enter", "details"),
            ("f", "filter"),
            ("m", "load older"),
            ("x", "export"),
            ("/", "search"),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.used = self.filter.borrow().clone();
        self.entries.clear();
        let query = AuditQuery {
            limit: Some(PAGE),
            ..self.used.clone()
        };
        self.page
            .load(cx, async move |client| client.audit(&query).await);
    }

    fn poll(&mut self, cx: &mut Cx) {
        if *self.filter.borrow() != self.used {
            self.load(cx);
            self.list.first();
        }
        if self.page.poll()
            && let Some(page) = &mut self.page.value
        {
            self.entries.append(page);
        }
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        match key.code {
            KeyCode::Char('f') => {
                let filter = Rc::clone(&self.filter);
                let now = filter.borrow().clone();
                let since = now.since_hours.map(|hours| format!("{hours}h"));
                let form = Form::default()
                    .text(
                        "Who",
                        "Their email, or the name of a token.",
                        now.actor.as_deref().unwrap_or(""),
                    )
                    .choice("About", "", AREAS, now.action.as_deref().unwrap_or(""))
                    .text(
                        "From the last",
                        "E.g. 24h or 7d. Empty means everything.",
                        &since.unwrap_or_default(),
                    );
                cx.push(FormWindow::new(
                    "Filter audit log",
                    form,
                    move |form, cx| {
                        let since = form
                            .some("From the last")
                            .map(|text| hours(&text))
                            .transpose()?;
                        *filter.borrow_mut() = AuditQuery {
                            actor: form.some("Who"),
                            action: form.some("About"),
                            since_hours: since,
                            ..AuditQuery::default()
                        };
                        cx.close();
                        Ok(())
                    },
                ));
            }
            KeyCode::Char('m') if !self.page.is_running() => {
                let query = AuditQuery {
                    before: self.entries.last().map(|entry| entry.number),
                    limit: Some(PAGE),
                    ..self.used.clone()
                };
                self.page
                    .load(cx, async move |client| client.audit(&query).await);
            }
            KeyCode::Char('x') => export_all(
                cx,
                "rakitra-waf-audit.jsonl",
                Everything::Audit(self.used.clone()),
            ),
            KeyCode::Enter => {
                let Some(entry) = self.list.of(&self.entries) else {
                    return false;
                };
                let theme = cx.theme;
                let place = format!("{}, from {}", interface(&entry.interface), entry.address);
                let what = format!("{} {}", entry.actor, did(&entry.action, &entry.result));
                let lines = vec![
                    span(clean(&what)).into(),
                    Default::default(),
                    pair(theme, "Result", theme.badge(result(entry))),
                    pair(theme, "Time", date(entry.time)),
                    pair(theme, "Action", entry.action.clone()),
                    pair(theme, "What", entry.object.clone()),
                    pair(theme, "How", place),
                    pair(theme, "Details", entry.detail.clone()),
                ];
                cx.push(Reader::new("What happened", lines).window());
            }
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        if let Some(line) = self.page.missing(theme) {
            frame.render_widget(line, area);
            return;
        }
        let columns = [
            ("TIME UTC", Constraint::Length(11)),
            ("WHO", Constraint::Fill(4)),
            ("DID WHAT", Constraint::Fill(8)),
            ("ABOUT", Constraint::Fill(4)),
            ("RESULT", Constraint::Length(11)),
        ];
        let rows = self.entries.iter().map(|entry| {
            vec![
                span(moment(entry.time)),
                // The details also show the number of a system user.
                span(
                    entry
                        .actor
                        .split(" (uid ")
                        .next()
                        .unwrap_or_default()
                        .to_owned(),
                ),
                span(did(&entry.action, &entry.result)),
                span(entry.object.clone()),
                theme.badge(result(entry)),
            ]
        });
        self.list.draw(
            frame,
            area,
            theme,
            &columns,
            rows.collect(),
            "Nothing fits. Press f to change the filter.",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filter_has_a_period() {
        let mut cx = Cx::nowhere();
        let mut audit = Audit::default();
        audit.key(KeyCode::Char('f').into(), &mut cx);
        let keys = [
            KeyCode::Down,
            KeyCode::Right,
            KeyCode::Down,
            KeyCode::Char('7'),
            KeyCode::Char('d'),
            KeyCode::Enter,
        ];
        cx.type_in(&keys);
        let filter = audit.filter.borrow();
        assert_eq!(filter.since_hours, Some(7 * 24));
        assert_eq!(filter.action.as_deref(), Some("login"));
    }
}
