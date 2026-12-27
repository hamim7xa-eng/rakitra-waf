// SPDX-License-Identifier: AGPL-3.0-only
//! T03: one application. The settings are a draft until they are saved.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::{
    AccessOverview, AcmeConsent, App, AppChange, AppDetail, AppOptions, AppSecrets,
    BlockPagePreview, CertificateUpload, ClientError, Done, Lock, Readiness, ReplayRequest,
    UpstreamAnswer, UpstreamTest,
};
use rakitra_rules::{AppConfig, app_text};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use serde_json::{Value, json};

use super::access::{add_form, entry_cells, remove};
use super::apps::{Check, mode_form, removal, state};
use super::replay::Run;
use super::rules::RuleView;
use super::wizard::answer_line;
use super::{read, tab_line};
use crate::form::{Form, FormWindow, split};
use crate::review::{Review, Step};
use crate::theme::{Theme, Tone, badge};
use crate::ui::{Cx, Keys, List, Reader, Screen, Slot, clean, number, pair, rate, span};

const TABS: [&str; 9] = [
    "Overview",
    "Proxy",
    "TLS",
    "Detection",
    "Limits",
    "Bot",
    "Access",
    "Block",
    "API",
];
const SUMMARY: usize = 0;
const PROXY: usize = 1;
const TLS: usize = 2;
const DETECTION: usize = 3;
const LIMITS: usize = 4;
const BOT: usize = 5;
const ACCESS: usize = 6;
const BLOCK: usize = 7;
const API: usize = 8;

/// JSON values and what they are called.
type Options = &'static [(&'static str, &'static str)];

const YES_NO: Options = &[("false", "No"), ("true", "Yes")];

/// How a setting is changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Choice(Options),
    Number,
    /// `null` when it is empty.
    Text,
    /// Separated by commas.
    Items,
    /// Several lines, in the editor.
    Page(&'static str),
}

/// What a row of a tab stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Item {
    Setting(&'static str, Kind),
    Upstream(usize),
    Endpoint(usize),
    Rule(String),
    /// An entry of the access lists, by its place in the answer.
    Entry(usize),
    Logo,
    RateLimit(usize),
    Login(usize),
    /// Opens the list of who is locked out.
    Locks,
    /// A password or secret that goes with the draft. Which one.
    Secret(&'static str),
}

/// The settings as JSON, shared with the windows that change them.
type Draft = Rc<RefCell<Value>>;

pub struct AppView {
    name: String,
    detail: Slot<AppDetail>,
    apps: Slot<Vec<App>>,
    readiness: Slot<Vec<Readiness>>,
    access: Slot<AccessOverview>,
    options: Slot<AppOptions>,
    draft: Draft,
    /// What the draft started from, and its revision. The server refuses to save it once
    /// someone else changed the application.
    saved: Value,
    revision: String,
    /// Goes with the draft when it is saved.
    extras: Rc<RefCell<Extras>>,
    tab: usize,
    lists: [List; 8],
}

#[derive(Default, Clone, PartialEq, Eq)]
struct Extras {
    acme: Option<AcmeConsent>,
    certificate: Option<CertificateUpload>,
    /// In base64.
    logo: Option<String>,
    secrets: AppSecrets,
}

fn place<'a>(settings: &'a Value, path: &str) -> &'a Value {
    path.split('.').fold(settings, |value, key| &value[key])
}

fn put(settings: &mut Value, path: &str, new: Value) {
    let mut place = settings;
    for key in path.split('.') {
        if !place.is_object() {
            *place = json!({});
        }
        place = &mut place[key];
    }
    *place = new;
}

fn as_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Array(items) => items.iter().map(as_text).collect::<Vec<_>>().join(", "),
        other => other.to_string(),
    }
}

fn length(settings: &Value, key: &str) -> usize {
    settings[key].as_array().map_or(0, Vec::len)
}

/// The settings of a tab, by their label.
fn settings_of(tab: usize, settings: &Value) -> Vec<(&'static str, Item)> {
    use Kind::{Choice, Items, Number, Page, Text};
    let set = |label, path, kind| (label, Item::Setting(path, kind));
    match tab {
        PROXY => {
            let mut rows = vec![
                set("Domain", "domains", Items),
                set(
                    "Load balancing",
                    "balance",
                    Choice(&[
                        ("round_robin", "Round robin"),
                        ("least_connections", "Least connections"),
                        ("ip_hash", "Same server per client"),
                    ]),
                ),
                set("HTTP/2 to upstream", "upstream_http2", Choice(YES_NO)),
                set("WebSocket", "websocket", Choice(YES_NO)),
                set("Verify certificate", "upstream_tls.verify", Choice(YES_NO)),
                set("Certificate name", "upstream_tls.server_name", Text),
                set("CA upstream", "upstream_tls.ca", Text),
                set("Connect timeout (s)", "timeouts.connect_seconds", Number),
                set("Read timeout (s)", "timeouts.read_seconds", Number),
                set("Trusted proxies", "client_ip.trusted_proxies", Items),
                set("Client IP header", "client_ip.header", Text),
                set(
                    "Health check",
                    "health_check",
                    Choice(&[("null", "Connection only"), ("{}", "Periodic requests")]),
                ),
            ];
            if !settings["health_check"].is_null() {
                rows.extend([
                    set("  Path", "health_check.path", Text),
                    set("  Every (s)", "health_check.interval_seconds", Number),
                    set("  Timeout (s)", "health_check.timeout_seconds", Number),
                    set("  Consecutive failures", "health_check.failures", Number),
                ]);
            }
            let upstreams = 0..length(settings, "upstreams");
            rows.splice(
                1..1,
                upstreams.map(|index| ("Upstream", Item::Upstream(index))),
            );
            rows
        }
        TLS => {
            let mut rows = vec![set(
                "TLS",
                "tls",
                Choice(&[("null", "No TLS"), ("{}", "Use TLS")]),
            )];
            if !settings["tls"].is_null() {
                rows.push(set(
                    "Certificate",
                    "tls.acme",
                    Choice(&[
                        ("false", "Your own files"),
                        ("true", "Automatic (Let's Encrypt)"),
                    ]),
                ));
                if settings["tls"]["acme"] != true {
                    rows.push(set("  Certificate file", "tls.certificate", Text));
                    rows.push(set("  Key file", "tls.key", Text));
                }
                rows.extend([
                    set(
                        "Minimum TLS version",
                        "tls.min_version",
                        Choice(&[("1.2", "TLS 1.2"), ("1.3", "TLS 1.3")]),
                    ),
                    set("Redirect HTTP to HTTPS", "tls.redirect", Choice(YES_NO)),
                    set("HSTS", "tls.hsts", Choice(YES_NO)),
                ]);
            }
            rows
        }
        DETECTION => {
            let mut rows = vec![
                set(
                    "Mode",
                    "mode",
                    Choice(&[("detect", "Detect"), ("block", "Protect"), ("off", "Off")]),
                ),
                set("Score threshold", "threshold", Number),
                set(
                    "If the engine fails",
                    "on_engine_error",
                    Choice(&[("reject", "Refuse request"), ("pass", "Pass request on")]),
                ),
            ];
            let endpoints = 0..length(settings, "endpoints");
            rows.extend(endpoints.map(|index| ("Endpoint", Item::Endpoint(index))));
            rows
        }
        BOT => bot_settings(settings),
        API => api_settings(settings),
        LIMITS => {
            let mut rows = vec![("Locked out", Item::Locks)];
            let limits = 0..length(settings, "rate_limits");
            rows.extend(limits.map(|index| ("Rate limit", Item::RateLimit(index))));
            let logins = 0..length(settings, "login_protection");
            rows.extend(logins.map(|index| ("Login protection", Item::Login(index))));
            rows.extend([
                set("Body (byte)", "limits.body_bytes", Number),
                set("Body without files (bytes)", "limits.text_bytes", Number),
                set("URL (byte)", "limits.url_bytes", Number),
                set("Number of headers", "limits.headers", Number),
                set("All headers (bytes)", "limits.header_bytes", Number),
                set("Number of parameters", "limits.parameters", Number),
                set("JSON/XML depth", "limits.depth", Number),
                set("Response start (bytes)", "limits.response_bytes", Number),
                set("Inspection time (ms)", "limits.inspection_ms", Number),
            ]);
            rows
        }
        ACCESS => {
            let mut rows = vec![
                set(
                    "Everyone else",
                    "access.default",
                    Choice(&[("allow", "Allowed"), ("deny", "Refused")]),
                ),
                set("Allow IPs", "access.allow", Items),
                set("Deny IPs", "access.deny", Items),
                set("Deny countries", "access.deny_countries", Items),
                set("Only countries", "access.only_countries", Items),
                set("Deny ASNs", "access.deny_asns", Items),
            ];
            rows.extend(gate_settings(settings));
            rows
        }
        BLOCK => vec![
            set("Status HTTP", "block_page.status", Number),
            set("Title", "block_page.title", Text),
            set("Message", "block_page.message", Text),
            set("Contact", "block_page.contact", Text),
            ("Logo", Item::Logo),
            set("HTML page", "block_page.html", Page(".html")),
            set("JSON response", "block_page.json", Page(".json")),
        ],
        _ => Vec::new(),
    }
}

const SECTION: Options = &[("null", "Off"), ("{}", "On")];
const MODES: Options = &[("detect", "Detect"), ("block", "Reject"), ("off", "Off")];
const ACTIONS: Options = &[("block", "Refuse"), ("challenge", "Challenge")];

fn bot_settings(settings: &Value) -> Vec<(&'static str, Item)> {
    use Kind::{Choice, Items, Number, Text};
    let set = |label, path, kind| (label, Item::Setting(path, kind));
    let mut rows = vec![set("Challenge", "challenge", Choice(SECTION))];
    if !settings["challenge"].is_null() {
        rows.extend([
            set("  Mode", "challenge.mode", Choice(MODES)),
            set(
                "  When",
                "challenge.when",
                Choice(&[("suspicious", "When suspicious"), ("always", "Always")]),
            ),
            set(
                "  Difficulty",
                "challenge.difficulty",
                Choice(&[("low", "Low"), ("medium", "Medium"), ("high", "High")]),
            ),
            set("  Path", "challenge.path", Text),
            set("  Valid for (s)", "challenge.valid_seconds", Number),
            set("  CAPTCHA", "challenge.captcha", Choice(SECTION)),
        ]);
        if !settings["challenge"]["captcha"].is_null() {
            rows.extend([
                set(
                    "    Provider",
                    "challenge.captcha.provider",
                    Choice(&[
                        ("turnstile", "Turnstile"),
                        ("hcaptcha", "hCaptcha"),
                        ("recaptcha", "reCAPTCHA"),
                    ]),
                ),
                set("    Site key", "challenge.captcha.site_key", Text),
                ("    Secret key", Item::Secret("captcha")),
            ]);
        }
    }
    rows.push(set("Behavior detection", "behavior", Choice(SECTION)));
    if !settings["behavior"].is_null() {
        rows.extend([
            set("  Mode", "behavior.mode", Choice(MODES)),
            set("  Max 404", "behavior.not_found", Number),
            set("  Max errors", "behavior.errors", Number),
            set("  Within (s)", "behavior.seconds", Number),
            set("  Hold for (s)", "behavior.block_seconds", Number),
            set("  Action", "behavior.action", Choice(ACTIONS)),
        ]);
    }
    rows.push(set("Waiting room", "waiting_room", Choice(SECTION)));
    if !settings["waiting_room"].is_null() {
        rows.extend([
            set("  Max visitors", "waiting_room.max_visitors", Number),
            set("  Session (s)", "waiting_room.session_seconds", Number),
        ]);
    }
    rows.push(set("Anti-replay", "anti_replay", Choice(SECTION)));
    if !settings["anti_replay"].is_null() {
        rows.extend([
            set("  Mode", "anti_replay.mode", Choice(MODES)),
            set("  Path", "anti_replay.path", Text),
            set("  Method", "anti_replay.methods", Items),
            set("  Valid for (s)", "anti_replay.valid_seconds", Number),
        ]);
    }
    rows.push(set("Dynamic protection", "dynamic", Choice(SECTION)));
    if !settings["dynamic"].is_null() {
        rows.extend([
            set("  Path", "dynamic.path", Text),
            set("  HTML", "dynamic.html", Choice(YES_NO)),
            set("  JavaScript", "dynamic.js", Choice(YES_NO)),
        ]);
    }
    rows
}

fn api_settings(settings: &Value) -> Vec<(&'static str, Item)> {
    use Kind::{Choice, Number, Text};
    let set = |label, path, kind| (label, Item::Setting(path, kind));
    let api = &settings["api"];
    let mut rows = vec![set("GraphQL", "api.graphql", Choice(SECTION))];
    if !api["graphql"].is_null() {
        rows.extend([
            set("  Mode", "api.graphql.mode", Choice(MODES)),
            set("  Path", "api.graphql.path", Text),
            set("  Depth", "api.graphql.max_depth", Number),
            set("  Complexity", "api.graphql.max_complexity", Number),
            set("  Operations/request", "api.graphql.max_batch", Number),
            set(
                "  Introspection",
                "api.graphql.introspection",
                Choice(YES_NO),
            ),
        ]);
    }
    rows.push(set("Method gRPC", "api.grpc", Choice(SECTION)));
    if !api["grpc"].is_null() {
        rows.extend([
            set("  Mode", "api.grpc.mode", Choice(MODES)),
            set("  Descriptor", "api.grpc.descriptor", Text),
        ]);
    }
    rows.push(set("WebSocket messages", "api.websocket", Choice(SECTION)));
    if !api["websocket"].is_null() {
        rows.push(set(
            "  Max (bytes)",
            "api.websocket.max_message_bytes",
            Number,
        ));
    }
    rows.push(set("API schema", "api.schema", Choice(SECTION)));
    if !api["schema"].is_null() {
        rows.extend([
            set("  Learn", "api.schema.learn", Choice(YES_NO)),
            set("  File OpenAPI", "api.schema.file", Text),
            set("  Mode", "api.schema.mode", Choice(MODES)),
        ]);
    }
    rows
}

fn gate_settings(settings: &Value) -> Vec<(&'static str, Item)> {
    use Kind::{Choice, Items, Number, Text};
    let set = |label, path, kind| (label, Item::Setting(path, kind));
    let mut rows = vec![set("Access gate", "gate", Choice(SECTION))];
    let gate = &settings["gate"];
    if gate.is_null() {
        return rows;
    }
    rows.extend([
        set(
            "  Sign-in method",
            "gate.kind",
            Choice(&[
                ("password", "Shared password"),
                ("oidc", "OIDC"),
                ("ldap", "LDAP"),
            ]),
        ),
        set("  Path", "gate.path", Text),
        set("  Session (s)", "gate.session_seconds", Number),
    ]);
    match gate["kind"].as_str() {
        Some("oidc") => rows.extend([
            set("  Issuer", "gate.issuer", Text),
            set("  Client ID", "gate.client_id", Text),
            ("  Client secret", Item::Secret("gate")),
            set("  Email", "gate.emails", Items),
            set("  Domain email", "gate.email_domains", Items),
        ]),
        Some("ldap") => rows.extend([
            set("  LDAP address", "gate.ldap_url", Text),
            set("  Bind DN", "gate.bind_dn", Text),
        ]),
        _ => rows.push(("  Password", Item::Secret("password"))),
    }
    rows
}

/// Reads what the person typed, in the notation of the settings.
fn parse(path: &str, kind: Kind, text: &str) -> Result<Value, String> {
    let whole = |text: &str| {
        text.parse::<u64>()
            .map(Value::from)
            .map_err(|_| format!("\"{text}\" is not a whole number"))
    };
    match kind {
        Kind::Number => whole(text),
        Kind::Items if path.ends_with("asns") => {
            let numbers = split(text);
            let numbers = numbers.iter().map(|item| {
                whole(item.trim_start_matches(|c: char| {
                    c.eq_ignore_ascii_case(&'a') || c.eq_ignore_ascii_case(&'s')
                }))
            });
            numbers.collect::<Result<Vec<_>, _>>().map(Value::from)
        }
        Kind::Items => Ok(split(text).into()),
        Kind::Text | Kind::Page(_) if text.trim().is_empty() => Ok(Value::Null),
        _ => Ok(text.into()),
    }
}

/// The option after or before the present one.
fn turned(options: Options, now: &Value, forward: bool) -> Value {
    let text = match now {
        Value::Object(_) => "{}".into(),
        Value::Null => "null".into(),
        other => as_text(other),
    };
    let index = options.iter().position(|(value, _)| *value == text);
    let step = if forward { 1 } else { options.len() - 1 };
    let (value, _) = options[(index.unwrap_or(0) + step) % options.len()];
    match value {
        "null" => Value::Null,
        "{}" => json!({}),
        "true" => true.into(),
        "false" => false.into(),
        // Also for `1.2`, which is text in the settings.
        text => text.into(),
    }
}

impl AppView {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            detail: Slot::default(),
            apps: Slot::default(),
            readiness: Slot::default(),
            access: Slot::default(),
            options: Slot::default(),
            draft: Rc::default(),
            saved: Value::Null,
            revision: String::new(),
            extras: Rc::default(),
            tab: SUMMARY,
            lists: Default::default(),
        }
    }

    fn app(&self) -> Option<&App> {
        let mut apps = self.apps.value.iter().flatten();
        apps.find(|app| app.name == self.name)
    }

    fn is_changed(&self) -> bool {
        *self.draft.borrow() != self.saved || *self.extras.borrow() != Extras::default()
    }

    fn items(&self) -> Vec<(&'static str, Item)> {
        let mut items = settings_of(self.tab, &self.draft.borrow());
        if self.tab == DETECTION {
            let rules = self.detail.value.iter().flat_map(|detail| &detail.rules);
            items.extend(rules.map(|rule| ("Rule", Item::Rule(rule.id.clone()))));
        }
        if self.tab == ACCESS {
            let entries = self.access.value.iter().flat_map(|access| &access.entries);
            let own = entries.enumerate().filter(|(_, entry)| {
                entry.id.is_some() && entry.app.as_ref().is_none_or(|app| *app == self.name)
            });
            items.extend(own.map(|(index, _)| ("Panel and CLI", Item::Entry(index))));
        }
        items
    }

    fn selected(&self) -> Option<Item> {
        let items = self.items();
        self.lists[self.tab]
            .of(&items)
            .map(|(_, item)| item.clone())
    }

    /// Opens a window for the value, or the editor when it has several lines.
    fn change(&self, label: &'static str, path: &'static str, kind: Kind, cx: &mut Cx) {
        let draft = Rc::clone(&self.draft);
        let now = as_text(place(&draft.borrow(), path));
        if let Kind::Page(suffix) = kind {
            cx.edit(suffix, now, move |text, _| {
                put(&mut draft.borrow_mut(), path, parse(path, kind, text)?);
                Ok(())
            });
            return;
        }
        let hint = match kind {
            Kind::Items => "Separate with commas. Empty it to remove all.",
            Kind::Text => "Leave empty to use the default.",
            _ => "",
        };
        let label = label.trim_start();
        let form = Form::default().text(label, hint, &now);
        cx.push(FormWindow::new(label, form, move |form, cx| {
            let new = parse(path, kind, form.get(label))?;
            put(&mut draft.borrow_mut(), path, new);
            cx.close();
            Ok(())
        }));
    }

    fn upstream_form(&self, index: Option<usize>, cx: &mut Cx) {
        let draft = Rc::clone(&self.draft);
        let now = index.map(|index| draft.borrow()["upstreams"][index].clone());
        let now = now.unwrap_or_else(|| json!({ "weight": 1, "backup": false }));
        let form = Form::default()
            .text(
                "Address",
                "host:port, http://host, or https://host",
                &as_text(&now["address"]),
            )
            .text(
                "Weight",
                "Share of traffic compared with the others.",
                &as_text(&now["weight"]),
            )
            .yes_no(
                "Backup",
                "Used only when the others are down.",
                now["backup"] == true,
            );
        cx.push(FormWindow::new("Upstream", form, move |form, cx| {
            let new = json!({
                "address": form.needs("Address")?,
                "weight": parse("", Kind::Number, form.get("Weight"))?,
                "backup": form.is("Backup"),
            });
            set_item(&draft, "upstreams", index, new);
            cx.close();
            Ok(())
        }));
    }

    fn endpoint_form(&self, index: Option<usize>, cx: &mut Cx) {
        let draft = Rc::clone(&self.draft);
        let now = index.map(|index| draft.borrow()["endpoints"][index].clone());
        let now = now.unwrap_or_else(|| json!({ "mode": "detect", "rules": {} }));
        let rules = now["rules"].clone();
        let modes = [
            ("", "Same as application"),
            ("detect", "Detect"),
            ("block", "Protect"),
            ("off", "Off"),
        ];
        let text = rules.as_object().into_iter().flatten();
        let text: Vec<_> = text
            .map(|(id, mode)| format!("{id}={}", as_text(mode)))
            .collect();
        let form = Form::default()
            .text(
                "Path",
                "An exact path, or a prefix ending with *.",
                &as_text(&now["path"]),
            )
            .text(
                "Method",
                "E.g. POST. Empty means all.",
                &as_text(&now["methods"]),
            )
            .choice("Mode", "", modes, &as_text(&now["mode"]))
            .text(
                "Rule modes",
                "E.g. sqli-001=block, xss-002=off",
                &text.join(", "),
            );
        cx.push(FormWindow::new("Endpoint", form, move |form, cx| {
            let mut rules = json!({});
            for item in form.list("Rule modes") {
                let (id, mode) = item
                    .split_once('=')
                    .ok_or_else(|| format!("\"{item}\": write it as rule=mode"))?;
                rules[id] = mode.into();
            }
            let new = json!({
                "path": form.needs("Path")?,
                "methods": form.list("Method"),
                "mode": form.some("Mode"),
                "rules": rules,
            });
            set_item(&draft, "endpoints", index, new);
            cx.close();
            Ok(())
        }));
    }

    fn rate_form(&self, index: Option<usize>, cx: &mut Cx) {
        let draft = Rc::clone(&self.draft);
        let now = index.map(|index| draft.borrow()["rate_limits"][index].clone());
        let now = now.unwrap_or_else(|| {
            json!({ "path": "/*", "methods": [], "key": "ip", "requests": 300,
                "seconds": 60, "mode": "detect", "action": "block" })
        });
        let form = Form::default()
            .text(
                "Name",
                "Lowercase letters, numbers, and hyphens.",
                &as_text(&now["name"]),
            )
            .text(
                "Path",
                "A prefix ending with *, e.g. /api/*.",
                &as_text(&now["path"]),
            )
            .text(
                "Method",
                "E.g. POST. Empty means all.",
                &as_text(&now["methods"]),
            )
            .text("Key", "ip, or header:name.", &as_text(&now["key"]))
            .text("Requests", "Maximum.", &as_text(&now["requests"]))
            .text("Seconds", "Within this time.", &as_text(&now["seconds"]))
            .choice("Mode", "", MODES.iter().copied(), &as_text(&now["mode"]))
            .choice(
                "Action",
                "",
                ACTIONS.iter().copied(),
                &as_text(&now["action"]),
            );
        cx.push(FormWindow::new("Rate limit", form, move |form, cx| {
            let number = |label| parse("", Kind::Number, form.get(label));
            let new = json!({
                "name": form.needs("Name")?,
                "path": form.needs("Path")?,
                "methods": form.list("Method"),
                "key": form.needs("Key")?,
                "requests": number("Request")?,
                "seconds": number("Seconds")?,
                "mode": form.get("Mode"),
                "action": form.get("Action"),
            });
            set_item(&draft, "rate_limits", index, new);
            cx.close();
            Ok(())
        }));
    }

    fn login_form(&self, index: Option<usize>, cx: &mut Cx) {
        let draft = Rc::clone(&self.draft);
        let now = index.map(|index| draft.borrow()["login_protection"][index].clone());
        let now = now.unwrap_or_else(|| {
            json!({ "name": "login", "path": "/login", "methods": ["POST"],
                "failure_status": [401, 403], "attempts": 5, "seconds": 600,
                "lock_seconds": 900, "mode": "detect" })
        });
        let form = Form::default()
            .text(
                "Name",
                "Lowercase letters, numbers, and hyphens.",
                &as_text(&now["name"]),
            )
            .text(
                "Path",
                "Where the login form is sent.",
                &as_text(&now["path"]),
            )
            .text("Method", "", &as_text(&now["methods"]))
            .text(
                "Failure status",
                "The application's response to a failed login.",
                &as_text(&now["failure_status"]),
            )
            .text(
                "Field username",
                "A form or JSON field. Empty: counted per IP only.",
                &as_text(&now["username_field"]),
            )
            .text("Attempts", "", &as_text(&now["attempts"]))
            .text("Seconds", "Within this time.", &as_text(&now["seconds"]))
            .text("Lock (s)", "", &as_text(&now["lock_seconds"]))
            .choice("Mode", "", MODES.iter().copied(), &as_text(&now["mode"]));
        cx.push(FormWindow::new(
            "Login protection",
            form,
            move |form, cx| {
                let number = |label| parse("", Kind::Number, form.get(label));
                let statuses = form.list("Failure status");
                let statuses = statuses
                    .iter()
                    .map(|status| parse("", Kind::Number, status))
                    .collect::<Result<Vec<_>, _>>()?;
                let new = json!({
                    "name": form.needs("Name")?,
                    "path": form.needs("Path")?,
                    "methods": form.list("Method"),
                    "failure_status": statuses,
                    "username_field": form.some("Field username"),
                    "attempts": number("Attempts")?,
                    "seconds": number("Seconds")?,
                    "lock_seconds": number("Lock (s)")?,
                    "mode": form.get("Mode"),
                });
                set_item(&draft, "login_protection", index, new);
                cx.close();
                Ok(())
            },
        ));
    }

    fn secret_form(&self, which: &'static str, cx: &mut Cx) {
        let extras = Rc::clone(&self.extras);
        let hint = "Never shown again. Takes effect after you save.";
        let form = Form::default().secret("New value", hint);
        cx.push(FormWindow::new("Secret", form, move |form, cx| {
            let value = Some(form.needs("New value")?);
            let secrets = &mut extras.borrow_mut().secrets;
            match which {
                "password" => secrets.gate_password = value,
                "gate" => secrets.gate_secret = value,
                _ => secrets.captcha_secret = value,
            }
            cx.close();
            Ok(())
        }));
    }

    fn upload_certificate(&self, cx: &mut Cx) {
        let (draft, extras) = (Rc::clone(&self.draft), Rc::clone(&self.extras));
        let form = Form::default()
            .text(
                "Certificate file",
                "PEM, with its intermediates. The contents are copied to the server.",
                "",
            )
            .text("Key file", "PEM. Never shown again.", "");
        cx.push(FormWindow::new(
            "Upload certificate",
            form,
            move |form, cx| {
                extras.borrow_mut().certificate = Some(CertificateUpload {
                    certificate: read(&form.needs("Certificate file")?)?,
                    key: read(&form.needs("Key file")?)?,
                });
                if draft.borrow()["tls"].is_null() {
                    draft.borrow_mut()["tls"] = json!({});
                }
                cx.close();
                Ok(())
            },
        ));
    }

    fn logo_form(&self, cx: &mut Cx) {
        let (draft, extras) = (Rc::clone(&self.draft), Rc::clone(&self.extras));
        let hint = "PNG, JPEG, WebP, or SVG, up to 32 KB. Leave empty to remove.";
        let form = Form::default().text("File logo", hint, "");
        cx.push(FormWindow::new("Logo", form, move |form, cx| {
            let image = match form.some("File logo") {
                Some(path) => {
                    let image = std::fs::read(&path)
                        .map_err(|error| format!("cannot read {path}: {error}"))?;
                    Some(BASE64_STANDARD.encode(image))
                }
                None => {
                    put(&mut draft.borrow_mut(), "block_page.logo", Value::Null);
                    None
                }
            };
            extras.borrow_mut().logo = image;
            cx.close();
            Ok(())
        }));
    }

    /// A terminal cannot show a web page, so the page of the draft is written to a file.
    fn preview_page(&self, cx: &mut Cx) {
        let settings = serde_json::from_value::<AppConfig>(self.draft.borrow().clone());
        let preview = match settings {
            Ok(settings) => BlockPagePreview {
                settings: settings.block_page,
                logo: self.extras.borrow().logo.clone(),
            },
            Err(error) => {
                cx.say(Tone::Bad, format!("✕ settings are incomplete: {error}"));
                return;
            }
        };
        let form = Form::default().text(
            "File",
            "A new HTML file on this server. Open it in a browser.",
            "rakitra-waf-block.html",
        );
        cx.push(FormWindow::new(
            "Block page preview",
            form,
            move |form, cx| {
                let path = form.needs("File")?;
                let preview = preview.clone();
                let about = format!("This draft's block page is written to {path}.");
                cx.push(Review::act("Preview", "", about, async move |client| {
                    let page = client.preview_block_page(&preview).await?;
                    crate::create(Path::new(&path), page.as_bytes()).map_err(|error| {
                        ClientError::Write(std::io::Error::other(format!("{error:#}")))
                    })?;
                    Ok(Done {
                        message: format!("✓ Written to {path}"),
                    })
                }));
                Ok(())
            },
        ));
    }

    /// A new application with the settings of this one, as the panel does it.
    fn duplicate(&self, cx: &mut Cx) {
        let base = self.saved.clone();
        let upstreams: Vec<_> = base["upstreams"]
            .as_array()
            .map(|list| list.iter().map(|item| as_text(&item["address"])).collect())
            .unwrap_or_default();
        let form = Form::default()
            .text(
                "Name",
                "Lowercase letters, numbers, and hyphens. Cannot be changed later.",
                "",
            )
            .text("Domain", "Separate with commas.", "")
            .text(
                "Upstream",
                "host:port. Separate with commas.",
                &upstreams.join(", "),
            );
        let title = format!("Duplicate {}", self.name);
        let about = format!(
            "Other settings are copied. Rules that apply only to {} are not.",
            self.name
        );
        let window = FormWindow::new(title, form, move |form, cx| {
            let name = form.needs("Name")?;
            form.needs("Domain")?;
            form.needs("Upstream")?;
            let mut settings = base.clone();
            settings["name"] = name.clone().into();
            settings["domains"] = form.list("Domain").into();
            let known = base["upstreams"].as_array().cloned().unwrap_or_default();
            settings["upstreams"] = form
                .list("Upstream")
                .into_iter()
                .map(|address| {
                    let same = known.iter().find(|item| item["address"] == *address);
                    same.cloned()
                        .unwrap_or_else(|| json!({ "address": address }))
                })
                .collect();
            if settings["mode"] != "block" {
                settings["mode"] = "detect".into();
            }
            let change = AppChange {
                settings,
                ..AppChange::default()
            };
            let title = format!("Add application {name}");
            cx.push(Review::new(title, name, async move |client, step: Step| {
                let change = AppChange {
                    dry_run: step.dry_run,
                    accept_loosening: step.accept_loosening,
                    ..change.clone()
                };
                client.add_app(&change).await
            }));
            Ok(())
        });
        cx.push(window.about(about));
    }

    fn edit_yaml(&self, cx: &mut Cx) -> Result<(), String> {
        let settings: AppConfig = serde_json::from_value(self.draft.borrow().clone())
            .map_err(|error| format!("settings are incomplete: {error}"))?;
        let text = app_text(&settings).map_err(|error| error.to_string())?;
        let draft = Rc::clone(&self.draft);
        cx.edit(".yaml", text, move |text, cx| {
            let new = AppConfig::parse(text).map_err(|error| match error.line {
                Some(line) => format!("line {line}: {error}"),
                None => error.to_string(),
            })?;
            *draft.borrow_mut() = serde_json::to_value(new).map_err(|error| error.to_string())?;
            cx.say(Tone::Note, "Not saved yet. Press s to review and apply.");
            Ok(())
        });
        Ok(())
    }

    fn save(&self, cx: &mut Cx) {
        let extras = self.extras.borrow().clone();
        // Certificates of a server without an agreement need one first.
        let agreed = self
            .options
            .value
            .as_ref()
            .is_none_or(|options| options.acme);
        if self.draft.borrow()["tls"]["acme"] == true && !agreed && extras.acme.is_none() {
            let extras = Rc::clone(&self.extras);
            let form = Form::default()
                .text("Email", "Where Let's Encrypt sends warnings. Optional.", "")
                .yes_no("Accept terms", "https://letsencrypt.org/repository/", false);
            cx.push(FormWindow::new("Let's Encrypt", form, move |form, cx| {
                if !form.is("Accept terms") {
                    return Err("automatic certificates need this consent".into());
                }
                extras.borrow_mut().acme = Some(AcmeConsent {
                    email: form.get("Email").into(),
                    accept_terms: true,
                });
                cx.close();
                cx.say(Tone::Note, "Press s again to review the changes.");
                Ok(())
            }));
            return;
        }
        let change = AppChange {
            settings: self.draft.borrow().clone(),
            revision: Some(self.revision.clone()),
            acme: extras.acme,
            certificate: extras.certificate,
            logo: extras.logo,
            secrets: extras.secrets,
            ..AppChange::default()
        };
        let name = self.name.clone();
        let (draft, extras) = (Rc::clone(&self.draft), Rc::clone(&self.extras));
        let saved = self.saved.clone();
        let title = format!("Save {name}");
        let review = Review::new(title, name.clone(), async move |client, step: Step| {
            let change = AppChange {
                dry_run: step.dry_run,
                accept_loosening: step.accept_loosening,
                ..change.clone()
            };
            client.set_app(&name, &change).await
        });
        cx.push(review.then(move |_| {
            // Unchanged, so that it is replaced by what the server has now.
            *draft.borrow_mut() = saved;
            *extras.borrow_mut() = Extras::default();
        }));
    }

    fn preview(&self, cx: &mut Cx) {
        let request = ReplayRequest {
            app: Some(self.name.clone()),
            settings: Some(self.draft.borrow().clone()),
            since_hours: Some(24 * 7),
            ..ReplayRequest::default()
        };
        cx.push(Run::new(
            format!("Impact of draft {}", self.name),
            request,
            None,
        ));
    }

    fn remove_selected(&self, item: &Item, cx: &mut Cx) -> bool {
        let (key, index) = match item {
            Item::Upstream(index) => ("upstreams", *index),
            Item::Endpoint(index) => ("endpoints", *index),
            Item::RateLimit(index) => ("rate_limits", *index),
            Item::Login(index) => ("login_protection", *index),
            Item::Entry(index) => {
                let entry = self.access.value.iter().flat_map(|access| &access.entries);
                if let Some(entry) = entry.clone().nth(*index) {
                    cx.push(remove(entry));
                }
                return true;
            }
            _ => return false,
        };
        if let Some(list) = self.draft.borrow_mut()[key].as_array_mut()
            && index < list.len()
        {
            list.remove(index);
        }
        true
    }

    fn act(&mut self, code: KeyCode, cx: &mut Cx) -> bool {
        let item = self.selected();
        let label = {
            let items = self.items();
            self.lists[self.tab]
                .of(&items)
                .map_or("", |(label, _)| label)
        };
        match (code, item) {
            (
                KeyCode::Right | KeyCode::Left | KeyCode::Enter,
                Some(Item::Setting(path, Kind::Choice(options))),
            ) => {
                let mut draft = self.draft.borrow_mut();
                let new = turned(options, place(&draft, path), code != KeyCode::Left);
                put(&mut draft, path, new);
                // Fills in the rest of a group that was just added.
                if let Ok(full) = serde_json::from_value::<AppConfig>(draft.clone())
                    && let Ok(full) = serde_json::to_value(full)
                {
                    *draft = full;
                }
            }
            (KeyCode::Enter, Some(Item::Setting(path, kind))) => self.change(label, path, kind, cx),
            (KeyCode::Enter, Some(Item::Upstream(index))) => self.upstream_form(Some(index), cx),
            (KeyCode::Enter, Some(Item::Endpoint(index))) => self.endpoint_form(Some(index), cx),
            (KeyCode::Enter, Some(Item::Rule(id))) => cx.push(RuleView::new(&id)),
            (KeyCode::Enter, Some(Item::Logo)) => self.logo_form(cx),
            (KeyCode::Enter, Some(Item::RateLimit(index))) => self.rate_form(Some(index), cx),
            (KeyCode::Enter, Some(Item::Login(index))) => self.login_form(Some(index), cx),
            (KeyCode::Enter, Some(Item::Locks)) => cx.push(Locks::new(&self.name)),
            (KeyCode::Enter, Some(Item::Secret(which))) => self.secret_form(which, cx),
            (KeyCode::Char('t'), Some(Item::Upstream(index))) => {
                let settings = self.draft.borrow().clone();
                let address = as_text(&settings["upstreams"][index]["address"]);
                cx.push(UpstreamCheck {
                    request: UpstreamTest { settings, address },
                    answer: Slot::default(),
                });
            }
            (KeyCode::Char('n'), _) => match self.tab {
                PROXY => self.upstream_form(None, cx),
                DETECTION => self.endpoint_form(None, cx),
                LIMITS => self.rate_form(None, cx),
                ACCESS => {
                    let apps = vec![self.name.clone()];
                    cx.push(add_form(&apps, Some(&self.name), "", ""));
                }
                _ => return false,
            },
            (KeyCode::Char('g'), _) if self.tab == LIMITS => self.login_form(None, cx),
            (KeyCode::Char('d'), Some(item)) => return self.remove_selected(&item, cx),
            (KeyCode::Char('d'), None) if self.tab == SUMMARY => {
                cx.push(removal(self.name.clone()).then(Cx::close));
            }
            (KeyCode::Char('m'), _) => {
                let mode = as_text(&self.saved["mode"]);
                cx.push(mode_form(self.name.clone(), &mode));
            }
            (KeyCode::Char('t'), _) => cx.push(Check::new(self.name.clone())),
            (KeyCode::Char('c'), _) if self.tab == SUMMARY => self.duplicate(cx),
            (KeyCode::Char('p'), _) if self.tab == BLOCK => self.preview_page(cx),
            (KeyCode::Char('u'), _) if self.tab == TLS => self.upload_certificate(cx),
            (KeyCode::Char('e'), _) => {
                if let Err(problem) = self.edit_yaml(cx) {
                    cx.say(Tone::Bad, format!("✕ {problem}"));
                }
            }
            (KeyCode::Char('v'), _) => self.preview(cx),
            (KeyCode::Char('s'), _) if self.is_changed() => self.save(cx),
            (KeyCode::Char('s'), _) => cx.say(Tone::Muted, "Nothing was changed."),
            (KeyCode::Esc, _) if self.is_changed() => {
                let draft = Rc::clone(&self.draft);
                let (saved, extras) = (self.saved.clone(), Rc::clone(&self.extras));
                let form = Form::default().yes_no("Discard changes", "", false);
                cx.push(FormWindow::new("Unsaved changes", form, move |form, cx| {
                    cx.close();
                    if form.is("Discard changes") {
                        *draft.borrow_mut() = saved.clone();
                        *extras.borrow_mut() = Extras::default();
                        cx.close();
                    }
                    Ok(())
                }));
            }
            _ => return false,
        }
        true
    }

    fn cells(&self, theme: Theme, label: &'static str, item: &Item) -> Vec<Span<'static>> {
        let draft = self.draft.borrow();
        let value = match item {
            Item::Setting(path, Kind::Choice(options)) => {
                let now = place(&draft, path);
                let text = match now {
                    Value::Null => "null".into(),
                    Value::Object(_) => "{}".into(),
                    other => as_text(other),
                };
                let name = options.iter().find(|(value, _)| *value == text);
                let name = name.map_or(&*text, |(_, name)| name);
                span(format!("< {name} >"))
            }
            Item::Setting(path, Kind::Page(_)) => match place(&draft, path).as_str() {
                Some(text) => span(format!("Lines: {}, Enter to edit", text.lines().count())),
                None => theme.span("default", Tone::Muted),
            },
            Item::Setting(path, kind) => match as_text(place(&draft, path)) {
                text if text.is_empty() => theme.span("-", Tone::Muted),
                text if *kind == Kind::Number => span(text.parse().map_or(text, number)),
                text => span(text),
            },
            Item::Upstream(index) => {
                let upstream = &draft["upstreams"][*index];
                let address = as_text(&upstream["address"]);
                let backup = if upstream["backup"] == true {
                    ", backup"
                } else {
                    ""
                };
                let healthy = self.app().and_then(|app| {
                    let known = app.upstreams.iter().find(|item| item.address == address);
                    known.map(|item| item.healthy)
                });
                let (symbol, tone) = match healthy {
                    Some(true) => ("● Healthy", Tone::Good),
                    Some(false) => ("✕ Down", Tone::Bad),
                    None => ("? Not used yet", Tone::Muted),
                };
                let weight = as_text(&upstream["weight"]);
                theme.span(
                    format!("{address}  {symbol}, weight {weight}{backup}"),
                    tone,
                )
            }
            Item::Endpoint(index) => {
                let endpoint = &draft["endpoints"][*index];
                let mode = match endpoint["mode"].as_str() {
                    Some(mode) => badge(mode).0,
                    None => "application mode",
                };
                let methods = match as_text(&endpoint["methods"]) {
                    text if text.is_empty() => "all methods".into(),
                    text => text,
                };
                let rules = endpoint["rules"].as_object().map_or(0, |rules| rules.len());
                let rules = match rules {
                    0 => String::new(),
                    count => format!(", custom rules: {count}"),
                };
                span(format!(
                    "{}  {methods}  {mode}{rules}",
                    as_text(&endpoint["path"])
                ))
            }
            Item::Rule(id) => {
                let rules = self.detail.value.iter().flat_map(|detail| &detail.rules);
                let mut rules = rules.filter(|rule| rule.id == *id);
                rules.next().map_or(span(""), |rule| {
                    let (mode, tone) = badge(&rule.mode);
                    let ready = self
                        .ready(id)
                        .map(|ready| format!(", {}", badge(&ready.state).0));
                    let text = format!("{id}  {mode}{}  {}", ready.unwrap_or_default(), rule.name);
                    theme.span(text, tone)
                })
            }
            Item::Entry(index) => {
                let mut entries = self.access.value.iter().flat_map(|access| &access.entries);
                let cells = entries.nth(*index).map(|entry| entry_cells(theme, entry));
                let texts = cells.iter().flatten().map(|cell| cell.content.trim());
                span(texts.collect::<Vec<_>>().join("  "))
            }
            Item::Logo if self.extras.borrow().logo.is_some() => span("new image, not saved yet"),
            Item::Logo => match as_text(place(&draft, "block_page.logo")) {
                text if text.is_empty() => theme.span("-", Tone::Muted),
                text => span(text),
            },
            Item::RateLimit(index) => {
                let limit = &draft["rate_limits"][*index];
                let text = |key: &str| as_text(&limit[key]);
                span(format!(
                    "{}  {}  {} per {} s, {}, {}",
                    text("name"),
                    text("path"),
                    text("requests"),
                    text("seconds"),
                    text("key"),
                    badge(&text("mode")).0,
                ))
            }
            Item::Login(index) => {
                let login = &draft["login_protection"][*index];
                let text = |key: &str| as_text(&login[key]);
                span(format!(
                    "{}  {}  {} failures in {} s, lock {} s, {}",
                    text("name"),
                    text("path"),
                    text("attempts"),
                    text("seconds"),
                    text("lock_seconds"),
                    badge(&text("mode")).0,
                ))
            }
            Item::Locks => span("Enter to view and unlock"),
            Item::Secret(which) => {
                let extras = self.extras.borrow();
                let new = match *which {
                    "password" => &extras.secrets.gate_password,
                    "gate" => &extras.secrets.gate_secret,
                    _ => &extras.secrets.captcha_secret,
                };
                if new.is_some() {
                    span("new, not saved yet")
                } else {
                    theme.span("Enter to replace", Tone::Muted)
                }
            }
        };
        vec![theme.span(label, Tone::Muted), value]
    }

    fn ready(&self, rule: &str) -> Option<&Readiness> {
        let mut list = self.readiness.value.iter().flatten();
        list.find(|item| item.app == self.name && item.rule == rule)
    }

    fn summary(&self, theme: Theme) -> Vec<Line<'static>> {
        let Some(app) = self.app() else {
            return self.apps.missing(theme).into_iter().collect();
        };
        let mut lines = vec![
            pair(theme, "Status", theme.badge(state(app))),
            pair(theme, "Domain", app.domains.join(", ")),
        ];
        if let Some(until) = app.paused_until {
            let text = format!("turns back on {}", rakitra_client::text::date(until));
            lines.push(pair(theme, "Paused", theme.span(text, Tone::Attention)));
        }
        for upstream in &app.upstreams {
            let (state, tone) = if upstream.healthy {
                ("● Healthy", Tone::Good)
            } else {
                ("✕ Down", Tone::Bad)
            };
            let text = format!(
                "{}  {state}, requests in flight: {}",
                upstream.address, upstream.active
            );
            lines.push(pair(theme, "Upstream", theme.span(text, tone)));
        }
        let certificate = match &app.certificate {
            None => theme.span("no TLS", Tone::Muted),
            Some(found) => match (&found.error, found.days_left) {
                (Some(error), _) => theme.span(format!("✕ {error}"), Tone::Bad),
                (None, Some(days)) if days < 14 => {
                    theme.span(format!("⚠ expires in {days} days"), Tone::Attention)
                }
                (None, Some(days)) => theme.span(format!("✓ valid for {days} days"), Tone::Good),
                (None, None) => theme.span("◐ none yet", Tone::Attention),
            },
        };
        lines.push(pair(theme, "Certificate", certificate));
        lines.push(pair(theme, "Requests/s", rate(app.requests_per_second)));
        lines.push(pair(
            theme,
            "Blocked",
            format!("{} in 24 hours", number(app.blocked)),
        ));
        let ready = self.readiness.value.iter().flatten();
        let ready: Vec<_> = ready.filter(|item| item.app == self.name).collect();
        if !ready.is_empty() {
            lines.push(Line::default());
            lines.push(theme.span("Rules still only recording", Tone::Muted).into());
        }
        for item in ready {
            let text = format!("  {}: {}", clean(&item.rule), clean(&item.why));
            lines.push(vec![theme.badge(&item.state), span(text)].into());
        }
        lines
    }
}

fn set_item(draft: &Draft, key: &str, index: Option<usize>, new: Value) {
    let mut draft = draft.borrow_mut();
    if !draft[key].is_array() {
        draft[key] = json!([]);
    }
    if let Some(list) = draft[key].as_array_mut() {
        match index.and_then(|index| list.get_mut(index)) {
            Some(place) => *place = new,
            None => list.push(new),
        }
    }
}

impl Screen for AppView {
    fn title(&self) -> String {
        let mark = if self.is_changed() {
            " (not saved yet)"
        } else {
            ""
        };
        format!("{}{mark}", self.name)
    }

    fn keys(&self) -> Keys {
        let mut keys = match self.tab {
            SUMMARY => vec![
                ("m", "mode"),
                ("t", "test"),
                ("e", "edit YAML"),
                ("c", "duplicate"),
                ("d", "delete"),
            ],
            _ => vec![("←→", "change"), ("Enter", "edit")],
        };
        match self.tab {
            PROXY => keys.extend([("n", "new upstream"), ("t", "test"), ("d", "delete")]),
            DETECTION => keys.extend([("n", "new endpoint"), ("d", "delete")]),
            ACCESS => keys.extend([("n", "add"), ("d", "delete")]),
            LIMITS => keys.extend([
                ("n", "rate limit"),
                ("g", "login protection"),
                ("d", "delete"),
            ]),
            TLS => keys.push(("u", "upload certificate")),
            BLOCK => keys.push(("p", "preview")),
            _ => {}
        }
        if self.tab != SUMMARY {
            keys.extend([("e", "edit YAML"), ("v", "impact"), ("s", "save")]);
        }
        if self.is_changed() {
            keys.retain(|(key, _)| *key != "s");
            keys.insert(0, ("s", "save"));
        }
        keys.push(("Tab", "switch tab"));
        keys
    }

    fn typing(&self) -> bool {
        self.lists[self.tab].typing()
    }

    fn load(&mut self, cx: &mut Cx) {
        let name = self.name.clone();
        self.detail
            .load(cx, async move |client| client.app(&name).await);
        self.apps.load(cx, async |client| client.apps().await);
        self.readiness
            .load(cx, async |client| client.readiness().await);
        self.access.load(cx, async |client| client.access().await);
        self.options
            .load(cx, async |client| client.app_options().await);
    }

    fn tick(&mut self, cx: &mut Cx) {
        if !self.apps.is_running() {
            self.apps.load(cx, async |client| client.apps().await);
        }
    }

    fn poll(&mut self, cx: &mut Cx) {
        self.apps.poll();
        self.readiness.poll();
        self.access.poll();
        self.options.poll();
        if self.detail.poll()
            && let Some(detail) = &self.detail.value
        {
            let settings = serde_json::to_value(&detail.settings).unwrap_or_default();
            if !self.is_changed() {
                *self.draft.borrow_mut() = settings.clone();
                self.saved = settings;
                self.revision.clone_from(&detail.revision);
            } else if detail.revision != self.revision {
                let text =
                    "⚠ Changed somewhere else. Discard this draft with Esc, then open it again.";
                cx.say(Tone::Attention, text);
            }
        }
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.typing() {
            return self.lists[self.tab].key(key);
        }
        match key.code {
            KeyCode::Tab => self.tab = (self.tab + 1) % TABS.len(),
            KeyCode::BackTab => self.tab = (self.tab + TABS.len() - 1) % TABS.len(),
            // Before there are settings, there is nothing to do but to leave.
            _ if self.detail.value.is_none() => return false,
            code => return self.act(code, cx) || self.lists[self.tab].key(key),
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let [tabs, _, content] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Fill(1),
        ])
        .areas(area);
        frame.render_widget(tab_line(theme, TABS.into_iter(), self.tab), tabs);
        if let Some(line) = self.detail.missing(theme) {
            frame.render_widget(line, content);
            return;
        }
        match self.tab {
            SUMMARY => {
                for (line, row) in crate::ui::wrap(&self.summary(theme), content.width)
                    .iter()
                    .zip(content.rows())
                {
                    frame.render_widget(line, row);
                }
            }
            _ => {
                let items = self.items();
                let rows = items
                    .iter()
                    .map(|(label, item)| self.cells(theme, label, item));
                let rows = rows.collect();
                let columns = [("", Constraint::Length(23)), ("", Constraint::Fill(1))];
                self.lists[self.tab].draw(frame, content, theme, &columns, rows, "");
            }
        }
    }
}

/// Who is locked out after failed logins.
struct Locks {
    app: String,
    locks: Slot<Vec<Lock>>,
    list: List,
}

impl Locks {
    fn new(app: &str) -> Self {
        Self {
            app: app.into(),
            locks: Slot::default(),
            list: List::default(),
        }
    }
}

impl Screen for Locks {
    fn title(&self) -> String {
        format!("Locked out of {}", self.app)
    }

    fn keys(&self) -> Keys {
        vec![("b", "unlock"), ("Esc", "close")]
    }

    fn load(&mut self, cx: &mut Cx) {
        let app = self.app.clone();
        self.locks
            .load(cx, async move |client| client.locks(&app).await);
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.locks.poll();
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        if key.code != KeyCode::Char('b') {
            return false;
        }
        let locks = self.locks.value.as_deref().unwrap_or_default();
        let Some(lock) = self.list.of(locks) else {
            return false;
        };
        let (app, id) = (self.app.clone(), lock.id.clone());
        let title = format!("Unlock {}", lock.address);
        let about = "This address can try to sign in again.";
        let review = Review::act(title, app.clone(), about, async move |client| {
            client.unlock(&app, &id).await
        });
        cx.push(review);
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        if let Some(line) = self.locks.missing(theme) {
            frame.render_widget(line, area);
            return;
        }
        let rows = self.locks.value.iter().flatten().map(|lock| {
            vec![
                span(clean(&lock.rule)),
                span(clean(&lock.address)),
                span(clean(&lock.account)),
                span(format!("{} s", lock.seconds_left)),
            ]
        });
        let columns = [
            ("RULE", Constraint::Fill(1)),
            ("ADDRESS", Constraint::Fill(2)),
            ("ACCOUNT", Constraint::Length(8)),
            ("TIME LEFT", Constraint::Length(10)),
        ];
        let rows = rows.collect();
        self.list
            .draw(frame, area, theme, &columns, rows, "Nothing is locked out.");
    }
}

/// Whether one upstream answers with the settings of the draft.
struct UpstreamCheck {
    request: UpstreamTest,
    answer: Slot<UpstreamAnswer>,
}

impl Screen for UpstreamCheck {
    fn title(&self) -> String {
        "Test connection".into()
    }

    fn keys(&self) -> Keys {
        vec![("Esc", "close")]
    }

    fn overlay(&self) -> bool {
        true
    }

    fn load(&mut self, cx: &mut Cx) {
        let request = self.request.clone();
        self.answer
            .load(cx, async move |client| client.test_upstream(&request).await);
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.answer.poll();
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if key.code == KeyCode::Enter {
            cx.close();
        }
        key.code == KeyCode::Enter
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let line = match &self.answer.value {
            Some(answer) => answer_line(theme, &self.request.address, answer),
            None => self.answer.missing(theme).unwrap_or_default(),
        };
        Reader::new(self.title(), vec![line])
            .window()
            .draw(frame, area, theme);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_exists() {
        let app = AppConfig::parse(
            "{name: a, domains: [a.test], upstreams: ['127.0.0.1:1'], health_check: {}, tls: {}, \
             challenge: {captcha: {}}, behavior: {}, waiting_room: {}, anti_replay: {}, gate: {}, \
             dynamic: {}, \
             api: {graphql: {}, grpc: {descriptor: d}, websocket: {}, \
             schema: {file: f}}}",
        );
        let settings = serde_json::to_value(app.unwrap()).unwrap();
        for tab in 0..TABS.len() {
            for (label, item) in settings_of(tab, &settings) {
                let Item::Setting(path, kind) = item else {
                    continue;
                };
                let (parent, key) = path.rsplit_once('.').unwrap_or(("", path));
                let parent = if parent.is_empty() {
                    &settings
                } else {
                    place(&settings, parent)
                };
                assert!(parent.get(key).is_some(), "{label}: {path}");
                // Every choice is a value that the settings accept.
                if let Kind::Choice(options) = kind {
                    let mut changed = settings.clone();
                    for _ in options {
                        let new = turned(options, place(&changed, path), true);
                        put(&mut changed, path, new);
                        let read = serde_json::from_value::<AppConfig>(changed.clone());
                        assert!(read.is_ok(), "{path}: {read:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn reads_what_was_typed() {
        assert_eq!(parse("threshold", Kind::Number, "7"), Ok(json!(7)));
        assert!(parse("threshold", Kind::Number, "seven").is_err());
        assert_eq!(
            parse("domains", Kind::Items, "a.id, b.id"),
            Ok(json!(["a.id", "b.id"]))
        );
        assert_eq!(
            parse("access.deny_asns", Kind::Items, "AS64500 1"),
            Ok(json!([64500, 1]))
        );
        assert_eq!(parse("block_page.title", Kind::Text, ""), Ok(Value::Null));
    }
}
