// SPDX-License-Identifier: AGPL-3.0-only
//! W26 for the terminal: a list of what an API is used for, and what happens to the rest.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::{App, AppChange, AppDetail, Client, ClientError, EventQuery, Plan};
use rakitra_rules::ModeName;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use serde_json::{Map, Value, json};

use super::app::AppView;
use super::events::Events;
use super::read;
use crate::form::{Form, FormWindow};
use crate::review::{Review, Step};
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, List, Screen, Slot, Text, clean, number, span};
use crate::words::count;

/// Seconds between refreshes.
const REFRESH: u32 = 10;
/// Requests outside the list are counted up to here.
const MANY: u32 = 100;
const METHODS: [&str; 8] = [
    "get", "post", "put", "patch", "delete", "head", "options", "trace",
];

/// One address in an OpenAPI document.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Endpoint {
    method: String,
    path: String,
    /// Absent when a person wrote the document.
    requests: Option<u64>,
    /// Names of what can be sent, such as `id` or `name (required)`.
    fields: Vec<String>,
}

fn endpoints(document: &Value) -> Vec<Endpoint> {
    let mut all = Vec::new();
    for (path, item) in document["paths"].as_object().into_iter().flatten() {
        for (method, operation) in item.as_object().into_iter().flatten() {
            if !METHODS.contains(&method.as_str()) {
                continue;
            }
            let named = |name: &str, required: bool| {
                if required {
                    format!("{name} (required)")
                } else {
                    name.to_owned()
                }
            };
            let shared = item["parameters"].as_array().into_iter().flatten();
            let own = operation["parameters"].as_array().into_iter().flatten();
            let parameters = shared.chain(own).filter_map(|parameter| {
                let name = parameter["name"].as_str()?;
                Some(named(name, parameter["required"] == true))
            });
            let body = &operation["requestBody"]["content"]["application/json"]["schema"];
            let required = body["required"].as_array().cloned().unwrap_or_default();
            let properties = body["properties"].as_object().into_iter().flatten();
            let properties = properties
                .map(|(name, _)| named(name, required.iter().any(|known| *known == **name)));
            all.push(Endpoint {
                method: method.clone(),
                path: path.clone(),
                requests: operation["x-observed-requests"].as_u64(),
                fields: parameters.chain(properties).collect(),
            });
        }
    }
    all
}

/// The same document with only these addresses.
fn pick(document: &Value, kept: &[Endpoint]) -> Value {
    let mut paths = Map::new();
    for (path, item) in document["paths"].as_object().into_iter().flatten() {
        let mut item = item.clone();
        let Some(operations) = item.as_object_mut() else {
            continue;
        };
        operations.retain(|name, _| {
            !METHODS.contains(&name.as_str())
                || kept
                    .iter()
                    .any(|known| known.method == *name && known.path == *path)
        });
        if operations
            .keys()
            .any(|name| METHODS.contains(&name.as_str()))
        {
            paths.insert(path.clone(), item);
        }
    }
    let mut document = document.clone();
    document["paths"] = Value::Object(paths);
    document
}

/// Where an application is on the way to a guarded API.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Stage {
    Unused,
    /// Addresses found so far, and the requests they were in.
    Learning(u64, u64),
    /// With an approved list: what happens to the rest, and how many requests did not fit.
    Guarding(ModeName, Option<u32>),
}

struct Row {
    app: App,
    stage: Stage,
}

async fn stage(client: &Client<'_>, app: &str) -> Result<Stage, ClientError> {
    let detail = client.app(app).await?;
    let schema = detail.settings.api.and_then(|api| api.schema);
    let Some(schema) = schema else {
        return Ok(Stage::Unused);
    };
    if schema.file.is_some() {
        let query = EventQuery {
            limit: Some(MANY),
            ..strange(app)
        };
        // Who may not see events still sees the rest.
        let found = client.events(&query).await.ok();
        let found = found.and_then(|events| u32::try_from(events.len()).ok());
        return Ok(Stage::Guarding(schema.mode, found));
    }
    if !schema.learn {
        return Ok(Stage::Unused);
    }
    // Nothing was learned yet is an answer, not a problem.
    let learned = client.learned_schema(app).await.unwrap_or_default();
    let found = endpoints(&learned);
    let requests = found.iter().filter_map(|item| item.requests).sum();
    Ok(Stage::Learning(found.len() as u64, requests))
}

/// Requests that were not on the list, of the last day.
fn strange(app: &str) -> EventQuery {
    EventQuery {
        app: Some(app.into()),
        rule: Some("openapi".into()),
        since_hours: Some(24),
        ..EventQuery::default()
    }
}

/// The settings with another list. Only this part is different.
fn with_schema(detail: &AppDetail, schema: &Value) -> Value {
    let mut settings = serde_json::to_value(&detail.settings).unwrap_or_default();
    if !settings["api"].is_object() {
        settings["api"] = json!({});
    }
    settings["api"]["schema"] = schema.clone();
    settings
}

async fn set(
    client: &Client<'_>,
    app: &str,
    schema: &Value,
    note: &str,
    step: Step,
) -> Result<Plan, ClientError> {
    let detail = client.app(app).await?;
    let change = AppChange {
        settings: with_schema(&detail, schema),
        revision: Some(detail.revision),
        note: format!("{app}: {}", note.to_lowercase()),
        dry_run: step.dry_run,
        accept_loosening: step.accept_loosening,
        ..AppChange::default()
    };
    client.set_app(app, &change).await
}

fn change(app: &str, title: &'static str, schema: Value) -> Review {
    let app = app.to_owned();
    let object = app.clone();
    Review::new(
        format!("{title}: {app}"),
        object,
        async move |client, step: Step| set(&client, &app, &schema, title, step).await,
    )
}

/// Another mode for the list that is in use.
fn guard(app: &str, title: &'static str, mode: &'static str) -> Review {
    let app = app.to_owned();
    let object = app.clone();
    Review::new(
        format!("{title}: {app}"),
        object,
        async move |client, step: Step| {
            let detail = client.app(&app).await?;
            let settings = serde_json::to_value(&detail.settings).unwrap_or_default();
            let mut schema = settings["api"]["schema"].clone();
            schema["mode"] = mode.into();
            set(&client, &app, &schema, title, step).await
        },
    )
}

#[derive(Default)]
pub struct ApiLists {
    rows: Slot<Vec<Row>>,
    list: List,
    seconds: u32,
}

impl ApiLists {
    fn describe(theme: Theme, row: &Row) -> Vec<Line<'static>> {
        let muted = |text: &str| Line::from(theme.span(text.to_owned(), Tone::Muted));
        let mut lines = vec![Line::default()];
        match &row.stage {
            Stage::Unused => lines.push(muted(
                "Not used, which is fine for a normal website: the other rules protect it. For an \
                 application that is only an API, press n. Rakitra WAF then learns which addresses \
                 it is used for.",
            )),
            Stage::Learning(0, _) => lines.push(muted(
                "Waiting for the first request. Use your app as you normally do. What it asks for \
                 appears here.",
            )),
            Stage::Learning(..) => lines.push(muted(
                "Wait until every part of your app was used, usually a few days. Then press Enter \
                 to check the list. It starts again when the service restarts.",
            )),
            Stage::Guarding(mode, found) => {
                let text = match found {
                    None => "Requests are compared with the list you approved.".into(),
                    Some(0) => {
                        "No request outside the list was recorded in the last 24 hours.".into()
                    }
                    Some(some) => {
                        let some = if *some >= MANY {
                            format!("{MANY} or more requests")
                        } else {
                            count(u64::from(*some), "request", "requests")
                        };
                        format!("{some} did not fit in the last 24 hours. Press v to look at them.")
                    }
                };
                lines.push(muted(&text));
                if *mode == ModeName::Block && row.app.mode != "block" {
                    let text = "⚠ Nothing is blocked yet, because the application itself is not \
                                in Protect mode.";
                    lines.push(theme.span(text, Tone::Attention).into());
                }
            }
        }
        lines
    }

    fn upload(app: &str) -> FormWindow {
        let app = app.to_owned();
        let form = Form::default().text(
            "File",
            "An OpenAPI description of your API as JSON, on this computer.",
            "",
        );
        FormWindow::new("Use an OpenAPI file", form, move |form, cx| {
            let text = read(&form.needs("File")?)?;
            let document = serde_json::from_str::<Value>(&text)
                .map_err(|_| "this is not a JSON file. Export your description as JSON")?;
            if endpoints(&document).is_empty() {
                return Err("no addresses were found in this file".into());
            }
            cx.close();
            cx.push(Checklist::with(&app, document));
            Ok(())
        })
    }
}

impl Screen for ApiLists {
    fn title(&self) -> String {
        "API protection".into()
    }

    fn about(&self) -> &'static str {
        "The rules stop what looks dangerous. This also stops what is unknown: you approve a list \
         of what your API is used for, and everything else can be blocked."
    }

    fn keys(&self) -> Keys {
        let rows = self.rows.value.as_deref().unwrap_or_default();
        let mut keys = match self.list.of(rows).map(|row| &row.stage) {
            Some(Stage::Unused) => vec![("n", "start learning")],
            Some(Stage::Learning(0, _)) => vec![("d", "turn off")],
            Some(Stage::Learning(..)) => vec![("Enter", "check the list"), ("d", "turn off")],
            Some(Stage::Guarding(mode, _)) => vec![
                match mode {
                    ModeName::Block => ("m", "only record"),
                    _ => ("b", "start to block"),
                },
                ("Enter", "see the list"),
                ("n", "learn again"),
                ("d", "turn off"),
            ],
            None => return Vec::new(),
        };
        keys.extend([("o", "use an OpenAPI file"), ("s", "all settings")]);
        keys
    }

    fn load(&mut self, cx: &mut Cx) {
        self.rows.load(cx, async |client| {
            let mut rows = Vec::new();
            for app in client.apps().await? {
                let stage = stage(&client, &app.name).await?;
                rows.push(Row { app, stage });
            }
            Ok(rows)
        });
    }

    fn tick(&mut self, cx: &mut Cx) {
        self.seconds = (self.seconds + 1) % REFRESH;
        if self.seconds == 0 && !self.rows.is_running() {
            self.load(cx);
        }
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.rows.poll();
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        let rows = self.rows.value.as_deref().unwrap_or_default();
        let Some(row) = self.list.of(rows) else {
            return false;
        };
        let app = &*row.app.name;
        let learn = || json!({ "learn": true, "file": null, "mode": "detect" });
        match (key.code, &row.stage) {
            (KeyCode::Char('n'), Stage::Unused) => cx.push(change(app, "Learn the API", learn())),
            (KeyCode::Char('n'), Stage::Guarding(..)) => {
                cx.push(change(app, "Learn again", learn()));
            }
            (KeyCode::Enter, Stage::Learning(1.., _)) => cx.push(Checklist::learned(app)),
            (KeyCode::Enter, Stage::Guarding(..)) => cx.push(Checklist::approved(app)),
            (KeyCode::Char('b'), Stage::Guarding(mode, _)) if *mode != ModeName::Block => {
                cx.push(guard(app, "Start to block", "block"));
            }
            (KeyCode::Char('m'), Stage::Guarding(mode, _)) if *mode != ModeName::Detect => {
                cx.push(guard(app, "Only record", "detect"));
            }
            (KeyCode::Char('d'), Stage::Learning(..) | Stage::Guarding(..)) => {
                cx.push(change(app, "Stop using the address list", Value::Null));
            }
            (KeyCode::Char('v'), Stage::Guarding(..)) => cx.push(Events::with(strange(app))),
            (KeyCode::Char('o'), _) => cx.push(Self::upload(app)),
            (KeyCode::Char('s'), _) => cx.push(AppView::api(app)),
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let Some(rows) = &self.rows.value else {
            let line = self.rows.missing(theme).unwrap_or_default();
            frame.render_widget(line, area);
            return;
        };
        let [table, below] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(5)]).areas(area);
        let columns = [
            ("APPLICATION", Constraint::Fill(1)),
            ("WHAT IS NOT ON THE LIST", Constraint::Fill(3)),
        ];
        let cells = rows.iter().map(|row| {
            let state = match &row.stage {
                Stage::Unused => theme.span("○ Not used", Tone::Muted),
                Stage::Learning(0, _) => theme.span("◐ Learning, nothing seen yet", Tone::Note),
                Stage::Learning(found, requests) => {
                    let text = format!(
                        "◐ Learning: {} in {}",
                        count(*found, "address", "addresses"),
                        count(*requests, "request", "requests")
                    );
                    theme.span(text, Tone::Note)
                }
                Stage::Guarding(ModeName::Block, _) => theme.span("● Is blocked", Tone::Good),
                Stage::Guarding(ModeName::Off, _) => {
                    theme.span("○ Paused, the list is kept", Tone::Muted)
                }
                Stage::Guarding(..) => theme.span("◐ Is only recorded", Tone::Attention),
            };
            vec![span(row.app.name.clone()), state]
        });
        self.list.draw(
            frame,
            table,
            theme,
            &columns,
            cells.collect(),
            "No applications yet. Add one under Applications first.",
        );
        if let Some(row) = self.list.of(rows) {
            Text::new(Self::describe(theme, row)).draw(frame, below, theme);
        }
    }
}

/// The addresses of an API. When they are not approved yet, a person chooses which of them are.
struct Checklist {
    app: String,
    document: Slot<Value>,
    /// Asked for from the server, instead of read from a file.
    from: Option<From>,
    endpoints: Vec<Endpoint>,
    /// Those that are left out.
    without: BTreeSet<usize>,
    list: List,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum From {
    Traffic,
    Approved,
}

impl Checklist {
    fn learned(app: &str) -> Self {
        Self::ask(app, Some(From::Traffic))
    }

    fn approved(app: &str) -> Self {
        Self::ask(app, Some(From::Approved))
    }

    fn with(app: &str, document: Value) -> Self {
        let mut list = Self::ask(app, None);
        list.endpoints = endpoints(&document);
        list.document.value = Some(document);
        list
    }

    fn ask(app: &str, from: Option<From>) -> Self {
        Self {
            app: app.into(),
            document: Slot::default(),
            from,
            endpoints: Vec::new(),
            without: BTreeSet::new(),
            list: List::default(),
        }
    }

    fn can_choose(&self) -> bool {
        self.from != Some(From::Approved)
    }

    fn approve(&self, document: &Value, cx: &mut Cx) {
        let chosen = self.endpoints.iter().enumerate();
        let chosen = chosen.filter(|(index, _)| !self.without.contains(index));
        let chosen: Vec<_> = chosen.map(|(_, endpoint)| endpoint.clone()).collect();
        if chosen.is_empty() {
            cx.say(Tone::Attention, "Choose at least one address.");
            return;
        }
        let document = pick(document, &chosen);
        let app = self.app.clone();
        let title = "Use the approved addresses";
        let object = app.clone();
        // The list has to be on the server before the settings can point to it. It gets another
        // name every time, so it is only sent once.
        let saved = Rc::new(RefCell::new(None::<String>));
        let review = Review::new(title, object, async move |client, step: Step| {
            let known = saved.borrow().clone();
            let file = match known {
                Some(file) => file,
                None => client.save_schema(&app, &document).await?.path,
            };
            *saved.borrow_mut() = Some(file.clone());
            let detail = client.app(&app).await?;
            let now = detail.settings.api.and_then(|api| api.schema);
            let mode = now.map(|schema| schema.mode).unwrap_or_default();
            let schema = json!({ "learn": false, "file": file, "mode": mode });
            set(&client, &app, &schema, title, step).await
        });
        cx.push(review.then(Cx::close));
    }
}

impl Screen for Checklist {
    fn title(&self) -> String {
        format!("Addresses of {}", self.app)
    }

    fn about(&self) -> &'static str {
        if self.can_choose() {
            "Does your app really use all of these? Leave out what you do not know, because an \
             attacker may have asked for it."
        } else {
            "The list you approved. Requests that are not on it are recorded or blocked."
        }
    }

    fn keys(&self) -> Keys {
        if self.can_choose() {
            vec![
                ("space", "leave out/keep"),
                ("A", "all/none"),
                ("Enter", "approve the list"),
                ("Esc", "back"),
            ]
        } else {
            vec![("/", "search"), ("Esc", "back")]
        }
    }

    fn load(&mut self, cx: &mut Cx) {
        // Not again after other changes: what was chosen belongs to this list.
        let Some(from) = self.from.filter(|_| self.document.value.is_none()) else {
            return;
        };
        let app = self.app.clone();
        self.document.load(cx, async move |client| match from {
            From::Traffic => client.learned_schema(&app).await,
            From::Approved => client.approved_schema(&app).await,
        });
    }

    fn poll(&mut self, _cx: &mut Cx) {
        if self.document.poll()
            && let Some(document) = &self.document.value
        {
            self.endpoints = endpoints(document);
        }
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        let Some(document) = self.document.value.as_ref().filter(|_| self.can_choose()) else {
            return false;
        };
        match (key.code, self.list.selected()) {
            (KeyCode::Char(' '), Some(index)) => {
                if !self.without.remove(&index) {
                    self.without.insert(index);
                }
            }
            (KeyCode::Char('A'), _) => {
                self.without = if self.without.is_empty() {
                    (0..self.endpoints.len()).collect()
                } else {
                    BTreeSet::new()
                };
            }
            (KeyCode::Enter, _) => self.approve(document, cx),
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        if let Some(line) = self.document.missing(theme) {
            frame.render_widget(line, area);
            return;
        }
        let [table, below] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(3)]).areas(area);
        let columns = [
            (
                "",
                Constraint::Length(if self.can_choose() { 3 } else { 0 }),
            ),
            ("METHOD", Constraint::Length(7)),
            ("ADDRESS", Constraint::Fill(1)),
            ("SEEN", Constraint::Length(9)),
        ];
        let rows = self.endpoints.iter().enumerate().map(|(index, item)| {
            let kept = !self.without.contains(&index);
            let mark: Span = match (self.can_choose(), kept) {
                (false, _) => span(""),
                (true, true) => theme.span("[x]", Tone::Good),
                (true, false) => theme.span("[ ]", Tone::Muted),
            };
            let seen = item.requests.map_or("-".into(), number);
            vec![
                mark,
                span(item.method.to_uppercase()),
                span(item.path.clone()),
                span(format!("{seen:>9}")),
            ]
        });
        let empty = "No addresses.";
        self.list
            .draw(frame, table, theme, &columns, rows.collect(), empty);
        if let Some(item) = self.list.of(&self.endpoints) {
            let text = if item.fields.is_empty() {
                "Nothing is sent with it.".into()
            } else {
                format!("Can be sent with it: {}", item.fields.join(", "))
            };
            let line = theme.span(clean(&text), Tone::Muted);
            Text::new(vec![Line::default(), line.into()]).draw(frame, below, theme);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document() -> Value {
        json!({
            "openapi": "3.0.3",
            "paths": {
                "/orders": {
                    "parameters": [{ "name": "lang", "in": "query" }],
                    "get": { "x-observed-requests": 12 },
                    "post": {
                        "requestBody": { "content": { "application/json": { "schema": {
                            "required": ["item"],
                            "properties": { "item": {}, "note": {} }
                        } } } }
                    }
                },
                "/debug": { "get": {} }
            }
        })
    }

    #[test]
    fn lists_what_an_api_is_used_for() {
        let mut found = endpoints(&document());
        found.sort_by(|a, b| (&a.path, &a.method).cmp(&(&b.path, &b.method)));
        let names: Vec<_> = found
            .iter()
            .map(|item| format!("{} {}", item.method, item.path))
            .collect();
        assert_eq!(names, ["get /debug", "get /orders", "post /orders"]);
        assert_eq!(found[1].requests, Some(12));
        assert_eq!(found[2].fields, ["lang", "item (required)", "note"]);
        for strange in [
            json!(null),
            json!({ "paths": [1] }),
            json!({ "paths": { "/a": 1 } }),
        ] {
            assert_eq!(endpoints(&strange), []);
        }
    }

    #[test]
    fn what_is_left_out_is_not_approved() {
        let all = endpoints(&document());
        let kept: Vec<_> = all
            .into_iter()
            .filter(|item| item.method == "post")
            .collect();
        let picked = pick(&document(), &kept);
        assert_eq!(endpoints(&picked), kept);
        assert_eq!(picked["paths"].as_object().unwrap().len(), 1);
        // The rest of the document stays.
        assert_eq!(picked["openapi"], "3.0.3");
        assert!(picked["paths"]["/orders"]["parameters"].is_array());
    }
}
