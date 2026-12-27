// SPDX-License-Identifier: AGPL-3.0-only
//! Replacing this program with a signed one. These commands are run by `root`.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow};

fn program() -> Result<PathBuf> {
    std::env::current_exe().context("cannot tell where this program is")
}

pub fn install(package: &Path) -> Result<()> {
    let program = program()?;
    let installed =
        rakitra_control::install_update(package, &program).map_err(|error| anyhow!(error))?;
    let mut out = io::stdout().lock();
    writeln!(out, "✓ Version {} installed.", installed.version)?;
    writeln!(
        out,
        "Previous program: {}",
        rakitra_control::previous_program(&program).display()
    )?;
    writeln!(
        out,
        "Restart the service: sudo systemctl restart rakitra-waf"
    )?;
    Ok(())
}

/// Never stops the start of the service: with a package that is refused, the present version
/// keeps protecting.
pub fn install_staged(config: &Path) {
    let outcome = program()
        .map_err(|error| error.to_string())
        .and_then(|program| rakitra_control::install_staged(config, &program));
    // It goes to the journal. There is nobody else to tell when this cannot be written.
    let _ = match outcome {
        Ok(Some(installed)) => writeln!(io::stdout(), "Version {} installed.", installed.version),
        Ok(None) => Ok(()),
        Err(error) => writeln!(io::stderr(), "The update was not installed: {error}"),
    };
}

pub fn roll_back() -> Result<()> {
    let program = rakitra_control::roll_back(&program()?).map_err(|error| anyhow!(error))?;
    let mut out = io::stdout().lock();
    writeln!(out, "✓ Restored {}.", program.display())?;
    writeln!(
        out,
        "If the newer version already changed the database, the earlier copy is next to the database \
         with the suffix .before-schema-N."
    )?;
    writeln!(
        out,
        "Restart the service: sudo systemctl restart rakitra-waf"
    )?;
    Ok(())
}
