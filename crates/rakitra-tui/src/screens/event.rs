// SPDX-License-Identifier: AGPL-3.0-only
//! T05: why one request was refused (EZ-05).

use std::fmt::Write;

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::text::date;
use rakitra_client::{Event, EventDetail, EventQuery, Judgement, RecordedRequest};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;

use super::access::add_form;
use super::advice::AdviceView;
use super::app::AppView;
use super::events::EventTable;
use super::exceptions::exception_form;
use super::incidents::IncidentView;
use super::rules::RuleView;
use super::{ACCESS, tab_line};
use crate::review::Review;
use crate::theme::{Theme, Tone, badge};
use crate::ui::{Cx, Effect, Keys, List, Reader, Screen, Slot, Text, clean, lines, pair, span};
use crate::words::{Setting, Titles, is_attack, looks_like, place, setting_of};

const TABS: [&str; 4] = ["Overview", "What was sent", "Rules", "Same visitor"];
const RULES: usize = 2;
const HISTORY: usize = 3;

pub struct EventView {
    id: String,
    detail: Slot<EventDetail>,
    history: Slot<Vec<Event>>,
    tab: usize,
    text: Text,
    rules: List,
    list: List,
    titles: Titles,
}

/// `attack`, or `mistake` for a false positive.
pub fn judge(id: &str, verdict: &str) -> Review {
    let (title, about) = match verdict {
        "attack" => (
            "An attack",
            "This was not a real visitor. Requests like this one are no longer shown under \
             \"Blocked by mistake?\".",
        ),
        _ => (
            "Blocked by mistake",
            "This was a real visitor. Your team sees it under \"Blocked by mistake?\". The same \
             request stays blocked until you let it through with e.",
        ),
    };
    let (id, verdict) = (id.to_owned(), verdict.to_owned());
    Review::act(title, id.clone(), about, async move |client| {
        let judgement = Judgement {
            verdict: verdict.clone(),
        };
        client.judge(&id, &judgement).await
    })
}

/// Something a shell reads as exactly this text. Visitors choose it, and terminals act on
/// control characters even while they are pasted.
fn quote(text: &str) -> String {
    let hidden =
        |c: char| rakitra_client::text::printable(c.to_string().as_bytes()) != c.to_string();
    if !text.contains(|c: char| c == '\n' || c == '\t' || hidden(c)) {
        return format!("'{}'", text.replace('\'', r"'\''"));
    }
    let mut quoted = String::from("$'");
    for c in text.chars() {
        match c {
            '\\' => quoted.push_str(r"\\"),
            '\'' => quoted.push_str(r"\'"),
            c if c == '\n' || c == '\t' || hidden(c) => {
                for byte in c.to_string().bytes() {
                    let _ = write!(quoted, "\\x{byte:02x}");
                }
            }
            c => quoted.push(c),
        }
    }
    quoted + "'"
}

/// The recorded request, whose secrets were replaced.
fn curl(request: &RecordedRequest) -> String {
    let host = request.headers.iter();
    let mut host = host.filter(|(name, _)| name.eq_ignore_ascii_case("host"));
    let host = host.next().map_or("localhost", |(_, value)| value);
    // Without `-g` and `--path-as-is` the path would not be sent the way it came.
    let mut command = format!("curl -g --path-as-is -X {}", quote(&request.method));
    for (name, value) in &request.headers {
        if ["host", "content-length"]
            .iter()
            .all(|skip| !name.eq_ignore_ascii_case(skip))
        {
            command += &format!(" \\\n  -H {}", quote(&format!("{name}: {value}")));
        }
    }
    if let Some(body) = request.body.as_ref().filter(|body| !body.is_empty()) {
        command += &format!(" \\\n  --data-raw {}", quote(body));
    }
    let url = format!("https://{host}{}", request.target);
    format!("{command} \\\n  --url {}", quote(&url))
}

impl EventView {
    pub fn new(id: &str) -> Self {
        Self {
            id: id.trim().to_uppercase(),
            detail: Slot::default(),
            history: Slot::default(),
            tab: 0,
            text: Text::default(),
            rules: List::default(),
            list: List::default(),
            titles: Titles::default(),
        }
    }

    fn load_history(&mut self, cx: &Cx) {
        let client = self.detail.value.as_ref();
        let client = client.and_then(|detail| detail.event.client.clone());
        if let Some(address) = client {
            let query = EventQuery {
                client: Some(address),
                limit: Some(100),
                ..EventQuery::default()
            };
            self.history
                .load(cx, async move |client| client.events(&query).await);
        } else {
            self.history.value = Some(Vec::new());
        }
    }

    fn describe(&mut self, theme: Theme) {
        let Some(detail) = &self.detail.value else {
            return;
        };
        self.text = Text::new(if self.tab == 0 {
            summary(theme, &self.titles, detail)
        } else {
            request_lines(theme, detail)
        });
    }
}

fn summary(theme: Theme, titles: &Titles, detail: &EventDetail) -> Vec<Line<'static>> {
    let event = &detail.event;
    let status = event.status.map(|status| format!(" with status {status}"));
    let (action, tone) = badge(&event.action);
    let action = format!("{action}{}", status.unwrap_or_default());
    let mut lines = vec![Line::from(theme.span(action, tone))];
    if let Some(error) = &event.error {
        let text = format!("✕ Inspection failed: {}", clean(error));
        lines.push(theme.span(text, Tone::Bad).into());
    }
    for reason in &detail.reasons {
        let title = titles.of(&reason.rule);
        let heading = if setting_of(&reason.rule).is_some() {
            title.clone()
        } else if is_attack(&title) {
            format!("Looked like {title}, in {}", place(&reason.location))
        } else {
            // A rule of your own, or the API list.
            format!("{title}, in {}", place(&reason.location))
        };
        lines.push(Line::default());
        lines.push(ratatui::text::Span::styled(clean(&heading), theme.heading()).into());
        lines.push(span(clean(&reason.text)).into());
        if !reason.matched.is_empty() {
            let matched = theme.span(clean(&reason.matched), Tone::Brand);
            lines.push(
                vec![
                    theme.span(format!("{:<13} ", "Sent"), Tone::Muted),
                    span(clean(&reason.before)),
                    theme.span("»", Tone::Brand),
                    matched.patch_style(ratatui::style::Modifier::BOLD),
                    theme.span("«", Tone::Brand),
                    span(clean(&reason.after)),
                ]
                .into(),
            );
            if setting_of(&reason.rule).is_none() {
                let text = format!("The marked part looks like {}.", looks_like(&title));
                lines.push(pair(theme, "", theme.span(text, Tone::Muted)));
            }
        }
        let name = reason.name.as_deref().map(|name| format!("  {name}"));
        let rule = format!("{}{}", reason.rule, name.unwrap_or_default());
        lines.push(pair(theme, "Rule", rule));
    }
    lines.push(Line::default());
    let country = event.country.as_ref().map(|name| format!("  {name}"));
    let network = event.asn.map(|asn| format!("  AS{asn}"));
    let client = event.client.as_deref().unwrap_or("unknown");
    let client = format!(
        "{client}{}{}",
        country.unwrap_or_default(),
        network.unwrap_or_default()
    );
    lines.push(pair(theme, "Visitor", client));
    lines.push(pair(theme, "Application", event.app.clone()));
    lines.push(pair(
        theme,
        "Request",
        format!("{} {}", event.method, event.path),
    ));
    lines.push(pair(
        theme,
        "Points",
        format!("{}, blocked from {}", event.score, event.threshold),
    ));
    lines.push(pair(theme, "Time", date(event.time)));
    if !event.rules.is_empty() {
        let help = match setting(event) {
            Some(setting) => format!(
                "Blocked by mistake? This is a setting and not a rule. Press e: {}.",
                setting.text()
            ),
            None => {
                "Was this a real visitor? Press e to let it through, or a when it was an attack."
                    .into()
            }
        };
        lines.push(Line::default());
        lines.push(theme.span(help, Tone::Note).into());
    }
    lines
}

/// The setting behind all that was found, if there is one.
fn setting(event: &Event) -> Option<Setting> {
    let mut found = event.rules.iter().map(|hit| setting_of(&hit.rule));
    let first = found.next()??;
    found.all(|other| other.is_some()).then_some(first)
}

/// Opens where a built-in check is set up.
pub fn open_setting(cx: &mut Cx, app: &str, setting: Setting) {
    match setting {
        Setting::Access => cx.effects.push(Effect::Go(ACCESS)),
        _ => cx.push(AppView::at(app, setting)),
    }
}

/// Lets this request through: a form, or the setting that stopped it.
pub fn let_through(cx: &mut Cx, event: &Event) {
    match setting(event) {
        Some(setting) => open_setting(cx, &event.app, setting),
        None => cx.push(exception_form(&event.id)),
    }
}

/// A form that is filled in with the IP of the visitor.
pub fn block(cx: &mut Cx, event: &Event) {
    match &event.client {
        Some(address) => {
            let apps = vec![event.app.clone()];
            let reason = format!("Event {}", event.id);
            cx.push(add_form(&apps, Some(&event.app), address, &reason));
        }
        None => cx.say(Tone::Attention, "The IP of this visitor is unknown."),
    }
}

fn request_lines(theme: Theme, detail: &EventDetail) -> Vec<Line<'static>> {
    let Some(request) = &detail.request else {
        let text = "What was sent was not recorded, or is already deleted.";
        return vec![theme.span(text, Tone::Muted).into()];
    };
    let mut all = vec![
        theme
            .span("Passwords, tokens, and cookies are masked.", Tone::Muted)
            .into(),
        Line::default(),
        span(clean(&format!("{} {}", request.method, request.target))).into(),
    ];
    for (name, value) in &request.headers {
        let name = theme.span(format!("{}: ", clean(name)), Tone::Muted);
        all.push(vec![name, span(clean(value))].into());
    }
    match &request.body {
        Some(body) if body.is_empty() => {}
        Some(body) => {
            all.push(Line::default());
            all.extend(lines(body));
        }
        None => all.push(theme.span("(body not stored)", Tone::Muted).into()),
    }
    all
}

impl Screen for EventView {
    fn title(&self) -> String {
        self.id.clone()
    }

    fn keys(&self) -> Keys {
        vec![
            ("e", "let through"),
            ("a", "an attack"),
            ("b", "block IP"),
            ("i", "AI Advisor"),
            ("n", "incident"),
            ("Tab", "tab"),
            ("F", "report as mistake"),
            ("c", "curl command"),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.titles = cx.titles.clone();
        let id = self.id.clone();
        self.detail
            .load(cx, async move |client| client.event(&id).await);
    }

    fn poll(&mut self, cx: &mut Cx) {
        self.history.poll();
        if self.detail.poll() && self.detail.value.is_some() {
            self.describe(cx.theme);
            self.load_history(cx);
        }
    }

    fn typing(&self) -> bool {
        match self.tab {
            RULES => self.rules.typing(),
            HISTORY => self.list.typing(),
            _ => false,
        }
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        let Some(detail) = &self.detail.value else {
            return false;
        };
        if self.typing() {
            let list = if self.tab == RULES {
                &mut self.rules
            } else {
                &mut self.list
            };
            return list.key(key);
        }
        let event = &detail.event;
        match key.code {
            KeyCode::Tab | KeyCode::BackTab => {
                let step = if key.code == KeyCode::Tab {
                    1
                } else {
                    TABS.len() - 1
                };
                self.tab = (self.tab + step) % TABS.len();
                self.describe(cx.theme);
            }
            KeyCode::Char('F') if !event.rules.is_empty() => cx.push(judge(&event.id, "mistake")),
            KeyCode::Char('a') if !event.rules.is_empty() => cx.push(judge(&event.id, "attack")),
            KeyCode::Char('e') if !event.rules.is_empty() => let_through(cx, event),
            KeyCode::Char('i') if !event.rules.is_empty() => cx.push(AdviceView::new(&event.id)),
            KeyCode::Char('b') => block(cx, event),
            KeyCode::Char('n') => match &event.incident {
                Some(id) => cx.push(IncidentView::new(id)),
                None => cx.say(Tone::Attention, "This event belongs to no incident."),
            },
            KeyCode::Char('c') => match &detail.request {
                Some(request) => {
                    let command = curl(request);
                    let reader = Reader::new("curl command", lines(&command));
                    cx.push(reader.window().copies(command));
                }
                None => cx.say(Tone::Attention, "What was sent was not recorded."),
            },
            KeyCode::Enter if self.tab == RULES => {
                let reason = self.rules.of(&detail.reasons);
                let known = reason.filter(|reason| reason.name.is_some());
                match known {
                    Some(reason) => cx.push(RuleView::new(&reason.rule)),
                    None => cx.say(
                        Tone::Muted,
                        "This is a built-in check, not a rule that can be opened.",
                    ),
                }
            }
            KeyCode::Enter if self.tab == HISTORY => {
                let events = self.history.value.as_deref().unwrap_or_default();
                match self.list.of(events) {
                    Some(other) if other.id != event.id => cx.push(Self::new(&other.id)),
                    _ => return false,
                }
            }
            _ if self.tab == RULES => return self.rules.key(key),
            _ if self.tab == HISTORY => return self.list.key(key),
            _ => return self.text.key(key),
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
        frame.render_widget(tab_line(theme, &TABS, self.tab, tabs.width), tabs);
        let Some(detail) = &self.detail.value else {
            let line = self.detail.missing(theme).unwrap_or_default();
            frame.render_widget(line, content);
            return;
        };
        match self.tab {
            RULES => {
                let columns = [
                    ("WHAT WAS FOUND", Constraint::Fill(3)),
                    ("WHERE", Constraint::Fill(3)),
                    ("RULE", Constraint::Fill(2)),
                ];
                let rows = detail.reasons.iter().map(|reason| {
                    vec![
                        span(self.titles.of(&reason.rule)),
                        span(place(&reason.location)),
                        span(reason.rule.clone()),
                    ]
                });
                let empty = "No rule matched.";
                self.rules
                    .draw(frame, content, theme, &columns, rows.collect(), empty);
            }
            HISTORY => match &self.history.value {
                Some(events) => EventTable {
                    titles: &self.titles,
                    events,
                    empty: "Nothing else from this visitor.",
                }
                .draw(&mut self.list, frame, content, theme),
                None => {
                    let line = self.history.missing(theme).unwrap_or_default();
                    frame.render_widget(line, content);
                }
            },
            _ => self.text.draw(frame, content, theme),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shell_cannot_misread_what_visitors_sent() {
        assert_eq!(quote("a b"), "'a b'");
        assert_eq!(quote("'; rm -rf / #"), r"''\''; rm -rf / #'");
        // Would end a paste, and press Enter.
        assert_eq!(quote("\u{1b}[201~'\\\n"), r"$'\x1b[201~\'\\\x0a'");
        assert_eq!(quote("\u{202e}"), r"$'\xe2\x80\xae'");
    }

    #[test]
    fn repeats_the_request() {
        let request = RecordedRequest {
            method: "POST".into(),
            target: "/a/../b?x=[1]".into(),
            headers: vec![
                ("Host".into(), "shop.test".into()),
                ("content-length".into(), "3".into()),
                ("accept".into(), "*/*".into()),
            ],
            body: Some("a=1".into()),
        };
        let wanted = "curl -g --path-as-is -X 'POST' \\\n  -H 'accept: */*' \\\n  \
                      --data-raw 'a=1' \\\n  --url 'https://shop.test/a/../b?x=[1]'";
        assert_eq!(curl(&request), wanted);
    }
}
