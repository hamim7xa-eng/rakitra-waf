// SPDX-License-Identifier: AGPL-3.0-only
//! Signed updates (W38).

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::{Client, ClientError, Updates};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::Line;

use crate::form::{Form, FormWindow};
use crate::review::Review;
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, Screen, Slot, Text, clean, pair, verdict};

#[derive(Default)]
pub struct Update {
    found: Slot<Updates>,
}

/// Sends a package file from the computer the TUI runs on.
fn upload_form() -> FormWindow {
    let form = Form::default().text(
        "File",
        "The .rkpkg file on this computer. For servers without internet.",
        "",
    );
    FormWindow::new("Install from a file", form, |form, cx| {
        let path = form.needs("File")?;
        let about = format!(
            "The signature of {path} is checked. It is installed when the service restarts."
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

    fn about(&self) -> &'static str {
        "New versions repair mistakes and recognize new attacks. Only versions with a valid \
         signature can be installed, and nothing installs itself."
    }

    fn keys(&self) -> Keys {
        let mut keys = vec![("c", "look for updates"), ("u", "install from a file")];
        if let Some(found) = &self.found.value {
            if found.pending.is_some() {
                keys.insert(0, ("x", "cancel update"));
            } else if found.available.is_some() {
                keys.insert(0, ("d", "prepare it"));
            }
        }
        keys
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
                let about =
                    "Asks the source of the releases for the newest version. Nothing is installed.";
                cx.push(Review::act("Look for updates", "", about, async |client| {
                    client.check_update().await
                }));
            }
            KeyCode::Char('d') if found.available.is_some() => {
                let about = "The new version is downloaded and its signature checked. It is installed when \
                             the service restarts.";
                cx.push(Review::act(
                    "Prepare the update",
                    "",
                    about,
                    async |client| client.download_update().await,
                ));
            }
            KeyCode::Char('u') => cx.push(upload_form()),
            KeyCode::Char('x') if found.pending.is_some() => {
                let about = "The version that runs now stays in use.";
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
        let running = format!("You run version {}", found.version);
        let mut lines = match (&found.pending, found.trusted, &found.source) {
            (Some(next), ..) => verdict(
                theme,
                Tone::Attention,
                format!("Restart the service to install version {}", next.version),
                format!("Until then, version {} keeps running.", found.version),
            ),
            (None, false, _) => verdict(
                theme,
                Tone::Note,
                running,
                "This program was built without a key to check releases, so it cannot update \
                 itself. Install a new version the way you installed this one.",
            ),
            (None, true, Some(_)) => verdict(
                theme,
                Tone::Good,
                running,
                "Press c to look for a newer one.",
            ),
            (None, true, None) => verdict(
                theme,
                Tone::Note,
                running,
                "To look for updates here, add the address of the releases as `update.url` to the \
                 configuration file. Or press u to install from a file.",
            ),
        };
        lines.extend([
            Line::default(),
            pair(theme, "Built for", found.target.clone()),
            pair(
                theme,
                "Updates from",
                found.source.as_deref().unwrap_or("not set").to_owned(),
            ),
        ]);
        for (label, info) in [
            ("is available", &found.available),
            ("is prepared", &found.pending),
        ] {
            let Some(info) = info else { continue };
            let title = format!("Version {} {label}", clean(&info.version));
            lines.extend([Line::default(), theme.span(title, Tone::Brand).into()]);
            let notes = info.notes.lines();
            lines.extend(notes.map(|note| theme.span(clean(note), Tone::Muted).into()));
        }
        Text::new(lines).draw(frame, area, theme);
    }
}
