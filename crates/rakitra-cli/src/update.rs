// SPDX-License-Identifier: AGPL-3.0-only
//! `update`: looking for signed updates and preparing them. `install`, `rollback` and
//! `install-staged` change the program itself, and are done by the binary as `root`.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use clap::Subcommand;
use rakitra_client::text::localize;
use rakitra_client::text::one_line;
use rakitra_client::{UpdateInfo, Updates};

use crate::{DEFAULT_CONFIG, Server, ask, print};

const RESTART: &str = "Restart the service to install it: sudo systemctl restart rakitra-waf";

#[derive(Debug, Subcommand)]
pub enum UpdateCommand {
    /// The running version, the one found, and the one waiting to be installed
    Status {
        #[command(flatten)]
        server: Server,
    },
    /// Ask the release source (update.url) for the latest version
    Check {
        #[command(flatten)]
        server: Server,
    },
    /// Download what `check` found, verify its signature, and prepare it
    Download {
        #[command(flatten)]
        server: Server,
    },
    /// Send a package from this computer, for servers without internet
    Upload {
        /// File .rkpkg
        package: PathBuf,
        #[command(flatten)]
        server: Server,
    },
    /// Cancel a pending update
    Cancel {
        #[command(flatten)]
        server: Server,
    },
    /// Install a package on this server now (run as root)
    Install { package: PathBuf },
    /// Restore the program from before the last install (run as root)
    Rollback,
    /// Used by systemd: install what was prepared
    #[command(hide = true)]
    InstallStaged {
        #[arg(long, env = "RAKITRA_WAF_CONFIG", default_value = DEFAULT_CONFIG)]
        config: PathBuf,
    },
}

pub fn execute(command: &UpdateCommand) -> Result<bool> {
    match command {
        UpdateCommand::Status { server } => {
            let found = ask(server, async |client| client.updates().await)?;
            print(server, &found, |out| describe(out, &found))?;
        }
        UpdateCommand::Check { server } => {
            let found = ask(server, async |client| client.check_update().await)?;
            print(server, &found, |out| describe(out, &found))?;
        }
        UpdateCommand::Download { server } => {
            let staged = ask(server, async |client| client.download_update().await)?;
            print(server, &staged, |out| prepared(out, &staged))?;
        }
        UpdateCommand::Upload { package, server } => {
            let mut bytes = Vec::new();
            // The server refuses more, so there is no reason to read more.
            File::open(package)
                .and_then(|file| file.take(128 * 1024 * 1024 + 1).read_to_end(&mut bytes))
                .with_context(|| format!("cannot read {}", package.display()))?;
            let staged = ask(server, async |client| client.upload_update(bytes).await)?;
            print(server, &staged, |out| prepared(out, &staged))?;
        }
        UpdateCommand::Cancel { server } => {
            let done = ask(server, async |client| client.cancel_update().await)?;
            print(server, &done, |out| {
                writeln!(out, "✓ {}", localize(&done.message))
            })?;
        }
        UpdateCommand::Install { .. }
        | UpdateCommand::Rollback
        | UpdateCommand::InstallStaged { .. } => {
            bail!("this command is run by the rakitra-waf program")
        }
    }
    Ok(true)
}

fn prepared(out: &mut dyn Write, staged: &UpdateInfo) -> io::Result<()> {
    writeln!(
        out,
        "✓ Version {} is ready and its signature is valid.",
        one_line(&staged.version)
    )?;
    writeln!(out, "{RESTART}")
}

fn describe(out: &mut dyn Write, found: &Updates) -> io::Result<()> {
    writeln!(out, "Running   {} ({})", found.version, found.target)?;
    if !found.trusted {
        writeln!(
            out,
            "! This program was built without a release key, so it does not install updates."
        )?;
    }
    let source = found.source.as_deref().unwrap_or("not set (update.url)");
    writeln!(out, "Source    {}", one_line(source))?;
    for (label, info) in [("Available", &found.available), ("Waiting", &found.pending)] {
        if let Some(info) = info {
            writeln!(out, "{label}  {}", one_line(&info.version))?;
            for line in info.notes.lines() {
                writeln!(out, "          {}", one_line(line))?;
            }
        }
    }
    if found.pending.is_some() {
        writeln!(out, "{RESTART}")?;
    }
    Ok(())
}
