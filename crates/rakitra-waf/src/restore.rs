// SPDX-License-Identifier: AGPL-3.0-only
//! `restore`: brings back a backup while the service does not run, for example on a new server.

use std::io::{self, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Result, anyhow};
use rakitra_client::text::{date, one_line};

pub fn restore(
    file: &Path,
    config: &Path,
    passphrase_file: Option<&Path>,
    external: bool,
    check: bool,
) -> Result<()> {
    let passphrase = rakitra_cli::read_passphrase(passphrase_file, false)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    let restored = rakitra_control::restore(
        file,
        &passphrase,
        config,
        external,
        check,
        i64::try_from(now)?,
    )
    .map_err(|error| anyhow!(error))?;
    let mut out = io::stdout().lock();
    writeln!(
        out,
        "✓ The backup is intact: created {}, version {}, applications: {}.",
        date(restored.time),
        one_line(&restored.version),
        restored.apps
    )?;
    for path in &restored.missing {
        writeln!(out, "! Not on this server: {}", one_line(path))?;
    }
    if !restored.missing.is_empty() && !external {
        writeln!(out, "Add --external to write them from the backup.")?;
    }
    if let Some(aside) = &restored.aside {
        writeln!(
            out,
            "✓ Restored. The previous files are in {}",
            aside.display()
        )?;
        writeln!(
            out,
            "Make sure {} belongs to the service user, then: sudo systemctl start rakitra-waf",
            config.display()
        )?;
    }
    Ok(())
}
