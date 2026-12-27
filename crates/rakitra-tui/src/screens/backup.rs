// SPDX-License-Identifier: AGPL-3.0-only
//! Backups, their schedule, and restoring one (W38).

use std::io::Write;
use std::path::Path;

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::text::date;
use rakitra_client::{
    BackupFile, BackupSettingsChange, Backups, ClientError, Done, PendingRestore,
};
use rakitra_rules::BackupSchedule;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};

use crate::form::{Form, FormWindow};
use crate::review::{Review, Step};
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, List, Screen, Slot, Text, clean, pair, span};

#[derive(Default)]
pub struct Backup {
    found: Slot<Backups>,
    list: List,
}

fn schedule_name(schedule: BackupSchedule) -> &'static str {
    match schedule {
        BackupSchedule::Off => "off",
        BackupSchedule::Daily => "daily",
        BackupSchedule::Weekly => "weekly",
    }
}

fn settings_form(now: &Backups) -> FormWindow {
    let choices = [("off", "Off"), ("daily", "Daily"), ("weekly", "Weekly")];
    let form = Form::default()
        .choice(
            "Schedule",
            "Automatic backup.",
            choices,
            schedule_name(now.schedule),
        )
        .text(
            "Keep",
            "How many automatic backups to keep. Manual ones are not deleted.",
            &now.keep.to_string(),
        )
        .secret(
            "Passphrase",
            "At least 12 characters. Empty: unchanged. Backups cannot be opened without it.",
        )
        .secret("Repeat", "");
    FormWindow::new("Schedule and passphrase", form, |form, cx| {
        let schedule = match form.get("Schedule") {
            "daily" => BackupSchedule::Daily,
            "weekly" => BackupSchedule::Weekly,
            _ => BackupSchedule::Off,
        };
        let keep = form.get("Keep").trim().parse::<u32>();
        let keep = keep.map_err(|_| "Keep must be a number".to_owned())?;
        let passphrase = form.get("Passphrase").to_owned();
        if form.get("Repeat") != passphrase {
            return Err("the two passphrases do not match".into());
        }
        let passphrase = (!passphrase.is_empty()).then_some(passphrase);
        cx.push(Review::new(
            "Backup schedule",
            "backup",
            async move |client, step: Step| {
                let change = BackupSettingsChange {
                    schedule,
                    keep,
                    passphrase: passphrase.clone(),
                    dry_run: step.dry_run,
                    accept_loosening: step.accept_loosening,
                };
                client.set_backup(&change).await
            },
        ));
        Ok(())
    })
}

fn restore_form(name: String) -> FormWindow {
    let form = Form::default().secret("Passphrase", "The one used when the backup was made.");
    let title = format!("Restore {name}");
    FormWindow::new(title, form, move |form, cx| {
        let passphrase = form.needs("Passphrase")?;
        let name = name.clone();
        let about = "The configuration, database, and key files are replaced with the contents of this \
                     backup when the service restarts. Current files are moved aside, not deleted.";
        let act = async move |client: rakitra_client::Client<'_>| {
            client.restore_backup(&name, &passphrase).await
        };
        cx.push(Review::act("Prepare restore", "restore", about, act).risky());
        Ok(())
    })
}

/// Writes a copy to a new file that only this person can read.
fn copy_form(name: String) -> FormWindow {
    let form = Form::default().text(
        "File",
        "A new file on this server that does not exist yet.",
        &name,
    );
    FormWindow::new("Save a copy", form, move |form, cx| {
        let path = form.needs("File")?;
        let name = name.clone();
        let about = format!("The encrypted copy is written to {path}.");
        cx.push(Review::act("Save a copy", "", about, async move |client| {
            let file = Path::new(&path);
            let mut out = crate::new_file(file).map_err(ClientError::Write)?;
            let take = |bytes: &[u8]| out.write_all(bytes);
            match client.download_backup(&name, take).await {
                Ok(()) => Ok(Done {
                    message: format!("✓ Copied to {path}"),
                }),
                // Half of it would look like all of it.
                Err(error) => {
                    let _ = std::fs::remove_file(file);
                    Err(error)
                }
            }
        }));
        Ok(())
    })
}

fn size(bytes: u64) -> String {
    if bytes < 1024 * 1024 {
        format!("{} KB", bytes.div_ceil(1024))
    } else {
        format!("{} MB", bytes.div_ceil(1024 * 1024))
    }
}

fn waiting(pending: &PendingRestore) -> String {
    let missing = if pending.missing.is_empty() {
        String::new()
    } else {
        format!(", missing outside files: {}", pending.missing.len())
    };
    format!(
        "{} is waiting for the service to restart{missing}",
        clean(&pending.name)
    )
}

impl Screen for Backup {
    fn title(&self) -> String {
        "Backup".into()
    }

    fn keys(&self) -> Keys {
        vec![
            ("n", "create"),
            ("s", "schedule"),
            ("r", "restore"),
            ("w", "copy"),
            ("d", "delete"),
            ("c", "cancel"),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.found.load(cx, async |client| client.backups().await);
    }

    fn tick(&mut self, cx: &mut Cx) {
        if !self.found.is_running() {
            self.load(cx);
        }
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.found.poll();
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        let Some(found) = &self.found.value else {
            return false;
        };
        let selected = self.list.of(&found.files).map(|file| file.name.clone());
        match (key.code, selected) {
            (KeyCode::Char('n'), _) => {
                let about = "The configuration, database, and key files are copied into one encrypted \
                             file.";
                cx.push(Review::act("Create backup", "", about, async |client| {
                    client.create_backup().await
                }));
            }
            (KeyCode::Char('s'), _) => cx.push(settings_form(found)),
            (KeyCode::Char('c'), _) if found.pending.is_some() => {
                let about = "Nothing will change when the service restarts.";
                cx.push(Review::act("Cancel restore", "", about, async |client| {
                    client.cancel_restore().await
                }));
            }
            (KeyCode::Char('r'), Some(name)) => cx.push(restore_form(name)),
            (KeyCode::Char('w'), Some(name)) => cx.push(copy_form(name)),
            (KeyCode::Char('d'), Some(name)) => {
                let title = format!("Delete {name}");
                let about = "The backup file is deleted permanently.";
                cx.push(Review::act(title, "", about, async move |client| {
                    client.remove_backup(&name).await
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
        let [top, table] =
            Layout::vertical([Constraint::Length(5), Constraint::Fill(1)]).areas(area);
        let schedule = match found.schedule {
            BackupSchedule::Off => "off".into(),
            BackupSchedule::Daily => format!("daily, keep {}", found.keep),
            BackupSchedule::Weekly => format!("weekly, keep {}", found.keep),
        };
        let passphrase = if found.passphrase_set {
            "set"
        } else {
            "not set, press s"
        };
        let mut lines = vec![
            pair(theme, "Schedule", schedule),
            pair(theme, "Passphrase", passphrase),
        ];
        if let Some(pending) = &found.pending {
            lines.push(pair(theme, "Restore", waiting(pending)));
        }
        if let Some(error) = &found.error {
            let text = format!("The last backup failed: {}", clean(error));
            lines.push(theme.span(text, Tone::Bad).into());
        }
        Text::new(lines).draw(frame, top, theme);
        let columns = [
            ("CREATED", Constraint::Length(22)),
            ("SIZE", Constraint::Length(9)),
            ("NAME", Constraint::Fill(1)),
        ];
        let rows = found.files.iter().map(|file: &BackupFile| {
            vec![
                span(date(file.time)),
                span(size(file.bytes)),
                span(file.name.clone()),
            ]
        });
        let rows = rows.collect();
        self.list
            .draw(frame, table, theme, &columns, rows, "No backups yet.");
    }
}
