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
use ratatui::layout::{Constraint, Rect};
use ratatui::text::Line;

use crate::form::{Form, FormWindow};
use crate::review::{Review, Step};
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, List, Screen, Slot, above, clean, pair, span, verdict};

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
    let choices = [
        ("daily", "Every day"),
        ("weekly", "Every week"),
        ("off", "Never"),
    ];
    let form = Form::default()
        .choice(
            "How often",
            "Automatic backups, made by the server itself.",
            choices,
            schedule_name(now.schedule),
        )
        .text(
            "How many to keep",
            "The oldest automatic ones make room for new ones. Backups you make yourself stay.",
            &now.keep.to_string(),
        )
        .secret(
            "Passphrase",
            "At least 12 characters. Empty means unchanged. Without it nobody can open a backup, not even you. Keep it somewhere outside this server.",
        )
        .secret("Repeat", "");
    FormWindow::new("Backup settings", form, |form, cx| {
        let schedule = match form.get("How often") {
            "daily" => BackupSchedule::Daily,
            "weekly" => BackupSchedule::Weekly,
            _ => BackupSchedule::Off,
        };
        let keep = form.get("How many to keep").trim().parse::<u32>();
        let keep = keep.map_err(|_| "How many to keep must be a number".to_owned())?;
        let passphrase = form.get("Passphrase").to_owned();
        if form.get("Repeat") != passphrase {
            return Err("the two passphrases do not match".into());
        }
        let passphrase = (!passphrase.is_empty()).then_some(passphrase);
        cx.push(Review::new(
            "Change the backup settings",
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

fn state(theme: Theme, found: &Backups) -> Vec<Line<'static>> {
    let plan = match found.schedule {
        BackupSchedule::Off => "Nothing is backed up by itself. Press s to change that.",
        BackupSchedule::Daily => "The server makes one every day.",
        BackupSchedule::Weekly => "The server makes one every week.",
    };
    if let Some(pending) = &found.pending {
        let title = "Restart the service to finish restoring";
        return verdict(theme, Tone::Attention, title, waiting(pending));
    }
    if let Some(error) = &found.error {
        return verdict(theme, Tone::Bad, "The last backup did not work", error);
    }
    if !found.passphrase_set {
        let text = "Press s to choose a passphrase. It locks every backup, because a backup \
                    contains passwords and keys.";
        return verdict(theme, Tone::Attention, "Backups are not set up yet", text);
    }
    match found.files.iter().map(|file| file.time).max() {
        None => verdict(theme, Tone::Attention, "There is no backup yet", plan),
        Some(time) => {
            let title = format!("The newest backup is from {}", date(time));
            verdict(theme, Tone::Good, title, plan)
        }
    }
}

fn waiting(pending: &PendingRestore) -> String {
    let missing = if pending.missing.is_empty() {
        String::new()
    } else {
        format!(
            ". Files outside the backup that are missing here: {}",
            pending.missing.len()
        )
    };
    format!(
        "{} is waiting for the service to restart{missing}. Press c to cancel.",
        clean(&pending.name)
    )
}

impl Screen for Backup {
    fn title(&self) -> String {
        "Backup".into()
    }

    fn about(&self) -> &'static str {
        "A copy of everything this server needs: settings, accounts, events, and keys. With it you \
         can start again after a mistake or on a new server."
    }

    fn keys(&self) -> Keys {
        let mut keys = vec![
            ("n", "back up now"),
            ("s", "settings"),
            ("r", "restore"),
            ("w", "save a copy"),
            ("d", "delete"),
        ];
        let found = self.found.value.as_ref();
        if found.is_some_and(|found| found.pending.is_some()) {
            keys.insert(0, ("c", "cancel restore"));
        }
        keys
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
                let about = "Settings, accounts, events, and keys are copied into one encrypted file. This \
                             does not interrupt your visitors.";
                cx.push(Review::act("Back up now", "", about, async |client| {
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
        let mut lines = state(theme, found);
        lines.push(Line::default());
        let often = match found.schedule {
            BackupSchedule::Off => "never".into(),
            BackupSchedule::Daily => format!("every day, the last {} are kept", found.keep),
            BackupSchedule::Weekly => format!("every week, the last {} are kept", found.keep),
        };
        lines.push(pair(theme, "Automatic", often));
        let passphrase = if found.passphrase_set {
            "set"
        } else {
            "not set"
        };
        lines.push(pair(theme, "Passphrase", passphrase));
        let table = above(frame, area, theme, lines);
        let columns = [
            ("MADE", Constraint::Length(22)),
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
