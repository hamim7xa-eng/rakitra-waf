// SPDX-License-Identifier: AGPL-3.0-only
//! Signed updates (W38).

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::{Client, ClientError, Updates};
use ratatui::Frame;
use ratatui::layout::Rect;

use crate::form::{Form, FormWindow};
use crate::review::Review;
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, Screen, Slot, Text, clean, pair};

#[derive(Default)]
pub struct Update {
    found: Slot<Updates>,
}

/// Sends a package file from the computer the TUI runs on.
fn upload_form() -> FormWindow {
    let form = Form::default().text("File", "An .rkpkg package on this computer.", "");
    FormWindow::new("Upload package", form, |form, cx| {
        let path = form.needs("File")?;
        let about = format!(
            "The signature of {path} is checked, then it is installed when the service starts."
        );
        cx.push(Review::act(
            "Prepare update",
            "",
            about,
            async move |client: Client<'_>| {
                let package = std::fs::read(&path).map_err(ClientError::Write)?;
                client.upload_update(package).await
            },
        ));
        Ok(())
    })
}

impl Screen for Update {
    fn title(&self) -> String {
        "Updates".into()
    }

    fn keys(&self) -> Keys {
        vec![
            ("c", "check"),
            ("d", "download"),
            ("u", "upload"),
            ("x", "cancel"),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.found.load(cx, async |client| client.updates().await);
    }

    fn tick(&mut self, cx: &mut Cx) {
        if !self.found.is_running() {
            self.load(cx);
        }
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.found.poll();
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        let Some(found) = &self.found.value else {
            return false;
        };
        match key.code {
            KeyCode::Char('c') => {
                let about = "Asks the release source for the latest version.";
                cx.push(Review::act(
                    "Check for updates",
                    "",
                    about,
                    async |client| client.check_update().await,
                ));
            }
            KeyCode::Char('d') if found.available.is_some() => {
                let about = "The package is downloaded, its signature checked, then installed when the \
                             service starts.";
                cx.push(Review::act("Download update", "", about, async |client| {
                    client.download_update().await
                }));
            }
            KeyCode::Char('u') => cx.push(upload_form()),
            KeyCode::Char('x') if found.pending.is_some() => {
                let about = "The running version stays in use.";
                cx.push(Review::act("Cancel update", "", about, async |client| {
                    client.cancel_update().await
                }));
            }
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let Some(found) = &self.found.value else {
            let line = self.found.missing(theme).unwrap_or_default();
            frame.render_widget(line, area);
            return;
        };
        let source = found.source.as_deref().unwrap_or("not set (update.url)");
        let mut lines = vec![
            Default::default(),
            pair(
                theme,
                "Running",
                format!("{} {}", found.version, found.target),
            ),
            pair(theme, "Release source", clean(source)),
        ];
        for (label, info) in [("Available", &found.available), ("Waiting", &found.pending)] {
            if let Some(info) = info {
                lines.push(pair(theme, label, clean(&info.version)));
                for note in info.notes.lines() {
                    lines.push(theme.span(clean(note), Tone::Muted).into());
                }
            }
        }
        if found.pending.is_some() {
            let text = "Restart the service to install it.";
            lines.push(theme.span(text, Tone::Attention).into());
        }
        if !found.trusted {
            let text =
                "This program was built without a release key, so it does not install updates.";
            lines.push(theme.span(text, Tone::Bad).into());
        }
        Text::new(lines).draw(frame, area, theme);
    }
}
