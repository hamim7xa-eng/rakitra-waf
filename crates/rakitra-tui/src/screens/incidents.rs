// SPDX-License-Identifier: AGPL-3.0-only
//! T13: attack chains, and reports of them (EZ-14).

use std::path::Path;

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::text::date;
use rakitra_client::{
    ClientError, Done, EventQuery, Incident, IncidentDetail, IncidentQuery, IncidentStep,
    stage_name,
};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;

use super::event::EventView;
use super::events::Events;
use super::{PERIODS, moment};
use crate::form::{Form, FormWindow};
use crate::review::Review;
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, List, Screen, Slot, clean, pair, span};

const LEVELS: [(&str, &str); 4] = [
    ("low", "All"),
    ("medium", "Medium and more serious"),
    ("high", "High and critical"),
    ("critical", "Critical"),
];
const FORMATS: [(&str, &str); 3] = [
    ("pdf", "PDF, to send or print"),
    ("html", "HTML, for a browser"),
    ("md", "Markdown, to edit"),
];

pub struct Incidents {
    found: Slot<Vec<Incident>>,
    query: std::rc::Rc<std::cell::RefCell<IncidentQuery>>,
    used: IncidentQuery,
    list: List,
}

impl Default for Incidents {
    fn default() -> Self {
        let query = IncidentQuery {
            since_hours: Some(168),
            limit: Some(200),
            ..IncidentQuery::default()
        };
        Self {
            found: Slot::default(),
            used: query.clone(),
            query: std::rc::Rc::new(std::cell::RefCell::new(query)),
            list: List::default(),
        }
    }
}

impl Incidents {
    fn filter_form(&self, cx: &mut Cx) {
        let query = std::rc::Rc::clone(&self.query);
        let now = query.borrow().clone();
        let hours = now.since_hours.map(|hours| hours.to_string());
        let form = Form::default()
            .choice(
                "Severity",
                "",
                LEVELS,
                now.level.as_deref().unwrap_or("low"),
            )
            .text("IP", "Of the visitor.", now.client.as_deref().unwrap_or(""))
            .choice("From the last", "", PERIODS, &hours.unwrap_or_default());
        cx.push(FormWindow::new(
            "Filter incidents",
            form,
            move |form, cx| {
                let changed = IncidentQuery {
                    level: form.some("Severity"),
                    client: form.some("IP"),
                    since_hours: form.get("From the last").parse().ok(),
                    ..query.borrow().clone()
                };
                *query.borrow_mut() = changed;
                cx.close();
                Ok(())
            },
        ));
    }
}

fn stages(incident: &Incident) -> String {
    let names = incident.stages.iter().map(|stage| stage_name(&stage.stage));
    names.collect::<Vec<_>>().join(" › ")
}

impl Screen for Incidents {
    fn title(&self) -> String {
        "Incidents".into()
    }

    fn keys(&self) -> Keys {
        vec![("Enter", "open"), ("f", "filter"), ("/", "search")]
    }

    fn about(&self) -> &'static str {
        "Events of one visitor that belong together, so that you see how far an attack went."
    }

    fn load(&mut self, cx: &mut Cx) {
        self.used = self.query.borrow().clone();
        let query = self.used.clone();
        self.found
            .load(cx, async move |client| client.incidents(&query).await);
    }

    fn poll(&mut self, cx: &mut Cx) {
        if *self.query.borrow() != self.used {
            self.load(cx);
            self.list.first();
        }
        self.found.poll();
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        let found = self.found.value.as_deref().unwrap_or_default();
        match key.code {
            KeyCode::Char('f') => self.filter_form(cx),
            KeyCode::Enter => match self.list.of(found) {
                Some(incident) => cx.push(IncidentView::new(&incident.id)),
                None => return false,
            },
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let Some(found) = &self.found.value else {
            frame.render_widget(self.found.missing(theme).unwrap_or_default(), area);
            return;
        };
        let columns = [
            ("SEVERITY", Constraint::Length(10)),
            ("LAST UTC", Constraint::Length(11)),
            ("IP", Constraint::Length(15)),
            ("FROM", Constraint::Length(4)),
            ("STAGES", Constraint::Fill(4)),
            ("EVENTS", Constraint::Length(6)),
            ("NOT BLOCKED", Constraint::Length(11)),
        ];
        let rows = found.iter().map(|incident| {
            let tone = if incident.not_blocked > 0 {
                Tone::Bad
            } else {
                Tone::Muted
            };
            vec![
                theme.badge(&incident.level),
                span(moment(incident.last)),
                span(incident.client.clone()),
                span(incident.country.clone().unwrap_or("-".into())),
                span(stages(incident)),
                span(incident.events.to_string()),
                theme.span(incident.not_blocked.to_string(), tone),
            ]
        });
        let empty = "No incidents in this time.";
        self.list
            .draw(frame, area, theme, &columns, rows.collect(), empty);
    }
}

pub struct IncidentView {
    id: String,
    detail: Slot<IncidentDetail>,
    list: List,
}

impl IncidentView {
    pub fn new(id: &str) -> Self {
        Self {
            id: id.trim().to_uppercase(),
            detail: Slot::default(),
            list: List::default(),
        }
    }

    /// Asks for a format and a file, and writes a report that only this person can read.
    fn report(&self, cx: &mut Cx) {
        let id = self.id.clone();
        let form = Form::default()
            .choice("Format", "", FORMATS, "pdf")
            .text(
                "File",
                "A new file on this computer. The ending is added.",
                &format!("incident-report-{id}"),
            )
            .text("UTC offset", "Hours, e.g. 7 for UTC+07:00.", "0");
        cx.push(FormWindow::new("Report", form, move |form, cx| {
            let format = form.get("Format").to_owned();
            let path = format!("{}.{format}", form.needs("File")?);
            let hours: i32 = form
                .get("UTC offset")
                .trim()
                .parse()
                .ok()
                .filter(|hours| (-12..=14).contains(hours))
                .ok_or("UTC offset: a whole number from -12 to 14")?;
            let id = id.clone();
            let about = format!("The report is written to {path}. It holds IPs and addresses.");
            cx.push(Review::act("Report", "", about, async move |client| {
                let mut report = Vec::new();
                let take = |bytes: &[u8]| {
                    report.extend_from_slice(bytes);
                    Ok(())
                };
                client
                    .incident_report(&id, &format, hours * 60, take)
                    .await?;
                let mut file = crate::new_file(Path::new(&path)).map_err(ClientError::Write)?;
                std::io::Write::write_all(&mut file, &report).map_err(ClientError::Write)?;
                Ok(Done {
                    message: format!("✓ Written to {path}"),
                })
            }));
            Ok(())
        }));
    }
}

fn summary(theme: Theme, incident: &Incident) -> Vec<Line<'static>> {
    let country = incident.country.as_ref().map(|name| format!("  {name}"));
    let network = incident.asn.map(|asn| format!("  AS{asn}"));
    let visitor = format!(
        "{}{}{}",
        incident.client,
        country.unwrap_or_default(),
        network.unwrap_or_default()
    );
    let total = match incident.not_blocked {
        0 if incident.events == 1 => theme.span("1 event, blocked", Tone::Good),
        _ if incident.events == 1 => theme.span("1 event, not blocked", Tone::Bad),
        0 => theme.span(
            format!("{} events, all blocked", incident.events),
            Tone::Good,
        ),
        passed => theme.span(
            format!("{} events, {passed} not blocked", incident.events),
            Tone::Bad,
        ),
    };
    let time = format!("{} to {}", date(incident.first), date(incident.last));
    vec![
        theme.badge(&incident.level).into(),
        pair(theme, "Visitor", clean(&visitor)),
        pair(theme, "Application", clean(&incident.apps.join(", "))),
        pair(theme, "Time", time),
        pair(theme, "Stages", stages(incident)),
        pair(theme, "Total", total),
    ]
}

fn found(step: &IncidentStep) -> String {
    match step.events {
        1 => step.title.clone(),
        events => format!("{} ×{events}", step.title),
    }
}

impl Screen for IncidentView {
    fn title(&self) -> String {
        self.id.clone()
    }

    fn keys(&self) -> Keys {
        vec![
            ("Enter", "open event"),
            ("r", "report"),
            ("e", "all events"),
            ("/", "search"),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        let id = self.id.clone();
        self.detail
            .load(cx, async move |client| client.incident(&id).await);
    }

    fn poll(&mut self, _: &mut Cx) {
        self.detail.poll();
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        let Some(detail) = &self.detail.value else {
            return false;
        };
        if self.list.key(key) {
            return true;
        }
        match key.code {
            KeyCode::Char('r') => self.report(cx),
            KeyCode::Char('e') => cx.push(Events::with(EventQuery {
                incident: Some(self.id.clone()),
                ..EventQuery::default()
            })),
            KeyCode::Enter => match self.list.of(&detail.steps) {
                Some(step) => cx.push(EventView::new(&step.event)),
                None => return false,
            },
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let Some(detail) = &self.detail.value else {
            frame.render_widget(self.detail.missing(theme).unwrap_or_default(), area);
            return;
        };
        let mut lines = summary(theme, &detail.incident);
        if detail.left_out > 0 {
            let text = format!("{} more events are not in this list.", detail.left_out);
            lines.push(theme.span(text, Tone::Attention).into());
        }
        lines.push(Line::default());
        let tall = u16::try_from(lines.len()).unwrap_or(u16::MAX);
        let [top, table] =
            Layout::vertical([Constraint::Length(tall), Constraint::Fill(1)]).areas(area);
        frame.render_widget(ratatui::widgets::Paragraph::new(lines), top);
        let columns = [
            ("TIME UTC", Constraint::Length(11)),
            ("STAGE", Constraint::Length(18)),
            ("WHAT WAS FOUND", Constraint::Fill(3)),
            ("FIRST REQUEST", Constraint::Fill(3)),
            ("ACTION", Constraint::Length(9)),
        ];
        let rows = detail.steps.iter().map(|step| {
            vec![
                span(moment(step.first)),
                span(stage_name(&step.stage)),
                span(found(step)),
                span(format!("{} {}", step.method, step.path)),
                theme.badge(&step.action),
            ]
        });
        self.list.draw(
            frame,
            table,
            theme,
            &columns,
            rows.collect(),
            "No events are left.",
        );
    }
}
