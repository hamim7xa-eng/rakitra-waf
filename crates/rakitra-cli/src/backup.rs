// SPDX-License-Identifier: AGPL-3.0-only
//! `backup`: making, keeping and restoring backups. `restore` does it without the service.

use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::{Args, Subcommand, ValueEnum};
use rakitra_client::text::{date, localize, one_line};
use rakitra_client::{BackupSettingsChange, Backups, PendingRestore};
use rakitra_rules::BackupSchedule;

use crate::manage::{Consent, Loosening, change, confirm, output_file, saved};
use crate::{Server, ask, print};

const RESTART: &str = "Restart the service to apply it: \
                       sudo systemctl restart rakitra-waf";

#[derive(Debug, Subcommand)]
pub enum BackupCommand {
    /// List backups, the schedule, and any pending restore
    Status {
        #[command(flatten)]
        server: Server,
    },
    /// Create an encrypted backup now
    Create {
        #[command(flatten)]
        server: Server,
    },
    /// Set the schedule and passphrase. Anything not given stays as it is
    Settings(#[command(flatten)] Box<SettingsArgs>),
    /// Save a copy of a backup on this computer
    Download {
        name: String,
        /// Target file, or - for standard output
        #[arg(long)]
        output: PathBuf,
        #[command(flatten)]
        server: Server,
    },
    /// Delete a backup
    Remove {
        name: String,
        /// Do not ask for confirmation
        #[arg(long)]
        yes: bool,
        #[command(flatten)]
        server: Server,
    },
    /// Prepare a restore, applied when the service restarts
    Restore {
        name: String,
        /// File containing the passphrase. You are asked if it is not given
        #[arg(long)]
        passphrase_file: Option<PathBuf>,
        /// Do not ask for confirmation
        #[arg(long)]
        yes: bool,
        #[command(flatten)]
        server: Server,
    },
    /// Cancel a pending restore
    Cancel {
        #[command(flatten)]
        server: Server,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Every {
    Off,
    Daily,
    Weekly,
}

#[derive(Debug, Args)]
pub struct SettingsArgs {
    /// How often backups are made automatically
    #[arg(long)]
    schedule: Option<Every>,
    /// How many automatic backups to keep
    #[arg(long)]
    keep: Option<u32>,
    /// Change the passphrase, asked in the terminal
    #[arg(long, conflicts_with = "passphrase_file")]
    passphrase: bool,
    /// Change the passphrase to the contents of this file
    #[arg(long)]
    passphrase_file: Option<PathBuf>,
    #[command(flatten)]
    consent: Consent,
    #[command(flatten)]
    loosening: Loosening,
    #[command(flatten)]
    server: Server,
}

/// The passphrase from a file, or typed without showing it. `twice` for a new one.
pub fn read_passphrase(file: Option<&Path>, twice: bool) -> Result<String> {
    if let Some(file) = file {
        let text = std::fs::read_to_string(file)
            .with_context(|| format!("cannot read {}", file.display()))?;
        let text = text.strip_suffix('\n').unwrap_or(&text);
        return Ok(text.strip_suffix('\r').unwrap_or(text).to_owned());
    }
    if !io::stdin().is_terminal() {
        bail!("there is no terminal to ask in. Pass --passphrase-file");
    }
    let first = rpassword::prompt_password("Backup passphrase: ")?;
    if twice && rpassword::prompt_password("Repeat passphrase: ")? != first {
        bail!("the two passphrases do not match");
    }
    Ok(first)
}

pub fn execute(command: &BackupCommand) -> Result<bool> {
    match command {
        BackupCommand::Status { server } => {
            let found = ask(server, async |client| client.backups().await)?;
            print(server, &found, |out| describe(out, &found))?;
        }
        BackupCommand::Create { server } => {
            let file = ask(server, async |client| client.create_backup().await)?;
            print(server, &file, |out| {
                writeln!(out, "✓ {} ({})", file.name, size(file.bytes))?;
                writeln!(out, "Keep a copy on another server: backup download")
            })?;
        }
        BackupCommand::Settings(arguments) => return settings(arguments),
        BackupCommand::Download {
            name,
            output,
            server,
        } => {
            let mut out = output_file(output)?;
            let mut bytes = 0;
            let written = ask(server, async |client| {
                client
                    .download_backup(name, |part| {
                        bytes += part.len() as u64;
                        out.write_all(part)
                    })
                    .await
            })
            .and_then(|()| Ok(out.flush()?))
            .map(|()| bytes);
            saved(server, output, written, "backup bytes")?;
        }
        BackupCommand::Remove { name, yes, server } => {
            if !*yes
                && !confirm("Delete permanently?", |out| {
                    writeln!(out, "{}", one_line(name))
                })?
            {
                return Ok(false);
            }
            let done = ask(server, async |client| client.remove_backup(name).await)?;
            print(server, &done, |out| {
                writeln!(out, "✓ {}", localize(&done.message))
            })?;
        }
        BackupCommand::Restore {
            name,
            passphrase_file,
            yes,
            server,
        } => {
            let passphrase = read_passphrase(passphrase_file.as_deref(), false)?;
            let asked = "Replace the configuration, database, and key files with the contents of this \
                         backup when the service restarts?";
            if !*yes && !confirm(asked, |out| writeln!(out, "{}", one_line(name)))? {
                return Ok(false);
            }
            let pending = ask(server, async |client| {
                client.restore_backup(name, &passphrase).await
            })?;
            print(server, &pending, |out| {
                waiting(out, &pending)?;
                writeln!(out, "{RESTART}")
            })?;
        }
        BackupCommand::Cancel { server } => {
            let done = ask(server, async |client| client.cancel_restore().await)?;
            print(server, &done, |out| {
                writeln!(out, "✓ {}", localize(&done.message))
            })?;
        }
    }
    Ok(true)
}

fn settings(arguments: &SettingsArgs) -> Result<bool> {
    let server = &arguments.server;
    let present = ask(server, async |client| client.backups().await)?;
    let schedule = match arguments.schedule {
        Some(Every::Off) => BackupSchedule::Off,
        Some(Every::Daily) => BackupSchedule::Daily,
        Some(Every::Weekly) => BackupSchedule::Weekly,
        None => present.schedule,
    };
    let keep = arguments.keep.unwrap_or(present.keep);
    let file = arguments.passphrase_file.as_deref();
    let passphrase = if arguments.passphrase || file.is_some() {
        Some(read_passphrase(file, true)?)
    } else {
        None
    };
    change(
        server,
        &arguments.consent,
        &arguments.loosening,
        async |client, step| {
            let request = BackupSettingsChange {
                schedule,
                keep,
                passphrase: passphrase.clone(),
                dry_run: step.dry_run,
                accept_loosening: step.accept_loosening,
            };
            client.set_backup(&request).await
        },
    )
}

fn size(bytes: u64) -> String {
    if bytes < 1024 * 1024 {
        format!("{} KB", bytes.div_ceil(1024))
    } else {
        format!("{} MB", bytes.div_ceil(1024 * 1024))
    }
}

fn waiting(out: &mut dyn Write, pending: &PendingRestore) -> io::Result<()> {
    writeln!(
        out,
        "Restore pending: {} (created {}, version {}, applications: {})",
        one_line(&pending.name),
        date(pending.time),
        one_line(&pending.version),
        pending.apps
    )?;
    for path in &pending.missing {
        writeln!(
            out,
            "! Not on this server and not written by the service: {}",
            one_line(path)
        )?;
    }
    Ok(())
}

fn describe(out: &mut dyn Write, found: &Backups) -> io::Result<()> {
    let schedule = match found.schedule {
        BackupSchedule::Off => "off",
        BackupSchedule::Daily => "daily",
        BackupSchedule::Weekly => "weekly",
    };
    writeln!(out, "Schedule    {schedule}, keep {} automatic", found.keep)?;
    let passphrase = if found.passphrase_set {
        "set"
    } else {
        "not set"
    };
    writeln!(out, "Passphrase  {passphrase}")?;
    writeln!(out, "Folder      {}", one_line(&found.directory))?;
    if let Some(error) = &found.error {
        writeln!(out, "! The last backup failed: {}", one_line(error))?;
    }
    if let Some(pending) = &found.pending {
        waiting(out, pending)?;
    }
    if found.files.is_empty() {
        return writeln!(out, "No backups yet.");
    }
    writeln!(out)?;
    for file in &found.files {
        writeln!(
            out,
            "{}  {:>8}  {}",
            date(file.time),
            size(file.bytes),
            file.name
        )?;
    }
    Ok(())
}
