// SPDX-License-Identifier: AGPL-3.0-only
//! Backups, the schedule for them, and preparing a restore (OP-23, W38).

use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::PoisonError;
use std::time::UNIX_EPOCH;

use rakitra_client::{BackupFile, BackupSettingsChange, Backups, Done, PendingRestore, Plan};
use rakitra_rules::{BackupSchedule, edit_backup};

use super::certificates::Saved;
use super::{Manager, Outcome, Refusal, Target, running};
use crate::backup;
use crate::store::{self, Audit, DAY, HOUR, SCHEMA_VERSION, now};

fn unavailable(error: impl std::fmt::Display) -> Refusal {
    Refusal::Unavailable(error.to_string())
}

fn files(directory: &std::path::Path) -> io::Result<Vec<BackupFile>> {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if !backup::is_name(&name) {
            continue;
        }
        let about = entry.metadata()?;
        let time = about.modified()?.duration_since(UNIX_EPOCH);
        found.push(BackupFile {
            time: time.map_or(0, |time| {
                i64::try_from(time.as_millis()).unwrap_or(i64::MAX)
            }),
            bytes: about.len(),
            automatic: name.ends_with("-auto.rkbak"),
            name,
        });
    }
    found.sort_by(|a, b| (b.time, &b.name).cmp(&(a.time, &a.name)));
    Ok(found)
}

impl Manager {
    fn last_error(&self) -> Option<(i64, String)> {
        let error = self.backup_error.lock();
        error.unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn set_error(&self, error: Option<String>) {
        let mut place = self
            .backup_error
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *place = error.map(|error| (now(), error));
    }

    pub(crate) async fn backups(&self) -> Outcome<Backups> {
        let config = self.active.lock().await.config.clone();
        let directory = backup::directory(&config).map_err(unavailable)?;
        let data = backup::data_folder(&self.started).map_err(unavailable)?;
        let passphrase = match &config.backup.passphrase_file {
            Some(file) => backup::read_passphrase(file).is_ok(),
            None => false,
        };
        Ok(Backups {
            schedule: config.backup.schedule,
            keep: config.backup.keep,
            passphrase_set: passphrase,
            files: files(&directory).map_err(unavailable)?,
            directory: directory.display().to_string(),
            pending: backup::pending(&data),
            error: self.last_error().map(|(_, error)| error),
        })
    }

    pub(crate) async fn set_backup(
        &self,
        change: &BackupSettingsChange,
        actor: &str,
    ) -> Outcome<Plan> {
        let mut active = self.active.lock().await;
        let store = self.store()?;
        let mut settings = active.config.backup.clone();
        settings.schedule = change.schedule;
        settings.keep = change.keep;
        let mut saved = Saved::default();
        let given = change.passphrase.as_deref().filter(|text| !text.is_empty());
        if let Some(text) = given {
            let secret = backup::passphrase(text).map_err(Refusal::Invalid)?;
            let path = self.secret_path("backup")?;
            if !change.dry_run {
                saved.add(&path, secret.as_bytes())?;
            }
            settings.passphrase_file = Some(path);
        }
        if settings.schedule != BackupSchedule::Off && settings.passphrase_file.is_none() {
            return Err(Refusal::Invalid(
                "enter a passphrase to encrypt the backup".into(),
            ));
        }
        let yaml = edit_backup(&active.yaml, &settings)?;
        let all = store.exceptions().await?;
        let target = Target {
            yaml: &yaml,
            exceptions: running(&all),
            note: "set up backup",
            actor,
        };
        let plan = self
            .change(
                &mut active,
                store,
                all,
                target,
                change.dry_run,
                change.accept_loosening,
            )
            .await?;
        if plan.applied {
            saved.keep();
            self.set_error(None);
        }
        Ok(plan)
    }

    pub(crate) async fn create_backup(&self, automatic: bool) -> Outcome<BackupFile> {
        let _turn = self.backups.try_lock().map_err(|_| {
            Refusal::Throttled("another backup is in progress, try again shortly".into())
        })?;
        let made = self.make_backup(automatic).await;
        self.set_error(made.as_ref().err().map(ToString::to_string));
        made
    }

    async fn make_backup(&self, automatic: bool) -> Outcome<BackupFile> {
        let (config, yaml) = {
            let active = self.active.lock().await;
            (active.config.clone(), active.yaml.clone())
        };
        let Some(file) = &config.backup.passphrase_file else {
            return Err(Refusal::Invalid("set a backup passphrase first".into()));
        };
        let passphrase = backup::read_passphrase(file).map_err(unavailable)?;
        let directory = backup::directory(&config).map_err(unavailable)?;
        let data = backup::data_folder(&self.started).map_err(unavailable)?;
        let time = now();
        let mut number = 1;
        let out = loop {
            let out = directory.join(backup::file_name(time, automatic, number));
            if !out.exists() {
                break out;
            }
            number += 1;
        };
        let create = |folder: &PathBuf| {
            std::os::unix::fs::DirBuilderExt::mode(&mut fs::DirBuilder::new(), 0o700)
                .recursive(true)
                .create(folder)
                .map_err(|error| unavailable(format!("{}: {error}", folder.display())))
        };
        let work = data.join("restore");
        create(&directory)?;
        create(&work)?;
        // What an interrupted backup left. Only one is made at a time.
        for entry in fs::read_dir(&directory).map_err(unavailable)?.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with("rakitra-waf-") && name.ends_with(".part") {
                let _ = fs::remove_file(entry.path());
            }
        }
        // It is as secret as the database, so it is made where only the service can read.
        let copy = work.join("snapshot.db");
        let _ = fs::remove_file(&copy);
        std::os::unix::fs::OpenOptionsExt::mode(&mut fs::OpenOptions::new(), 0o600)
            .write(true)
            .create_new(true)
            .open(&copy)
            .map_err(unavailable)?;
        let store = self.store()?;
        if store.is_postgres() {
            let _ = fs::remove_file(&copy);
            return Err(Refusal::Unavailable(
                "PostgreSQL databases are backed up with pg_dump, not from here".into(),
            ));
        }
        let made = async {
            store.snapshot(&copy).await?;
            let (target, database) = (out.clone(), copy.clone());
            let version = env!("CARGO_PKG_VERSION");
            tokio::task::spawn_blocking(move || {
                backup::write(
                    &target,
                    &passphrase,
                    &yaml,
                    &database,
                    SCHEMA_VERSION,
                    version,
                    time,
                )
            })
            .await
            .map_err(unavailable)?
            .map_err(Refusal::Unavailable)
        }
        .await;
        let _ = fs::remove_file(&copy);
        made?;
        let name = out.file_name().unwrap_or_default().to_string_lossy();
        let found = files(&directory).map_err(unavailable)?;
        found
            .into_iter()
            .find(|file| file.name == name)
            .ok_or_else(|| unavailable("the backup was not stored"))
    }

    pub(crate) async fn backup_path(&self, name: &str) -> Outcome<PathBuf> {
        let config = self.active.lock().await.config.clone();
        let directory = backup::directory(&config).map_err(unavailable)?;
        let path = directory.join(name);
        if !backup::is_name(name) || !path.is_file() {
            return Err(Refusal::NotFound(format!("there is no backup \"{name}\"")));
        }
        Ok(path)
    }

    pub(crate) async fn remove_backup(&self, name: &str) -> Outcome<Done> {
        let path = self.backup_path(name).await?;
        fs::remove_file(path).map_err(unavailable)?;
        Ok(Done {
            message: format!("{name} deleted."),
        })
    }

    pub(crate) async fn stage_restore(
        &self,
        name: &str,
        passphrase: &str,
        actor: &str,
    ) -> Outcome<PendingRestore> {
        let path = self.backup_path(name).await?;
        let data = backup::data_folder(&self.started).map_err(unavailable)?;
        let _turn = self.backups.lock().await;
        backup::stage(path, passphrase.to_owned(), &data, actor, now())
            .await
            .map_err(Refusal::Invalid)
    }

    pub(crate) async fn cancel_restore(&self) -> Outcome<Done> {
        let data = backup::data_folder(&self.started).map_err(unavailable)?;
        let _turn = self.backups.lock().await;
        if !backup::cancel(&data).map_err(unavailable)? {
            return Err(Refusal::NotFound("there is no pending restore".into()));
        }
        Ok(Done {
            message: "Restore cancelled. Nothing changed.".into(),
        })
    }

    /// Makes a backup when one is due, and removes the automatic ones that are too many.
    pub(super) async fn scheduled_backup(&self) {
        let config = self.active.lock().await.config.clone();
        let every = match config.backup.schedule {
            BackupSchedule::Off => return,
            BackupSchedule::Daily => DAY,
            BackupSchedule::Weekly => 7 * DAY,
        };
        // Not again right away after it did not work.
        if self
            .last_error()
            .is_some_and(|(time, _)| now() - time < HOUR)
        {
            return;
        }
        let Ok(directory) = backup::directory(&config) else {
            return;
        };
        let due = files(&directory).map(|found| {
            let last = found.iter().find(|file| file.automatic);
            last.is_none_or(|last| now() - last.time >= every)
        });
        match due {
            Ok(false) => return,
            Ok(true) => {}
            Err(error) => return self.set_error(Some(error.to_string())),
        }
        let made = self.create_backup(true).await;
        let (object, result, detail) = match &made {
            Ok(file) => (file.name.clone(), "ok", String::new()),
            Err(error) => {
                tracing::error!(%error, "the scheduled backup was not made");
                (String::new(), "refused", error.to_string())
            }
        };
        self.add_system_audit("backup.create", &object, result, &detail)
            .await;
        if made.is_err() {
            return;
        }
        let Ok(found) = files(&directory) else { return };
        let keep = usize::try_from(config.backup.keep).unwrap_or(usize::MAX);
        for old in found.iter().filter(|file| file.automatic).skip(keep) {
            if let Err(error) = fs::remove_file(directory.join(&old.name)) {
                tracing::error!(%error, name = old.name, "an old backup was not removed");
            }
        }
    }

    pub(super) async fn add_system_audit(
        &self,
        action: &str,
        object: &str,
        result: &str,
        detail: &str,
    ) {
        let entry = Audit {
            time: store::now(),
            actor: "system".into(),
            interface: "system".into(),
            action: action.into(),
            object: object.into(),
            address: "local".into(),
            result: result.into(),
            detail: detail.into(),
            ..Audit::default()
        };
        if let Err(error) = self.add_audit(&entry).await {
            tracing::error!(%error, action, object, result, "audit entry not stored");
        }
    }

    /// Writes into the audit log of the restored database where it came from.
    pub(super) async fn remember_restore(&self) {
        let Ok(data) = backup::data_folder(&self.started) else {
            return;
        };
        let note = data.join(backup::APPLIED);
        let Ok(text) = fs::read_to_string(&note) else {
            return;
        };
        let (actor, name) = text.split_once('\n').unwrap_or(("", &text));
        let detail = format!("prepared by {actor}");
        self.add_system_audit("backup.restored", name.trim(), "ok", &detail)
            .await;
        let _ = fs::remove_file(note);
    }
}
