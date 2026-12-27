// SPDX-License-Identifier: AGPL-3.0-only

mod logging;
mod restore;
mod run;
mod update;

use std::process::ExitCode;

use clap::Parser;
use rakitra_cli::{Cli, Command, UpdateCommand};

fn main() -> ExitCode {
    let result = match Cli::parse().command {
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
        Err(error) => {
            eprintln!("Failed: {error:#}");
            ExitCode::FAILURE
        }
    }
}
