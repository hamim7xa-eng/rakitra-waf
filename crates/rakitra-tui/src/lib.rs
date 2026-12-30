// SPDX-License-Identifier: AGPL-3.0-only
//! Interactive terminal interface.
//!
//! It uses the same API as the CLI and the panel, through the Unix socket or over TLS. The screens are a
//! stack: a main screen, what was opened from it, and windows on top of that. Answers of the
//! server arrive in the background, so that keys always work.

mod app;
mod form;
mod login;
mod palette;
mod review;
mod screens;
mod theme;
mod ui;
mod words;

use std::io::{self, IsTerminal, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use crossterm::event::{DisableBracketedPaste, EnableBracketedPaste, EventStream};
use crossterm::execute;
use crossterm::terminal::{Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen};
use futures_util::StreamExt;
use rakitra_client::Target;
use ratatui::backend::CrosstermBackend;
use ratatui::{DefaultTerminal, Terminal};
use tokio::signal::unix::{SignalKind, signal};

use app::{App, Outside};
use theme::Theme;

/// Shows the interface until the person quits.
pub fn run(target: Target) -> Result<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        bail!("tui needs a terminal. In scripts, use the other commands with --json");
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let mut terminal = open()?;
    let local = tokio::task::LocalSet::new();
    let result = local.block_on(&runtime, show(&mut terminal, target));
    close();
    if terminal.show_cursor().is_err() {
        // The window was closed. Dropping it would try the same, and panic while it reports that.
        std::mem::forget(terminal);
    }
    result
}

/// Also puts the terminal back when the program panics.
fn open() -> Result<DefaultTerminal> {
    let terminal = ratatui::try_init().context("this terminal cannot be used")?;
    // Pasted text is only for fields, and never for keys that do something.
    execute!(io::stdout(), EnableBracketedPaste)?;
    Ok(terminal)
}

fn close() {
    let _ = execute!(io::stdout(), DisableBracketedPaste);
    // Nothing helps when the terminal is gone, and `restore` would panic then.
    let _ = ratatui::try_restore();
}

async fn show(terminal: &mut DefaultTerminal, target: Target) -> Result<()> {
    let mut app = App::new(target, Theme::detect());
    let wake = Rc::clone(&app.cx.wake);
    let mut keys = EventStream::new();
    let mut second = tokio::time::interval(Duration::from_secs(1));
    second.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut stop = signal(SignalKind::terminate())?;
    let mut hang_up = signal(SignalKind::hangup())?;
    loop {
        app.poll();
        terminal.draw(|frame| app.draw(frame))?;
        tokio::select! {
            event = keys.next() => match event {
                Some(event) => app.event(&event?),
                // The terminal is gone.
                None => return Ok(()),
            },
            () = wake.notified() => {}
            _ = second.tick() => app.tick(),
            _ = stop.recv() => return Ok(()),
            _ = hang_up.recv() => return Ok(()),
        }
        for wish in std::mem::take(&mut app.outside) {
            match wish {
                Outside::Quit => return Ok(()),
                Outside::Copy(text) => copy(&text)?,
                Outside::Edit {
                    suffix,
                    text,
                    accept,
                } => {
                    // The editor has the keys to itself.
                    drop(keys);
                    let edited = edit(suffix, &text);
                    keys = EventStream::new();
                    // Draws everything again. `Terminal::clear` would ask the terminal where the
                    // cursor is, and fail when the answer takes long.
                    execute!(io::stdout(), Clear(ClearType::All))?;
                    *terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
                    app.edited(suffix, &text, edited, accept);
                }
            }
        }
    }
}

/// Asks the terminal to fill the clipboard, also through SSH (OSC 52). Not all of them do.
fn copy(text: &str) -> io::Result<()> {
    let mut out = io::stdout().lock();
    write!(out, "\u{1b}]52;c;{}\u{7}", BASE64_STANDARD.encode(text))?;
    out.flush()
}

/// Opens a text in the editor of the person, and returns what they saved.
fn edit(suffix: &str, text: &str) -> Result<String> {
    let path = scratch(suffix)?;
    let result = (|| {
        create(&path, text.as_bytes())?;
        let known = ["VISUAL", "EDITOR"].into_iter();
        let editor = known
            .filter_map(|name| std::env::var(name).ok())
            .find(|editor| !editor.trim().is_empty())
            .unwrap_or_else(|| "vi".into());
        crossterm::terminal::disable_raw_mode()?;
        execute!(
            io::stdout(),
            DisableBracketedPaste,
            LeaveAlternateScreen,
            crossterm::cursor::Show
        )?;
        // It can have options, such as `code --wait`, so a shell reads it.
        let status = Command::new("/bin/sh")
            .arg("-c")
            .arg(format!("{editor} \"$1\""))
            .arg("sh")
            .arg(&path)
            .status();
        execute!(io::stdout(), EnterAlternateScreen, EnableBracketedPaste)?;
        crossterm::terminal::enable_raw_mode()?;
        let status = status.with_context(|| format!("cannot run {editor}"))?;
        if !status.success() {
            bail!("{editor} exited with an error, the changes were not used");
        }
        std::fs::read_to_string(&path).context("cannot read the editor's result")
    })();
    let _ = std::fs::remove_file(&path);
    result
}

/// A name that others on the server cannot guess, in a directory they may write to.
fn scratch(suffix: &str) -> Result<PathBuf> {
    let mut random = [0; 16];
    getrandom::fill(&mut random)
        .map_err(|error| anyhow::anyhow!("no random numbers available: {error}"))?;
    let name: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(std::env::temp_dir().join(format!("rakitra-waf-{name}{suffix}")))
}

/// A new file that only this person can read. Never overwrites one.
fn new_file(path: &Path) -> std::io::Result<std::fs::File> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

/// Writes a [`new_file`].
fn create(path: &Path, content: &[u8]) -> Result<()> {
    new_file(path)
        .and_then(|mut file| file.write_all(content))
        .with_context(|| format!("cannot write {}", path.display()))
}
