// SPDX-License-Identifier: AGPL-3.0-only
//! T04: events, as they happen.

use std::cell::RefCell;
use std::rc::Rc;

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::{Event, EventQuery};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;

use super::event::EventView;
use super::{Everything, app_options, categories, clock, export_all};
use crate::form::{Form, FormWindow};
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, List, Screen, Slot, clean, span};

/// Asked for at first, and kept at most while it runs.
const FIRST: u32 = 200;
const MOST: usize = 2000;

pub struct Events {
    events: Vec<Event>,
    first: Slot<Vec<Event>>,
    more: Slot<Vec<Event>>,
    apps: Slot<Vec<String>>,
    /// Shared with the window that changes it.
    filter: Rc<RefCell<EventQuery>>,
    /// What the events were asked with.
    used: EventQuery,
    paused: bool,
    list: List,
}

impl Default for Events {
    fn default() -> Self {
        Self::with(EventQuery::default())
    }
}

impl Events {
    pub fn with(filter: EventQuery) -> Self {
        Self {
            events: Vec::new(),
            first: Slot::default(),
            more: Slot::default(),
            apps: Slot::default(),
            used: filter.clone(),
            filter: Rc::new(RefCell::new(filter)),
            paused: false,
            list: List::default(),
        }
    }

    fn filter_form(&self, cx: &mut Cx) {
        let filter = Rc::clone(&self.filter);
        let now = filter.borrow().clone();
        let text = |value: &Option<String>| value.clone().unwrap_or_default();
        let apps = self.apps.value.as_deref().unwrap_or_default();
        let actions = [("", "All"), ("blocked", "Blocked"), ("flagged", "Flagged")];
        let hours = now.since_hours.map(|hours| hours.to_string());
        let periods = [("", "Everything stored")]
            .into_iter()
            .chain(super::PERIODS);
        let form = Form::default()
            .choice("Application", "", app_options(apps, "All"), &text(&now.app))
            .choice("Action", "", actions, &text(&now.action))
            .choice("Category", "", categories(), &text(&now.category))
            .text("Rule", "Rule ID", &text(&now.rule))
            .text("Client IP", "", &text(&now.client))
            .choice("Period", "", periods, &hours.unwrap_or_default());
        cx.push(FormWindow::new("Filter event", form, move |form, cx| {
            *filter.borrow_mut() = EventQuery {
                app: form.some("Application"),
                action: form.some("Action"),
                category: form.some("Category"),
                rule: form.some("Rule"),
                client: form.some("Client IP"),
                since_hours: form.get("Period").parse().ok(),
                ..EventQuery::default()
            };
            cx.close();
            Ok(())
        }));
    }

    fn describe(&self) -> String {
        let EventQuery {
            app,
            rule,
            category,
            client,
            action,
            since_hours,
            ..
        } = &self.used;
        let parts = [
            app.clone(),
            action
                .as_deref()
                .map(|name| crate::theme::badge(name).0.into()),
            category.as_deref().map(|name| super::category(name).into()),
            rule.clone(),
            client.clone(),
            since_hours.map(|hours| format!("last {hours} hours")),
        ];
        let parts: Vec<_> = parts.into_iter().flatten().collect();
        if parts.is_empty() {
            String::new()
        } else {
            format!("  Filter: {}", parts.join(", "))
        }
    }
}

/// What was found, in a few words.
pub fn threat(event: &Event) -> String {
    match (&event.error, event.rules.first()) {
        (Some(_), _) => "inspection failed".into(),
        (None, Some(hit)) if event.rules.len() > 1 => {
            format!("{} +{}", hit.rule, event.rules.len() - 1)
        }
        (None, Some(hit)) => hit.rule.clone(),
        (None, None) => "-".into(),
    }
}

impl Screen for Events {
    fn title(&self) -> String {
        "Events".into()
    }

    fn keys(&self) -> Keys {
        vec![
            ("Enter", "open"),
            ("f", "filter"),
            ("space", if self.paused { "resume" } else { "pause" }),
            ("x", "export"),
            ("/", "search"),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.used = self.filter.borrow().clone();
        let query = EventQuery {
            limit: Some(FIRST),
            ..self.used.clone()
        };
        self.more = Slot::default();
        self.first
            .load(cx, async move |client| client.events(&query).await);
        if self.apps.value.is_none() {
            self.apps.load(cx, async |client| {
                let apps = client.apps().await?;
                Ok(apps.into_iter().map(|app| app.name).collect())
            });
        }
    }

    fn tick(&mut self, cx: &mut Cx) {
        if self.paused || self.first.is_running() || self.more.is_running() {
            return;
        }
        // Also asks again after the server was away.
        if self.first.error.is_some() {
            self.load(cx);
            return;
        }
        let query = EventQuery {
            after: Some(self.events.first().map_or(0, |event| event.number)),
            limit: Some(1000),
            ..self.used.clone()
        };
        self.more
            .load(cx, async move |client| client.events(&query).await);
    }

    fn poll(&mut self, cx: &mut Cx) {
        self.apps.poll();
        if *self.filter.borrow() != self.used {
            self.load(cx);
            self.list.first();
        }
        if self.first.poll()
            && let Some(events) = &mut self.first.value
        {
            self.events = std::mem::take(events);
        }
        if self.more.poll()
            && let Some(new) = self.more.value.take()
        {
            self.list.moved(new.len());
            // They come oldest first.
            self.events.splice(0..0, new.into_iter().rev());
            self.events.truncate(MOST);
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
            KeyCode::Char('f') => self.filter_form(cx),
            KeyCode::Char(' ') => self.paused = !self.paused,
            KeyCode::Char('x') => export_all(
                cx,
                "rakitra-waf-event.jsonl",
                Everything::Events(self.used.clone()),
            ),
            KeyCode::Enter => match self.list.of(&self.events) {
                Some(event) => cx.push(EventView::new(&event.id)),
                None => return false,
            },
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        if let Some(line) = self.first.missing(theme) {
            frame.render_widget(line, area);
            return;
        }
        let [state, table] =
            Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(area);
        let error = self.more.error.as_ref();
        let live = match (error, self.paused) {
            (Some(error), _) => theme.span(format!("✕ {}", clean(error)), Tone::Bad),
            (None, true) => theme.span("○ paused", Tone::Attention),
            (None, false) => theme.span("● live", Tone::Good),
        };
        let filter = theme.span(clean(&self.describe()), Tone::Muted);
        frame.render_widget(Line::from(vec![live, filter]), state);
        event_table(&mut self.list, frame, table, theme, &self.events);
    }
}

pub fn event_table(list: &mut List, frame: &mut Frame, area: Rect, theme: Theme, events: &[Event]) {
    const DAY: i64 = 24 * 60 * 60 * 1000;
    let today = events.first().map_or(0, |event| event.time) / DAY;
    let same_day = events.iter().all(|event| event.time / DAY == today);
    let columns = [
        ("UTC", Constraint::Length(if same_day { 8 } else { 11 })),
        ("ACTION", Constraint::Length(10)),
        ("APP", Constraint::Fill(1)),
        ("RULE", Constraint::Fill(2)),
        ("REQUEST", Constraint::Fill(2)),
        ("IP", Constraint::Length(15)),
    ];
    let rows = events.iter().map(|event| {
        let time = if event.time / DAY == today {
            clock(event.time)
        } else {
            super::moment(event.time)
        };
        vec![
            span(time),
            theme.badge(&event.action),
            span(event.app.clone()),
            span(threat(event)),
            span(format!("{} {}", event.method, event.path)),
            span(event.client.clone().unwrap_or_else(|| "-".into())),
        ]
    });
    list.draw(frame, area, theme, &columns, rows.collect(), "No events.");
}
