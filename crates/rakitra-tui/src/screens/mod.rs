// SPDX-License-Identifier: AGPL-3.0-only
//! The screens T01 to T11 of the wireframe, for what exists already.

pub mod access;
pub mod accounts;
pub mod app;
pub mod apps;
pub mod audit;
pub mod backup;
pub mod data;
pub mod event;
pub mod events;
pub mod exceptions;
pub mod history;
pub mod home;
pub mod integrations;
mod packages;
pub mod replay;
pub mod rules;
pub mod scale;
pub mod server;
pub mod settings;
pub mod statistics;
pub mod update;
pub mod wizard;

use std::io::Write;
use std::path::Path;

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::{AuditQuery, ClientError, Done, EventQuery, civil_date};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};

use crate::form::{Form, FormWindow};
use crate::review::Review;
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, Reader, Screen};

/// In the order of the keys `1` to `7`.
pub const SECTIONS: [&str; 7] = [
    "Home",
    "Applications",
    "Activity",
    "Protection",
    "API",
    "Server",
    "Settings",
];
/// Places to go to: a main screen and its tab.
pub const FALSE_POSITIVES: (usize, usize) = (2, 1);
pub const EXCEPTIONS: (usize, usize) = (2, 2);
pub const STATISTICS: (usize, usize) = (2, 3);
pub const ACCESS: (usize, usize) = (3, 1);
pub const READINESS: (usize, usize) = (3, 2);
pub const REPLAY: (usize, usize) = (3, 3);
pub const DOCTOR: (usize, usize) = (5, 1);
pub const METRICS: (usize, usize) = (5, 2);

/// `(value, label)`
pub const PERIODS: [(&str, &str); 4] = [
    ("1", "1 hour"),
    ("24", "24 hours"),
    ("168", "7 days"),
    ("720", "30 days"),
];
pub const MODES: [(&str, &str); 3] = [
    ("detect", "Detect: record only"),
    ("block", "Protect: block"),
    ("off", "Off"),
];

pub fn section(index: usize, tab: usize) -> Box<dyn Screen> {
    match index {
        0 => Box::new(home::Home::default()),
        1 => Box::new(apps::Apps::default()),
        2 => Tabs::boxed(
            "Activity",
            tab,
            vec![
                ("Events", Box::new(events::Events::default())),
                (
                    "False positives",
                    Box::new(exceptions::FalsePositives::default()),
                ),
                ("Exceptions", Box::new(exceptions::Exceptions::default())),
                ("Statistics", Box::new(statistics::Numbers::default())),
            ],
        ),
        3 => Tabs::boxed(
            "Protection",
            tab,
            vec![
                ("Rules", Box::new(rules::Rules::default())),
                ("IP/Regions", Box::new(access::Access::default())),
                ("Readiness", Box::new(rules::Ready::default())),
                ("Replay", Box::new(replay::Setup::default())),
            ],
        ),
        4 => Box::new(Reader::new(
            "API",
            vec![
                "OpenAPI, GraphQL, gRPC, and WebSocket schemas are set per application:".into(),
                "open Applications, pick one, then its settings.".into(),
            ],
        )),
        5 => Tabs::boxed(
            "Server",
            tab,
            vec![
                ("Node", Box::new(server::Node::default())),
                ("Doctor", Box::new(server::Doctor::default())),
                ("Metrics", Box::new(integrations::Metrics::default())),
                ("Cluster", Box::new(scale::Cluster::default())),
                ("AI suggestions", Box::new(scale::Suggested::default())),
            ],
        ),
        _ => Box::new(settings::Settings::default()),
    }
}

/// Screens next to each other.
struct Tabs {
    title: &'static str,
    tabs: Vec<(&'static str, Box<dyn Screen>)>,
    current: usize,
}

impl Tabs {
    fn boxed(
        title: &'static str,
        current: usize,
        tabs: Vec<(&'static str, Box<dyn Screen>)>,
    ) -> Box<dyn Screen> {
        Box::new(Self {
            title,
            current: current.min(tabs.len() - 1),
            tabs,
        })
    }

    fn screen(&self) -> &dyn Screen {
        &*self.tabs[self.current].1
    }

    fn screen_mut(&mut self) -> &mut dyn Screen {
        &mut *self.tabs[self.current].1
    }
}

impl Screen for Tabs {
    fn title(&self) -> String {
        self.title.into()
    }

    fn keys(&self) -> Keys {
        let mut keys = self.screen().keys();
        if !self.typing() {
            keys.push(("Tab", "switch tab"));
        }
        keys
    }

    fn typing(&self) -> bool {
        self.screen().typing()
    }

    fn load(&mut self, cx: &mut Cx) {
        self.screen_mut().load(cx);
    }

    fn tick(&mut self, cx: &mut Cx) {
        self.screen_mut().tick(cx);
    }

    fn poll(&mut self, cx: &mut Cx) {
        self.screen_mut().poll(cx);
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        let count = self.tabs.len();
        if !self.typing() {
            let next = match key.code {
                KeyCode::Tab => self.current + 1,
                KeyCode::BackTab => self.current + count - 1,
                _ => self.current,
            };
            if next != self.current {
                self.current = next % count;
                self.load(cx);
                return true;
            }
        }
        self.screen_mut().key(key, cx)
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let [line, rest] =
            Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(area);
        let names = self.tabs.iter().map(|(name, _)| *name);
        frame.render_widget(tab_line(theme, names, self.current), line);
        self.screen_mut().draw(frame, rest, theme);
    }
}

/// `[Rules]  IP/Regions  Replay`
fn tab_line<'a>(
    theme: Theme,
    names: impl Iterator<Item = &'a str>,
    current: usize,
) -> Line<'static> {
    let mut spans = Vec::new();
    for (index, name) in names.enumerate() {
        let span = if index == current {
            Span::styled(format!("[{name}]"), theme.heading())
        } else {
            theme.span(format!(" {name} "), Tone::Muted)
        };
        spans.extend([span, Span::raw(" ")]);
    }
    spans.into()
}

/// `02:14:09`, in UTC.
fn clock(time: i64) -> String {
    let seconds = time.div_euclid(1000).rem_euclid(24 * 60 * 60);
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

/// `27/12 02:14`, in UTC.
fn moment(time: i64) -> String {
    let (_, month, day) = civil_date(time);
    format!("{day:02}/{month:02} {}", &clock(time)[..5])
}

/// `4 h`
fn duration(seconds: u64) -> String {
    let minutes = seconds / 60;
    match minutes {
        0 => "less than 1 minute".into(),
        1..60 => format!("{minutes} min"),
        60..1440 => format!("{} h", minutes / 60),
        _ => format!("{} d", minutes / 1440),
    }
}

/// What the rules look for, called the same as on the panel.
fn category(name: &str) -> &str {
    match name {
        "command_injection" => "Command injection",
        "crlf" => "CRLF injection",
        "data_leak" => "Data leak",
        "error_leak" => "Error leak",
        "ldap_injection" => "LDAP injection",
        "malformed_body" => "Broken body",
        "path_traversal" => "Path traversal",
        "sql_injection" => "SQL injection",
        "ssrf" => "SSRF",
        "upload" => "Upload",
        "webshell" => "Webshell",
        "xpath_injection" => "XPath injection",
        "xss" => "XSS",
        "xxe" => "XXE",
        "access" => "IPs and regions",
        "limit" => "Size limits",
        "rate" => "Rate limits",
        "login" => "Login protection",
        "bot" => "Bot",
        "custom" => "Custom rules",
        "removed" => "Deleted rules",
        _ => name,
    }
}

/// `(value, label)` of all categories.
fn categories() -> Vec<(&'static str, &'static str)> {
    const NAMES: [&str; 21] = [
        "command_injection",
        "crlf",
        "data_leak",
        "error_leak",
        "ldap_injection",
        "malformed_body",
        "path_traversal",
        "sql_injection",
        "ssrf",
        "upload",
        "webshell",
        "xpath_injection",
        "xss",
        "xxe",
        "access",
        "limit",
        "rate",
        "login",
        "bot",
        "custom",
        "removed",
    ];
    let mut all = vec![("", "All")];
    all.extend(NAMES.map(|name| (name, category(name))));
    all
}

/// Choices of an application, with one for all of them.
fn app_options(apps: &[String], all: &str) -> Vec<(String, String)> {
    let mut options = vec![(String::new(), all.to_owned())];
    options.extend(apps.iter().map(|name| (name.clone(), name.clone())));
    options
}

/// Asks for a file name, and writes a new file that only this person can read.
fn export(cx: &mut Cx, name: &str, content: String) {
    let form = Form::default().text(
        "File",
        "A new file on this server that does not exist yet.",
        name,
    );
    let window = FormWindow::new("Export", form, move |form, cx| {
        let path = form.needs("File")?;
        crate::create(Path::new(&path), content.as_bytes())
            .map_err(|error| format!("{error:#}"))?;
        cx.close();
        cx.say(Tone::Good, format!("✓ Written to {path}"));
        Ok(())
    });
    cx.push(window);
}

/// What can be exported as a whole.
#[derive(Clone)]
enum Everything {
    Events(EventQuery),
    Audit(AuditQuery),
}

/// Asks for a file name, and then writes all that matches to a new file that only this person can
/// read, not only what is on the screen.
fn export_all(cx: &mut Cx, name: &str, what: Everything) {
    let form = Form::default().text(
        "File",
        "A new file on this server that does not exist yet.",
        name,
    );
    let window = FormWindow::new("Export", form, move |form, cx| {
        let path = form.needs("File")?;
        let what = what.clone();
        let about = format!("Everything matching the filter is written to {path}.");
        cx.push(Review::act("Export", "", about, async move |client| {
            let file = Path::new(&path);
            let mut out = crate::new_file(file).map_err(ClientError::Write)?;
            let take = |bytes: &[u8]| out.write_all(bytes);
            let written = match &what {
                Everything::Events(query) => client.export_events(query, take).await,
                Everything::Audit(query) => client.export_audit(query, take).await,
            };
            match written {
                Ok(count) => Ok(Done {
                    message: format!("✓ Rows written: {count}, to {path}"),
                }),
                // Half of it would look like all of it.
                Err(error) => {
                    let _ = std::fs::remove_file(file);
                    Err(error)
                }
            }
        }));
        Ok(())
    });
    cx.push(window);
}

fn read(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("cannot read {path}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_times() {
        assert_eq!(clock(1_798_337_649_000), "02:14:09");
        assert_eq!(moment(1_798_337_649_000), "27/12 02:14");
        assert_eq!(duration(59), "less than 1 minute");
        assert_eq!(duration(7300), "2 h");
        assert_eq!(duration(200_000), "2 d");
    }
}
