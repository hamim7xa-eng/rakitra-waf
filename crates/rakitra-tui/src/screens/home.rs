// SPDX-License-Identifier: AGPL-3.0-only
//! T01

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::text::{change, spark};
use rakitra_client::{App, Setup, Statistics, StatisticsQuery};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};

use super::{FALSE_POSITIVES, PERIODS, READINESS, category};
use crate::screens::app::AppView;
use crate::theme::{Theme, Tone};
use crate::ui::{
    Cx, Effect, Keys, List, Reader, Screen, Slot, bar, number, rate, rule, span, time,
};

/// Seconds between refreshes.
const REFRESH: u32 = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Place {
    App(String),
    FalsePositives,
    Readiness,
    NewApp,
    Setup,
}

type Task = (String, Tone, Place);

pub struct Home {
    apps: Slot<Vec<App>>,
    statistics: Slot<Statistics>,
    /// Suspected mistakes, and rules that are ready to block.
    reviews: Slot<(usize, usize)>,
    setup: Slot<Setup>,
    period: usize,
    list: List,
    seconds: u32,
}

impl Default for Home {
    fn default() -> Self {
        Self {
            apps: Slot::default(),
            statistics: Slot::default(),
            reviews: Slot::default(),
            setup: Slot::default(),
            period: 1,
            list: List::default(),
            seconds: 0,
        }
    }
}

impl Home {
    fn load_statistics(&mut self, cx: &Cx) {
        let query = StatisticsQuery {
            hours: PERIODS[self.period].0.parse().ok(),
            ..StatisticsQuery::default()
        };
        self.statistics
            .load(cx, async move |client| client.statistics(&query).await);
    }

    /// The most urgent first.
    fn tasks(&self) -> Vec<Task> {
        let mut tasks = Vec::new();
        let apps = self.apps.value.as_deref().unwrap_or_default();
        if self.apps.value.is_some() && apps.is_empty() {
            let text = "+ Add your first application".into();
            tasks.push((text, Tone::Brand, Place::NewApp));
        }
        for app in apps {
            if app.upstreams.iter().all(|upstream| !upstream.healthy) {
                let text = format!("✕ Upstream for {} is not responding", app.name);
                tasks.push((text, Tone::Bad, Place::App(app.name.clone())));
            }
        }
        for app in apps {
            let days = app.certificate.as_ref().and_then(|found| found.days_left);
            if let Some(days) = days.filter(|days| *days < 14) {
                let left = if days < 0 {
                    "has expired".into()
                } else {
                    format!("expires in {days} days")
                };
                let text = format!("⚠ Certificate for {} {left}", app.name);
                tasks.push((text, Tone::Attention, Place::App(app.name.clone())));
            }
        }
        let (groups, ready) = self.reviews.value.unwrap_or_default();
        if groups > 0 {
            let text = format!("⚑ Possible false positive groups: {groups}");
            tasks.push((text, Tone::Attention, Place::FalsePositives));
        }
        if ready > 0 {
            let text = format!("✓ Rules ready to block: {ready}");
            tasks.push((text, Tone::Good, Place::Readiness));
        }
        if self.setup.value.as_ref().is_some_and(|setup| setup.needed) {
            let text = "ℹ The web panel has no account yet".into();
            tasks.push((text, Tone::Note, Place::Setup));
        }
        tasks
    }

    /// The worst state of any application.
    fn overall(&self, theme: Theme) -> Line<'static> {
        let Some(apps) = &self.apps.value else {
            return self.apps.missing(theme).unwrap_or_default();
        };
        let count = |mode: &str| apps.iter().filter(|app| app.mode == mode).count();
        let down = apps
            .iter()
            .filter(|app| app.upstreams.iter().all(|upstream| !upstream.healthy))
            .count();
        let (text, tone) = match (down, count("off"), count("detect"), apps.len()) {
            (.., 0) => ("ℹ No applications yet".into(), Tone::Note),
            (1.., ..) => (format!("✕ Applications offline: {down}"), Tone::Bad),
            (_, off @ 1.., ..) => (
                format!("○ Applications without protection: {off}"),
                Tone::Attention,
            ),
            (.., detect @ 1.., _) => (
                format!("◐ Applications in detect only: {detect}"),
                Tone::Attention,
            ),
            _ => ("● Everything is protected".into(), Tone::Good),
        };
        let total: f64 = apps.iter().map(|app| app.requests_per_second).sum();
        vec![
            theme.span(text, tone),
            theme.span(
                format!("  Applications: {}, {} requests/s", apps.len(), rate(total)),
                Tone::Muted,
            ),
        ]
        .into()
    }
}

impl Screen for Home {
    fn title(&self) -> String {
        "Home".into()
    }

    fn keys(&self) -> Keys {
        vec![("Enter", "open"), ("p", "period"), ("s", "statistics")]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.apps.load(cx, async |client| client.apps().await);
        self.setup.load(cx, async |client| client.setup().await);
        self.reviews.load(cx, async |client| {
            let groups = client.false_positives().await?.len();
            let rules = client.readiness().await?;
            let ready = rules.iter().filter(|rule| rule.state == "ready").count();
            Ok((groups, ready))
        });
        self.load_statistics(cx);
    }

    fn tick(&mut self, cx: &mut Cx) {
        self.seconds = (self.seconds + 1) % REFRESH;
        if self.seconds == 0 && !self.statistics.is_running() {
            self.load(cx);
        }
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.apps.poll();
        self.statistics.poll();
        self.reviews.poll();
        self.setup.poll();
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        match key.code {
            KeyCode::Char('p') => {
                self.period = (self.period + 1) % PERIODS.len();
                self.load_statistics(cx);
            }
            KeyCode::Char('s') => {
                let (section, tab) = super::STATISTICS;
                cx.effects.push(Effect::Go(section, tab));
            }
            KeyCode::Enter => {
                let tasks = self.tasks();
                match self.list.of(&tasks).map(|(.., place)| place) {
                    Some(Place::App(name)) => cx.push(AppView::new(name)),
                    Some(Place::FalsePositives) => {
                        cx.effects
                            .push(Effect::Go(FALSE_POSITIVES.0, FALSE_POSITIVES.1));
                    }
                    Some(Place::Readiness) => {
                        cx.effects.push(Effect::Go(READINESS.0, READINESS.1));
                    }
                    Some(Place::NewApp) => cx.push(super::wizard::Wizard::default()),
                    Some(Place::Setup) => {
                        let lines = vec![
                            "The TUI and CLI on this server do not need an account.".into(),
                            Line::default(),
                            "For the web panel, quit with q and then run:".into(),
                            Line::default(),
                            cx.theme.span("  rakitra-waf init", Tone::Brand).into(),
                        ];
                        cx.push(Reader::new("First admin account", lines).window());
                    }
                    None => {}
                }
            }
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let [overall, _, totals, charts, _, lower] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(2),
            Constraint::Length(2),
            Constraint::Length(1),
            Constraint::Fill(1),
        ])
        .areas(area);
        frame.render_widget(self.overall(theme), overall);
        let mut attacks = Vec::new();
        match &self.statistics.value {
            Some(found) => {
                draw_totals(frame, totals, theme, found, PERIODS[self.period].1);
                draw_charts(frame, charts, theme, found);
                let most = found.categories.first().map_or(0, |item| item.events);
                attacks.extend(found.categories.iter().map(|item| {
                    vec![
                        span(category(&item.name)),
                        span(format!("{:>9}", number(item.events))),
                        theme.span(bar(item.events, most, 10), Tone::Brand),
                    ]
                }));
            }
            None => frame.render_widget(self.statistics.missing(theme).unwrap_or_default(), totals),
        }
        let [left, right] = Layout::horizontal([Constraint::Fill(1), Constraint::Fill(1)])
            .spacing(2)
            .areas(lower);
        rule(frame, left, theme, "To do");
        rule(frame, right, theme, "Top attacks");
        let below = |area: Rect| Rect {
            y: area.y + 1,
            height: area.height.saturating_sub(1),
            ..area
        };
        let tasks = self.tasks().into_iter();
        let rows = tasks.map(|(text, tone, _)| vec![theme.span(text, tone)]);
        let columns = [("", Constraint::Fill(1))];
        let empty = if self.reviews.value.is_some() {
            "Nothing."
        } else {
            "Loading…"
        };
        self.list
            .draw(frame, below(left), theme, &columns, rows.collect(), empty);
        for (row, place) in attacks.into_iter().zip(below(right).rows()) {
            let [name, count, chart] = Layout::horizontal([
                Constraint::Fill(1),
                Constraint::Length(9),
                Constraint::Length(10),
            ])
            .spacing(1)
            .areas(place);
            for (cell, place) in row.into_iter().zip([name, count, chart]) {
                frame.render_widget(cell, place);
            }
        }
    }
}

/// Two lines: the numbers, and how they changed.
pub fn draw_totals(frame: &mut Frame, area: Rect, theme: Theme, found: &Statistics, period: &str) {
    let (now, before) = (&found.totals, found.previous.as_ref());
    let p99 = now.inspection.map_or("-".into(), |found| time(found.p99));
    let tiles = [
        (
            "Request",
            number(now.requests),
            change(now.requests, before.map(|old| old.requests)),
        ),
        (
            "Blocked",
            number(now.blocked),
            change(now.blocked, before.map(|old| old.blocked)),
        ),
        (
            "Flagged",
            number(now.flagged),
            change(now.flagged, before.map(|old| old.flagged)),
        ),
        ("Inspection p99", p99, String::new()),
        ("Period", period.to_owned(), String::new()),
    ];
    let places = Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Fill(1),
        Constraint::Fill(1),
        Constraint::Length(15),
        Constraint::Length(8),
    ])
    .spacing(1)
    .split(area);
    for ((label, value, change), place) in tiles.into_iter().zip(places.iter()) {
        let value = Line::from(vec![
            Span::raw(value).patch_style(Modifier::BOLD),
            theme.span(format!(" {change}"), Tone::Muted),
        ]);
        let label = Line::from(theme.span(label, Tone::Muted));
        for (line, row) in [label, value].into_iter().zip(place.rows()) {
            frame.render_widget(line, row);
        }
    }
}

pub fn draw_charts(frame: &mut Frame, area: Rect, theme: Theme, found: &Statistics) {
    let columns = usize::from(area.width.saturating_sub(10));
    let line = |name: &str, tone, count: fn(&rakitra_client::Point) -> u64| {
        let values: Vec<_> = found.series.iter().map(count).collect();
        Line::from(vec![
            theme.span(format!("{name:<10}"), Tone::Muted),
            theme.span(spark(&values, columns), tone),
        ])
    };
    let lines = [
        line("Request", Tone::Note, |point| point.requests),
        line("Blocked", Tone::Brand, |point| point.blocked),
    ];
    for (line, row) in lines.into_iter().zip(area.rows()) {
        frame.render_widget(line, row);
    }
}
