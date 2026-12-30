// SPDX-License-Identifier: AGPL-3.0-only

mod logging;
mod restore;
mod run;
mod update;

use std::io::{self, Write};
use std::process::ExitCode;

use clap::Parser;
use rakitra_cli::{Cli, Command, UpdateCommand};
use rakitra_client::text;

#[cfg(target_env = "musl")]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    let Cli { command, time_zone } = Cli::parse();
    // The server itself always uses UTC.
    if let Some(name) = time_zone.filter(|_| !matches!(command, Command::Run { .. }))
        && let Err(error) = text::use_zone(&name)
    {
        return failed(&error);
    }
    let result = match command {
        Command::Run { config } => run::run(&config).map(|()| true),
        Command::Tui { place } => rakitra_cli::open(&place)
            .and_then(rakitra_tui::run)
            .map(|()| true),
        Command::Restore {
            file,
            config,
            passphrase_file,
            external,
            check,
        } => restore::restore(&file, &config, passphrase_file.as_deref(), external, check)
            .map(|()| true),
        Command::Update {
            command: UpdateCommand::Install { package },
        } => update::install(&package).map(|()| true),
        Command::Update {
            command: UpdateCommand::InstallStaged { config },
        } => {
            update::install_staged(&config);
            Ok(true)
        }
        Command::Update {
            command: UpdateCommand::Rollback,
        } => update::roll_back().map(|()| true),
        command => rakitra_cli::execute(&command),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => failed(&text::localize(&format!("{error:#}"))),
    }
}

/// `eprintln!` would panic when the terminal is gone, for example because its window was closed.
fn failed(reason: &str) -> ExitCode {
    let _ = writeln!(io::stderr(), "Failed: {reason}");
    ExitCode::FAILURE
}
