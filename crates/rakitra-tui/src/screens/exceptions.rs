// SPDX-License-Identifier: AGPL-3.0-only
//! T06: suspected mistakes and exceptions (EZ-06).

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::text::{date, hours};
use rakitra_client::{Exception, Extension, FalsePositive, NewException};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;

use super::advice::AdviceView;
use super::event::{EventView, judge, open_setting};
use super::moment;
use crate::form::{Form, FormWindow};
use crate::review::{Review, Step, exception_text};
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, List, Reader, Screen, Slot, Text, clean, lines, number, span};
use crate::words::{Titles, count, looks_like, place, setting_of};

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
        ("value", "This value on this page"),
        ("request", "The whole request on this page"),
    ];
    let form = Form::default()
        .text(
            "For how long",
            "E.g. 7d or 12h. An exception always ends by itself.",
            "7d",
        )
        .text(
            "Why is it safe",
            "Your team sees this later, e.g. customers may use HTML in comments.",
            "",
        )
        .choice(
            "What is safe",
            "Only the rule that matched skips it. All other rules still look.",
            scopes,
            "value",
        );
    let title = format!("Let this through ({event})");
    FormWindow::new(title, form, move |form, cx| {
        cx.push(add(NewException {
            event: Some(event.clone()),
            whole_request: form.get("What is safe") == "request",
            expires_hours: hours(form.get("For how long"))?,
            reason: form.needs("Why is it safe")?,
            ..NewException::default()
        }));
        Ok(())
    })
}

/// An exception without an event.
fn free_form() -> FormWindow {
    let form = Form::default()
        .text("Application", "", "")
        .text(
            "Page",
            "E.g. /comments. End with * for everything below it.",
            "",
        )
        .text("Method", "E.g. POST. Empty means all.", "")
        .text("Rules", "Their IDs, separated by commas.", "")
        .text(
            "Value",
            "E.g. query:id or body:note. Empty means the whole request.",
            "",
        )
        .text(
            "For how long",
            "E.g. 7d or 12h. An exception always ends by itself.",
            "7d",
        )
        .text("Why is it safe", "Your team sees this later.", "");
    FormWindow::new("New exception", form, |form, cx| {
        form.needs("Rules")?;
        let methods = form.list("Method");
        cx.push(add(NewException {
            app: Some(form.needs("Application")?),
            path: Some(form.needs("Page")?),
            methods: (!methods.is_empty()).then_some(methods),
            rules: form.list("Rules"),
            location: form.some("Value"),
            whole_request: form.some("Value").is_none(),
            expires_hours: hours(form.get("For how long"))?,
            reason: form.needs("Why is it safe")?,
            ..NewException::default()
        }));
        Ok(())
    })
}

#[derive(Default)]
pub struct FalsePositives {
    groups: Slot<Vec<FalsePositive>>,
    list: List,
    titles: Titles,
}

impl Screen for FalsePositives {
    fn title(&self) -> String {
        "Blocked by mistake?".into()
    }

    fn about(&self) -> &'static str {
        "Sometimes an ordinary visitor writes something that looks like an attack. These may be \
         such cases, and only you can tell."
    }

    fn keys(&self) -> Keys {
        vec![
            ("e", "yes, let it through"),
            ("a", "no, an attack"),
            ("i", "AI Advisor"),
            ("Enter", "see the whole request"),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.titles = cx.titles.clone();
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
            KeyCode::Char('i') => cx.push(AdviceView::new(&group.example)),
            KeyCode::Char('e') => match setting_of(&group.rule) {
                Some(setting) => open_setting(cx, &group.app, setting),
                None => cx.push(exception_form(&group.example)),
            },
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
        let [table, below] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(6)]).areas(area);
        let columns = [
            ("LOOKED LIKE", Constraint::Fill(4)),
            ("IN", Constraint::Fill(4)),
            ("REQUEST", Constraint::Fill(4)),
            ("VISITORS", Constraint::Length(8)),
            ("TIMES", Constraint::Length(5)),
        ];
        let rows = groups.iter().map(|group| {
            vec![
                span(self.titles.of(&group.rule)),
                span(place(&group.location)),
                span(format!("{} {}", group.method, group.path)),
                span(format!("{:>8}", number(group.clients))),
                span(format!("{:>5}", number(group.events))),
            ]
        });
        let empty = "Nothing to check. No real visitor seems to be blocked by mistake.";
        self.list
            .draw(frame, table, theme, &columns, rows.collect(), empty);
        if let Some(group) = self.list.of(groups) {
            let title = self.titles.of(&group.rule);
            let question = match setting_of(&group.rule) {
                Some(setting) => {
                    format!(
                        "Is this a real visitor? e: {}. a: No, an attack.",
                        setting.text()
                    )
                }
                None => "Is this a real visitor? e: Yes, let it through. a: No, an attack.".into(),
            };
            // The server says it in one of two ways, see `suspicious` in manager.rs.
            let why = if group.why.starts_with(|c: char| c.is_ascii_digit()) {
                format!("{}. Attackers usually trigger several.", group.why)
            } else {
                "Someone in your team reported it.".into()
            };
            let visitors = count(group.clients, "visitor of", "visitors of");
            let place = format!("{visitors} {}, last {}.", group.app, date(group.last));
            let mut lines = vec![Line::default()];
            if setting_of(&group.rule).is_none() {
                let text = format!("What was sent looks like {}. {why}", looks_like(&title));
                lines.push(span(clean(&text)).into());
            } else {
                lines.push(span(clean(&why)).into());
            }
            lines.push(theme.span(clean(&place), Tone::Muted).into());
            lines.push(theme.span(question, Tone::Note).into());
            Text::new(lines).draw(frame, below, theme);
        }
    }
}

#[derive(Default)]
pub struct Exceptions {
    exceptions: Slot<Vec<Exception>>,
    /// Also those that ended.
    all: bool,
    list: List,
    titles: Titles,
}

impl Exceptions {
    fn names(&self, item: &Exception) -> String {
        let mut names: Vec<_> = item.rules.iter().map(|rule| self.titles.of(rule)).collect();
        names.dedup();
        names.join(", ")
    }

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

    fn about(&self) -> &'static str {
        "What you decided to let through, because it was blocked by mistake. Each one covers a \
         single value on a single page, and ends by itself."
    }

    fn keys(&self) -> Keys {
        vec![
            ("Enter", "details"),
            ("e", "extend"),
            ("d", "end now"),
            ("n", "new"),
            ("h", if self.all { "hide ended" } else { "show ended" }),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.titles = cx.titles.clone();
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
                            "{}Made by   {}\nUsed      {} times{}\n",
                            exception_text(item),
                            item.owner,
                            item.used,
                            last.unwrap_or_default()
                        );
                        let title = format!("Exception {id}");
                        cx.push(Reader::new(title, lines(&text)).window());
                    }
                    KeyCode::Char('e') => {
                        let form = Form::default().text(
                            "For how long",
                            "Counted from now, e.g. 7d or 12h.",
                            "7d",
                        );
                        let title = format!("Extend exception {id}");
                        cx.push(FormWindow::new(title, form, move |form, cx| {
                            let to = Extension {
                                expires_hours: hours(form.get("For how long"))?,
                            };
                            let about = format!("Ends {} from now.", form.get("For how long"));
                            let act = async move |client: rakitra_client::Client<'_>| {
                                client.extend_exception(id, &to).await
                            };
                            cx.push(Review::act("Extend exception", "", about, act));
                            Ok(())
                        }));
                    }
                    KeyCode::Char('d') if item.state == "active" => {
                        let about = format!(
                            "{}\nFrom then on, the rules apply to this request again.",
                            exception_text(item)
                        );
                        let title = format!("End exception {id}");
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
        let [table, below] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(4)]).areas(area);
        let columns = [
            ("STATUS", Constraint::Length(9)),
            ("LETS THROUGH", Constraint::Fill(3)),
            ("ON PAGE", Constraint::Fill(4)),
            ("ENDS UTC", Constraint::Length(11)),
            ("USED", Constraint::Length(6)),
        ];
        let rows = self.shown().into_iter().map(|item| {
            vec![
                theme.badge(&item.state),
                span(self.names(item)),
                span(format!("{} {}", item.app, item.path)),
                span(moment(item.expires)),
                span(format!("{:>6}", number(item.used))),
            ]
        });
        let rows = rows.collect();
        self.list.draw(
            frame,
            table,
            theme,
            &columns,
            rows,
            "No exceptions. Nothing is let through.",
        );
        let shown = self.shown();
        if let Some(item) = self.list.of(&shown) {
            let location = item
                .location
                .as_deref()
                .map_or("the whole request".into(), place);
            let text = format!("Covers {location}. Because: {}", item.reason);
            let used = item
                .last_used
                .map(|time| format!(", last used {}", date(time)));
            let owner = format!("By {}{}", item.owner, used.unwrap_or_default());
            let lines = vec![
                Line::default(),
                span(clean(&text)).into(),
                theme.span(clean(&owner), Tone::Muted).into(),
            ];
            Text::new(lines).draw(frame, below, theme);
        }
    }
}
