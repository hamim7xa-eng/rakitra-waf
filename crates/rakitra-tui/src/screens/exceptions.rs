// SPDX-License-Identifier: AGPL-3.0-only
//! T06: suspected mistakes and exceptions (EZ-06).

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::text::{date, hours};
use rakitra_client::{Exception, Extension, FalsePositive, NewException};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;

use super::event::{EventView, judge};
use super::moment;
use crate::form::{Form, FormWindow};
use crate::review::{Review, Step, exception_text};
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, List, Reader, Screen, Slot, Text, clean, lines, number, span};

fn add(new: NewException) -> Review {
    Review::new(
        "New exception",
        "create",
        async move |client, step: Step| {
            let new = NewException {
                dry_run: step.dry_run,
                ..new.clone()
            };
            client.add_exception(&new).await
        },
    )
}

/// An exception for what one event was about.
pub fn exception_form(event: &str) -> FormWindow {
    let event = event.to_owned();
    let scopes = [
        ("value", "Only the matching value"),
        ("request", "The whole request on this path"),
    ];
    let form = Form::default()
        .text("Expires", "E.g. 7d. Exceptions always expire.", "7d")
        .text("Reason", "Shown in the list and the audit log.", "")
        .choice(
            "Scope",
            "The path and rule are taken from this event.",
            scopes,
            "value",
        );
    let title = format!("Exception from {event}");
    FormWindow::new(title, form, move |form, cx| {
        cx.push(add(NewException {
            event: Some(event.clone()),
            whole_request: form.get("Scope") == "request",
            expires_hours: hours(form.get("Expires"))?,
            reason: form.needs("Reason")?,
            ..NewException::default()
        }));
        Ok(())
    })
}

/// An exception without an event.
fn free_form() -> FormWindow {
    let form = Form::default()
        .text("Application", "", "")
        .text("Path", "An exact path, or a prefix ending with *.", "")
        .text("Method", "E.g. POST. Empty means all.", "")
        .text("Rule", "Rule IDs, separated by commas.", "")
        .text("Value", "E.g. query:id. Empty means the whole request.", "")
        .text("Expires", "E.g. 7d. Exceptions always expire.", "7d")
        .text("Reason", "Shown in the list and the audit log.", "");
    FormWindow::new("New exception", form, |form, cx| {
        form.needs("Rule")?;
        let methods = form.list("Method");
        cx.push(add(NewException {
            app: Some(form.needs("Application")?),
            path: Some(form.needs("Path")?),
            methods: (!methods.is_empty()).then_some(methods),
            rules: form.list("Rule"),
            location: form.some("Value"),
            whole_request: form.some("Value").is_none(),
            expires_hours: hours(form.get("Expires"))?,
            reason: form.needs("Reason")?,
            ..NewException::default()
        }));
        Ok(())
    })
}

#[derive(Default)]
pub struct FalsePositives {
    groups: Slot<Vec<FalsePositive>>,
    list: List,
}

impl Screen for FalsePositives {
    fn title(&self) -> String {
        "False positives".into()
    }

    fn keys(&self) -> Keys {
        vec![
            ("Enter", "example"),
            ("a", "is an attack"),
            ("e", "create exception"),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.groups
            .load(cx, async |client| client.false_positives().await);
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.groups.poll();
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        let groups = self.groups.value.as_deref().unwrap_or_default();
        let Some(group) = self.list.of(groups) else {
            return false;
        };
        match key.code {
            KeyCode::Enter => cx.push(EventView::new(&group.example)),
            KeyCode::Char('a') => cx.push(judge(&group.example, "attack")),
            KeyCode::Char('e') => cx.push(exception_form(&group.example)),
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let Some(groups) = &self.groups.value else {
            let line = self.groups.missing(theme).unwrap_or_default();
            frame.render_widget(line, area);
            return;
        };
        let [table, why] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(4)]).areas(area);
        let columns = [
            ("REQUEST", Constraint::Fill(3)),
            ("VALUE", Constraint::Fill(2)),
            ("RULE", Constraint::Fill(2)),
            ("EVENT", Constraint::Length(7)),
            ("IP", Constraint::Length(6)),
        ];
        let rows = groups.iter().map(|group| {
            vec![
                span(format!("{} {}", group.method, group.path)),
                span(group.location.clone()),
                span(group.rule.clone()),
                span(format!("{:>7}", number(group.events))),
                span(format!("{:>6}", number(group.clients))),
            ]
        });
        let empty = "No suspected false positives.";
        self.list
            .draw(frame, table, theme, &columns, rows.collect(), empty);
        if let Some(group) = self.list.of(groups) {
            let place = format!("{}, last {}", group.app, date(group.last));
            let lines = vec![
                Line::default(),
                span(clean(&group.why)).into(),
                theme.span(clean(&place), Tone::Muted).into(),
            ];
            Text::new(lines).draw(frame, why, theme);
        }
    }
}

#[derive(Default)]
pub struct Exceptions {
    exceptions: Slot<Vec<Exception>>,
    /// Also those that ended.
    all: bool,
    list: List,
}

impl Exceptions {
    fn shown(&self) -> Vec<&Exception> {
        let all = self.exceptions.value.iter().flatten();
        all.filter(|item| self.all || item.state == "active")
            .collect()
    }
}

impl Screen for Exceptions {
    fn title(&self) -> String {
        "Exceptions".into()
    }

    fn keys(&self) -> Keys {
        vec![
            ("Enter", "details"),
            ("n", "new"),
            ("e", "change expiry"),
            ("d", "revoke"),
            ("h", if self.all { "active only" } else { "all" }),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.exceptions
            .load(cx, async |client| client.exceptions().await);
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.exceptions.poll();
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        match key.code {
            KeyCode::Char('n') => cx.push(free_form()),
            KeyCode::Char('h') => self.all = !self.all,
            _ => {
                let shown = self.shown();
                let Some(item) = self.list.of(&shown) else {
                    return false;
                };
                let id = item.id;
                match key.code {
                    KeyCode::Enter => {
                        let last = item.last_used.map(|time| format!(", last {}", date(time)));
                        let text = format!(
                            "{}Owner     {}\nUses      {}{}\n",
                            exception_text(item),
                            item.owner,
                            item.used,
                            last.unwrap_or_default()
                        );
                        let title = format!("Exception {id}");
                        cx.push(Reader::new(title, lines(&text)).window());
                    }
                    KeyCode::Char('e') => {
                        let form = Form::default().text("Expires", "Counted from now.", "7d");
                        let title = format!("Expiry of exception {id}");
                        cx.push(FormWindow::new(title, form, move |form, cx| {
                            let to = Extension {
                                expires_hours: hours(form.get("Expires"))?,
                            };
                            let about = format!("Expires {} from now.", form.get("Expires"));
                            let act = async move |client: rakitra_client::Client<'_>| {
                                client.extend_exception(id, &to).await
                            };
                            cx.push(Review::act("Change expiry", "", about, act));
                            Ok(())
                        }));
                    }
                    KeyCode::Char('d') if item.state == "active" => {
                        let about = format!(
                            "{}\nOnce revoked, the rules apply to this request again.",
                            exception_text(item)
                        );
                        let title = format!("Revoke exception {id}");
                        cx.push(Review::act(title, "", about, async move |client| {
                            client.revoke_exception(id).await
                        }));
                    }
                    _ => return false,
                }
            }
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        if let Some(line) = self.exceptions.missing(theme) {
            frame.render_widget(line, area);
            return;
        }
        let columns = [
            ("STATUS", Constraint::Length(10)),
            ("SCOPE", Constraint::Fill(3)),
            ("RULE", Constraint::Fill(2)),
            ("UNTIL UTC", Constraint::Length(11)),
            ("USES", Constraint::Length(8)),
        ];
        let rows = self.shown().into_iter().map(|item| {
            vec![
                theme.badge(&item.state),
                span(format!("{} {}", item.app, item.path)),
                span(item.rules.join(", ")),
                span(moment(item.expires)),
                span(format!("{:>8}", number(item.used))),
            ]
        });
        let rows = rows.collect();
        self.list
            .draw(frame, area, theme, &columns, rows, "No exceptions.");
    }
}
