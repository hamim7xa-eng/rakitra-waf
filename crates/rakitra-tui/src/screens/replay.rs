// SPDX-License-Identifier: AGPL-3.0-only
//! T07: tries something on recorded requests (EZ-03).

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::text::hours;
use rakitra_client::{Change, Client, Replay, ReplayProgress, ReplayRequest};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;

use super::{app_options, read};
use crate::form::{Answer, FORM_KEYS, Form};
use crate::review::{Review, Step, replay_text};
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, Screen, Slot, Text, bar, clean, lines, number};

/// Chooses what to try.
#[derive(Default)]
pub struct Setup {
    apps: Slot<Vec<String>>,
    form: Option<Form>,
    /// Whether keys go to the form.
    filling: bool,
    error: String,
}

impl Setup {
    fn start(form: &Form, cx: &mut Cx) -> Result<(), String> {
        let request = ReplayRequest {
            app: form.some("Application"),
            since_hours: Some(hours(form.get("Period"))?),
            ..ReplayRequest::default()
        };
        match form.get("What to test") {
            "enforce" => {
                let request = ReplayRequest {
                    enforce: true,
                    ..request
                };
                cx.push(Run::new("If everything blocked", request, None));
            }
            "file" => {
                let yaml = read(&form.needs("File")?)?;
                cx.push(draft(yaml, request));
            }
            _ => cx.push(Editing {
                request,
                yaml: Slot::default(),
            }),
        }
        Ok(())
    }
}

fn draft(yaml: String, request: ReplayRequest) -> Run {
    let request = ReplayRequest {
        yaml: Some(yaml.clone()),
        ..request
    };
    Run::new("Draft configuration", request, Some(yaml))
}

impl Screen for Setup {
    fn title(&self) -> String {
        "Replay".into()
    }

    fn keys(&self) -> Keys {
        if !self.filling {
            return vec![("Enter", "fill in")];
        }
        let mut keys = FORM_KEYS.to_vec();
        keys.push(("Esc", "done editing"));
        keys
    }

    fn typing(&self) -> bool {
        self.filling
    }

    fn load(&mut self, cx: &mut Cx) {
        self.apps.load(cx, async |client| {
            let apps = client.apps().await?;
            Ok(apps.into_iter().map(|app| app.name).collect())
        });
    }

    fn poll(&mut self, _cx: &mut Cx) {
        if self.apps.poll() && self.form.is_none() {
            let apps = self.apps.value.as_deref().unwrap_or_default();
            let sources = [
                ("enforce", "Active configuration, everything blocking"),
                ("editor", "Active configuration, edited first in $EDITOR"),
                ("file", "Draft from a file"),
            ];
            let form = Form::default()
                .choice(
                    "What to test",
                    "Recorded requests are checked again. Nothing is sent anywhere.",
                    sources,
                    "",
                )
                .text("File", "Only for a draft from a file.", "")
                .choice("Application", "", app_options(apps, "All"), "")
                .text("Range", "E.g. 24h or 7d.", "24h");
            self.form = Some(form);
        }
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        let Some(form) = &mut self.form else {
            return false;
        };
        if !self.filling {
            self.filling = matches!(key.code, KeyCode::Enter | KeyCode::Down | KeyCode::Up);
            return self.filling;
        }
        match form.key(key) {
            Answer::Submit => self.error = Self::start(form, cx).err().unwrap_or_default(),
            Answer::Cancel => self.filling = false,
            Answer::None => {}
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let [_, fields, error] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(7),
            Constraint::Fill(1),
        ])
        .areas(area);
        match &self.form {
            Some(form) => form.draw(frame, fields, theme),
            None => {
                let line = self.apps.missing(theme).unwrap_or_default();
                frame.render_widget(line, fields);
            }
        }
        if !self.error.is_empty() {
            let line = theme.span(format!("✕ {}", clean(&self.error)), Tone::Bad);
            Text::new(vec![line.into()]).draw(frame, error, theme);
        }
    }
}

/// The active configuration, on its way to the editor.
struct Editing {
    request: ReplayRequest,
    yaml: Slot<String>,
}

/// The text of the active configuration.
pub async fn active(client: Client<'_>) -> Result<String, rakitra_client::ClientError> {
    match client.versions().await?.first() {
        Some(newest) => Ok(client.version(newest.id).await?.yaml),
        None => Ok(String::new()),
    }
}

impl Screen for Editing {
    fn title(&self) -> String {
        "Opening editor".into()
    }

    fn keys(&self) -> Keys {
        vec![("Esc", "cancel")]
    }

    fn overlay(&self) -> bool {
        true
    }

    fn load(&mut self, cx: &mut Cx) {
        self.yaml.load(cx, active);
    }

    fn poll(&mut self, cx: &mut Cx) {
        if self.yaml.poll()
            && let Some(yaml) = self.yaml.value.take()
        {
            let request = self.request.clone();
            cx.close();
            cx.edit(".yaml", yaml, move |text, cx| {
                cx.push(draft(text.into(), request.clone()));
                Ok(())
            });
        }
    }

    fn key(&mut self, _key: KeyEvent, _cx: &mut Cx) -> bool {
        false
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let line = self.yaml.missing(theme).unwrap_or_default();
        crate::ui::Reader::new(self.title(), vec![line])
            .window()
            .draw(frame, area, theme);
    }
}

/// A replay with its progress and result.
pub struct Run {
    title: String,
    request: ReplayRequest,
    /// Can be put to use afterwards.
    yaml: Option<String>,
    answer: Slot<Replay>,
    progress: Slot<ReplayProgress>,
    text: Text,
}

impl Run {
    pub fn new(title: impl Into<String>, mut request: ReplayRequest, yaml: Option<String>) -> Self {
        let mut random = [0; 8];
        // Without an id there is only no progress.
        if getrandom::fill(&mut random).is_ok() {
            request.id = Some(random.iter().map(|byte| format!("{byte:02x}")).collect());
        }
        Self {
            title: title.into(),
            request,
            yaml,
            answer: Slot::default(),
            progress: Slot::default(),
            text: Text::default(),
        }
    }
}

impl Screen for Run {
    fn title(&self) -> String {
        format!("Replay: {}", self.title)
    }

    fn keys(&self) -> Keys {
        let mut keys = vec![("↑↓", "scroll")];
        if self.yaml.is_some() && self.answer.value.is_some() {
            keys.push(("a", "enable draft"));
        }
        keys.push((
            "Esc",
            if self.answer.is_running() {
                "cancel"
            } else {
                "back"
            },
        ));
        keys
    }

    fn load(&mut self, cx: &mut Cx) {
        // Not again after other changes.
        if self.answer.value.is_none() && !self.answer.is_running() {
            let request = self.request.clone();
            self.answer
                .load(cx, async move |client| client.replay(&request).await);
        }
    }

    fn tick(&mut self, cx: &mut Cx) {
        if self.answer.is_running()
            && !self.progress.is_running()
            && let Some(id) = self.request.id.clone()
        {
            self.progress
                .load(cx, async move |client| client.replay_progress(&id).await);
        }
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.progress.poll();
        if self.answer.poll()
            && let Some(replay) = &self.answer.value
        {
            self.text = Text::new(lines(&replay_text(replay)));
        }
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        match (key.code, &self.yaml) {
            (KeyCode::Char('a'), Some(yaml)) if self.answer.value.is_some() => {
                cx.push(apply(yaml.clone(), "From replay"));
                true
            }
            _ => self.text.key(key),
        }
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        if self.answer.value.is_some() {
            self.text.draw(frame, area, theme);
            return;
        }
        let mut lines = vec![self.answer.missing(theme).unwrap_or_default()];
        if let Some(progress) = &self.progress.value
            && progress.total > 0
            && self.answer.is_running()
        {
            let text = format!(
                "{} of {} recordings",
                number(progress.examined),
                number(progress.total)
            );
            lines = vec![Line::from(text)];
            let line = bar(progress.examined, progress.total, area.width);
            lines.push(theme.span(line, Tone::Brand).into());
        }
        Text::new(lines).draw(frame, area, theme);
    }
}

/// Shows and applies another configuration as a whole.
pub fn apply(yaml: String, note: &str) -> Review {
    let note = note.to_owned();
    Review::new(
        "Apply configuration",
        "apply",
        async move |client, step: Step| {
            let change = Change {
                yaml: yaml.clone(),
                note: note.clone(),
                dry_run: step.dry_run,
                accept_loosening: step.accept_loosening,
            };
            client.apply(&change).await
        },
    )
}
