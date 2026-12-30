// SPDX-License-Identifier: AGPL-3.0-only
//! T01

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::text::{change, spark};
use rakitra_client::{App, Event, EventQuery, Setup, Statistics, StatisticsQuery};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};

use super::advice::AdviceView;
use super::events::EventTable;
use super::{FALSE_POSITIVES, PERIODS, READINESS, STATISTICS, category};
use crate::screens::app::AppView;
use crate::theme::{Theme, Tone};
use crate::ui::{
    Cx, Effect, Keys, List, Reader, Screen, Slot, bar, clean, number, rate, rule, span, time,
};
use crate::words::{Titles, count};

/// Seconds between refreshes.
const REFRESH: u32 = 10;
/// Events under "Latest attacks", and the height of a terminal that has room for them.
const LATEST: u16 = 8;
const HIGH: u16 = 28;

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
    /// Shown when the terminal is high enough.
    latest: Slot<Vec<Event>>,
    titles: Titles,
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
            latest: Slot::default(),
            titles: Titles::default(),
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
                let text = format!("✕ {} does not answer", app.name);
                tasks.push((text, Tone::Bad, Place::App(app.name.clone())));
            }
        }
        for app in apps {
            let days = app.certificate.as_ref().and_then(|found| found.days_left);
            if let Some(days) = days.filter(|days| *days < 14) {
                let left = if days < 0 {
                    "has ended".into()
                } else {
                    format!("ends in {days} days")
                };
                let text = format!("⚠ Certificate of {} {left}", app.name);
                tasks.push((text, Tone::Attention, Place::App(app.name.clone())));
            }
        }
        let (groups, ready) = self.reviews.value.unwrap_or_default();
        if groups > 0 {
            let text = format!("⚑ Blocked by mistake? {groups} to check");
            tasks.push((text, Tone::Attention, Place::FalsePositives));
        }
        if ready > 0 {
            let text = format!(
                "✓ {} can start to block",
                count(ready as u64, "rule", "rules")
            );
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
        let in_mode = |mode: &str| apps.iter().filter(|app| app.mode == mode).count();
        let down = apps
            .iter()
            .filter(|app| app.upstreams.iter().all(|upstream| !upstream.healthy))
            .count();
        let (text, tone) = match (down, in_mode("off"), in_mode("detect"), apps.len()) {
            (.., 0) => ("ℹ No applications yet".into(), Tone::Note),
            (1.., ..) => (
                format!(
                    "✕ {} not reachable",
                    count(down as u64, "application is", "applications are")
                ),
                Tone::Bad,
            ),
            (_, off @ 1.., ..) => (
                format!(
                    "○ {} not protected",
                    count(off as u64, "application is", "applications are")
                ),
                Tone::Attention,
            ),
            (.., detect @ 1.., _) => (
                format!(
                    "◐ {}, without blocking",
                    count(
                        detect as u64,
                        "application only records",
                        "applications only record"
                    )
                ),
                Tone::Attention,
            ),
            _ => ("● Everything is protected".into(), Tone::Good),
        };
        let total: f64 = apps.iter().map(|app| app.requests_per_second).sum();
        vec![
            theme.span(text, tone),
            theme.span(format!("  {} requests/s", rate(total)), Tone::Muted),
        ]
        .into()
    }
}

impl Screen for Home {
    fn title(&self) -> String {
        "Home".into()
    }

    fn keys(&self) -> Keys {
        vec![
            ("Enter", "open"),
            ("i", "what first?"),
            ("p", "period"),
            ("s", "statistics"),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.titles = cx.titles.clone();
        self.latest.load(cx, async |client| {
            let query = EventQuery {
                limit: Some(LATEST.into()),
                ..EventQuery::default()
            };
            client.events(&query).await
        });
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
        self.latest.poll();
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
            KeyCode::Char('i') => cx.push(AdviceView::next()),
            KeyCode::Char('s') => {
                cx.effects.push(Effect::Go(STATISTICS));
            }
            KeyCode::Enter => {
                let tasks = self.tasks();
                match self.list.of(&tasks).map(|(.., place)| place) {
                    Some(Place::App(name)) => cx.push(AppView::new(name)),
                    Some(Place::FalsePositives) => {
                        cx.effects.push(Effect::Go(FALSE_POSITIVES));
                    }
                    Some(Place::Readiness) => {
                        cx.effects.push(Effect::Go(READINESS));
                    }
                    Some(Place::NewApp) => cx.push(super::wizard::Wizard::default()),
                    Some(Place::Setup) => {
                        let lines = vec![
                            "These screens and the command line on this server do not need an account.".into(),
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
        let latest = if area.height < HIGH { 0 } else { LATEST + 3 };
        let [overall, _, totals, charts, _, lower, below] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(2),
            Constraint::Length(2),
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(latest),
        ])
        .areas(area);
        frame.render_widget(self.overall(theme), overall);
        if let (Some(events), 1..) = (&self.latest.value, latest) {
            rule(frame, below, theme, "Latest attacks");
            let table = Rect {
                y: below.y + 1,
                height: below.height - 1,
                ..below
            };
            // Only to look at: the keys belong to what is to be done.
            EventTable {
                titles: &self.titles,
                events,
                empty: "No attacks yet.",
            }
            .show(frame, table, theme);
        }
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
                        theme.span(bar(item.events, most, BAR), Tone::Brand),
                    ]
                }));
            }
            None => frame.render_widget(self.statistics.missing(theme).unwrap_or_default(), totals),
        }
        // Countries only where both others still have enough room.
        let wide = u16::from(area.width >= 110);
        let [left, right, far] = Layout::horizontal([
            Constraint::Fill(4),
            Constraint::Fill(4),
            Constraint::Fill(3 * wide),
        ])
        .spacing(2)
        .areas(lower);
        if wide > 0 {
            rule(frame, far, theme, "Where attacks come from");
            let countries = self
                .statistics
                .value
                .iter()
                .flat_map(|found| &found.countries);
            for (country, row) in countries.zip(far.rows().skip(1)) {
                let line = format!("{:<6}{:>9}", clean(&country.name), number(country.events));
                frame.render_widget(Line::from(line), row);
            }
        }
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
            "Nothing. Well done."
        } else {
            "Loading…"
        };
        self.list
            .draw(frame, below(left), theme, &columns, rows.collect(), empty);
        for (row, place) in attacks.into_iter().zip(below(right).rows()) {
            let [name, count, chart] = Layout::horizontal([
                Constraint::Fill(1),
                Constraint::Length(9),
                Constraint::Length(BAR),
            ])
            .spacing(1)
            .areas(place);
            for (cell, place) in row.into_iter().zip([name, count, chart]) {
                frame.render_widget(cell, place);
            }
        }
    }
}

/// How wide the bars of the attacks are.
const BAR: u16 = 7;

/// Two lines: the numbers, and how they changed.
pub fn draw_totals(frame: &mut Frame, area: Rect, theme: Theme, found: &Statistics, period: &str) {
    let (now, before) = (&found.totals, found.previous.as_ref());
    let p99 = now.inspection.map_or("-".into(), |found| time(found.p99));
    let tiles = [
        (
            "Requests",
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
        ("Added delay", p99, String::new()),
        ("From the last", period.to_owned(), String::new()),
    ];
    let places = Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Fill(1),
        Constraint::Fill(1),
        Constraint::Length(12),
        Constraint::Length(13),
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
        line("Requests", Tone::Note, |point| point.requests),
        line("Blocked", Tone::Brand, |point| point.blocked),
    ];
    for (line, row) in lines.into_iter().zip(area.rows()) {
        frame.render_widget(line, row);
    }
}
