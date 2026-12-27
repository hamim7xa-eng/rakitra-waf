// SPDX-License-Identifier: AGPL-3.0-only
//! Logging in to a server on another computer (T00). Also when the session ended meanwhile.

use crossterm::event::KeyEvent;
use rakitra_client::{Credential, Remote, Servers, Target, Verification};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::Line;

use crate::form::{Answer, Form};
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Effect, Keys, Screen, Slot, clean, window, wrap};

const EMAIL: &str = "Email";
const PASSWORD: &str = "Password";
const CODE: &str = "MFA code";

pub struct Login {
    /// Without a credential.
    remote: Remote,
    form: Form,
    error: String,
    session: Slot<String>,
}

impl Login {
    pub fn new(mut remote: Remote) -> Self {
        remote.credential = Credential::None;
        Self {
            remote,
            form: Self::form(""),
            error: String::new(),
            session: Slot::default(),
        }
    }

    fn form(email: &str) -> Form {
        Form::default()
            .text(EMAIL, "", email)
            .secret(PASSWORD, "")
            .secret(
                CODE,
                "6 digits from your authenticator app, or a recovery code.",
            )
    }

    fn submit(&mut self, cx: &Cx) -> Result<(), String> {
        if self.session.is_running() {
            return Ok(());
        }
        let login = rakitra_client::Login {
            email: self.form.needs(EMAIL)?,
            password: self.form.needs(PASSWORD)?,
        };
        let code = self.form.needs(CODE)?;
        self.session.error = None;
        self.session.load(cx, async move |client| {
            let ticket = client.login(&login).await?.ticket;
            client.verify(&Verification { ticket, code }).await
        });
        Ok(())
    }
}

impl Screen for Login {
    fn title(&self) -> String {
        "Sign in".into()
    }

    fn keys(&self) -> Keys {
        vec![
            ("Enter", "sign in"),
            ("↑↓", "move between fields"),
            ("Ctrl+S", "switch server"),
            ("Ctrl+C", "quit"),
        ]
    }

    fn overlay(&self) -> bool {
        true
    }

    fn typing(&self) -> bool {
        true
    }

    fn is_login(&self) -> bool {
        true
    }

    fn poll(&mut self, cx: &mut Cx) {
        if !self.session.poll() {
            return;
        }
        if let Some(error) = &self.session.error {
            self.error.clone_from(error);
            return;
        }
        let Some(session) = self.session.value.take() else {
            return;
        };
        let stored = Servers::open().and_then(|servers| {
            servers.change(&self.remote.url, |known| {
                known.session = Some(session.clone());
            })
        });
        match stored {
            Ok(()) => cx.say(Tone::Good, format!("✓ Signed in to {}.", self.remote.url)),
            Err(error) => cx.say(
                Tone::Attention,
                format!("The session was not saved for next time: {error}"),
            ),
        }
        let mut remote = self.remote.clone();
        remote.credential = Credential::Session(session);
        cx.effects
            .push(Effect::LoggedIn(Target::Remote(Box::new(remote))));
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if matches!(self.form.key(key), Answer::Submit) {
            self.error = self.submit(cx).err().unwrap_or_default();
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let width = area.width.min(64);
        let mut lines = vec![Line::from(clean(&format!("Server  {}", self.remote.url)))];
        lines.push(Line::default());
        let below: Line = if self.session.is_running() {
            theme.span("… Checking", Tone::Muted).into()
        } else if self.error.is_empty() {
            Line::default()
        } else {
            let text = format!("✕ {}", clean(&self.error));
            theme.span(text, Tone::Bad).into()
        };
        let top = wrap(&lines, width - 4);
        let below = wrap(&[below], width - 4);
        let (above, under) = (top.len() as u16, below.len() as u16);
        let height = self.form.height() + above + under + 2;
        let inside = window(frame, area, theme, "Sign in", (width, height));
        for (line, row) in top.iter().zip(inside.rows()) {
            frame.render_widget(line, row);
        }
        let last = usize::from(inside.height.saturating_sub(under));
        for (line, row) in below.iter().zip(inside.rows().skip(last)) {
            frame.render_widget(line, row);
        }
        let fields = Rect {
            y: inside.y + above.min(inside.height),
            height: inside.height.saturating_sub(above + under),
            ..inside
        };
        self.form.draw(frame, fields, theme);
    }
}
