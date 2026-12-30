// SPDX-License-Identifier: AGPL-3.0-only
//! T09: ways around the protection.

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::Finding;
use ratatui::Frame;
use ratatui::layout::{Constraint, Rect};
use ratatui::text::Line;

use super::advice::AdviceView;
use super::app::AppView;
use crate::review::{Outcome, Review};
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, List, Reader, Screen, Slot, above, clean, lines, span, verdict};
use crate::words::{Problem, count, problems, urgency};

/// Reads the configuration file again, for changes made outside of the program.
pub fn reload() -> Review {
    let about = "Do this after someone changed the file outside of this program. No connection is \
                 dropped. If the file has a mistake, the old settings stay in use.";
    Review::act(
        "Load the configuration file again",
        "",
        about,
        async |client| {
            let done = client.reload().await?;
            Ok(Outcome {
                message: match done.warnings.first() {
                    None => format!("Reloaded. Applications: {}.", done.apps),
                    Some(warning) => format!("Reloaded with a warning: {warning}"),
                },
                ..Outcome::default()
            })
        },
    )
}

/// Ways around the protection (EZ-01).
#[derive(Default)]
pub struct Doctor {
    findings: Slot<Vec<Finding>>,
    problems: Vec<Problem>,
    list: List,
}

fn describe(theme: Theme, problem: &Problem) -> Vec<Line<'static>> {
    let (text, tone) = urgency(&problem.level);
    let mut all = vec![theme.span(text, tone).into()];
    let parts = [
        ("Why it matters", &problem.impact),
        ("What to do", &problem.fix),
    ];
    for (name, text) in parts.into_iter().filter(|(_, text)| !text.is_empty()) {
        all.extend([Line::default(), theme.span(name, Tone::Muted).into()]);
        all.extend(lines(text));
    }
    all.push(Line::default());
    all.push(theme.span("What was seen", Tone::Muted).into());
    for (app, evidence) in &problem.places {
        let app = app.as_deref().unwrap_or("this server");
        all.push(clean(&format!("{app}: {evidence}")).into());
    }
    all
}

impl Doctor {
    fn verdict(&self, theme: Theme) -> Vec<Line<'static>> {
        let number = |level: &str| {
            let found = self.problems.iter().filter(|item| item.level == level);
            found.count() as u64
        };
        let things = |some: u64| count(some, "thing", "things");
        match (number("critical"), number("medium")) {
            (0, 0) => verdict(
                theme,
                Tone::Good,
                "Everything looks good",
                "No way around the protection was found.",
            ),
            (0, some) => verdict(
                theme,
                Tone::Attention,
                format!("{} to improve", things(some)),
                "Your applications are protected, but it can be better. Press Enter to see how.",
            ),
            (some, _) => verdict(
                theme,
                Tone::Bad,
                format!("{} to fix now", things(some)),
                "Attackers may get around the protection. Press Enter to see what to do.",
            ),
        }
    }
}

impl Screen for Doctor {
    fn title(&self) -> String {
        "Security check".into()
    }

    fn about(&self) -> &'static str {
        "Is there a way around the protection? This check looks at your settings and tries a few \
         connections. It changes nothing."
    }

    fn keys(&self) -> Keys {
        vec![
            ("Enter", "what to do"),
            ("a", "open application"),
            ("i", "what first?"),
            ("R", "check again"),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.findings.load(cx, async |client| client.doctor().await);
    }

    fn poll(&mut self, _cx: &mut Cx) {
        if self.findings.poll() {
            let found = self.findings.value.as_deref().unwrap_or_default();
            self.problems = problems(found);
        }
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        if key.code == KeyCode::Char('R') {
            self.findings.value = None;
            self.load(cx);
            return true;
        }
        if key.code == KeyCode::Char('i') {
            cx.push(AdviceView::next());
            return true;
        }
        let Some(problem) = self.list.of(&self.problems) else {
            return false;
        };
        match key.code {
            KeyCode::Enter => {
                let text = describe(cx.theme, problem);
                cx.push(Reader::new(&*problem.title, text).window());
            }
            KeyCode::Char('a') => {
                let app = problem.places.iter().find_map(|(app, _)| app.as_deref());
                match app {
                    Some(app) => cx.push(AppView::new(app)),
                    None => cx.say(Tone::Muted, "This is about the whole server."),
                }
            }
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        if let Some(line) = self.findings.missing(theme) {
            frame.render_widget(line, area);
            return;
        }
        let area = above(frame, area, theme, self.verdict(theme));
        let columns = [
            ("HOW URGENT", Constraint::Length(15)),
            ("WHAT", Constraint::Fill(4)),
            ("WHERE", Constraint::Fill(1)),
        ];
        let rows = self.problems.iter().map(|problem| {
            let (text, tone) = urgency(&problem.level);
            let place = match problem.places.as_slice() {
                [(app, _)] => app.clone().unwrap_or_else(|| "server".into()),
                places => format!("{} places", places.len()),
            };
            vec![
                theme.span(text, tone),
                span(problem.title.clone()),
                span(place),
            ]
        });
        self.list.draw(
            frame,
            area,
            theme,
            &columns,
            rows.collect(),
            "Nothing found.",
        );
    }
}
