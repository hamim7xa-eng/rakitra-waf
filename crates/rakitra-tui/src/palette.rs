// SPDX-License-Identifier: AGPL-3.0-only
//! `:` runs commands that are written like those of the CLI.

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::AccessChange;
use rakitra_client::text::{hours, own_address};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::widgets::Clear;

use crate::form::Input;
use crate::screens::app::AppView;
use crate::screens::event::EventView;
use crate::screens::rules::RuleView;
use crate::screens::{
    ACCESS, DOCTOR, EXCEPTIONS, FALSE_POSITIVES, METRICS, READINESS, REPLAY, STATISTICS, access,
    apps, server,
};
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Effect, Keys, Screen, clean};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Command {
    App(String),
    Mode(String, &'static str),
    Access(Box<AccessChange>),
    Event(String),
    Rule(String),
    Go(usize, usize),
    Reload,
    Quit,
}

const EXAMPLES: &str = "app shop mode detect | ip block 203.0.113.9 --expires 24h | event RKT-… \
                        | doctor";

fn parse(text: &str) -> Result<Command, String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    Ok(match *words.as_slice() {
        ["app" | "apps", name] => Command::App(name.into()),
        ["app" | "apps", name, "mode", mode] => {
            let mode = match mode {
                "block" | "protect" => "block",
                "detect" => "detect",
                "off" | "disabled" => "off",
                _ => {
                    return Err(format!("unknown mode \"{mode}\": detect, block, off"));
                }
            };
            Command::Mode(name.into(), mode)
        }
        ["ip", list @ ("block" | "deny" | "allow"), ref rest @ ..] => {
            let list = if list == "allow" { "allow" } else { "deny" };
            Command::Access(Box::new(addresses(list, rest)?))
        }
        ["event", id] => Command::Event(id.into()),
        ["rule", id] => Command::Rule(id.into()),
        ["doctor"] => Command::Go(DOCTOR.0, DOCTOR.1),
        ["home"] => Command::Go(0, 0),
        ["app" | "apps"] => Command::Go(1, 0),
        ["event" | "events" | "activity"] => Command::Go(2, 0),
        ["false-positive"] => Command::Go(FALSE_POSITIVES.0, FALSE_POSITIVES.1),
        ["exception" | "exceptions"] => Command::Go(EXCEPTIONS.0, EXCEPTIONS.1),
        ["stats" | "statistics"] => Command::Go(STATISTICS.0, STATISTICS.1),
        ["rule" | "rules"] => Command::Go(3, 0),
        ["access" | "ip"] => Command::Go(ACCESS.0, ACCESS.1),
        ["readiness"] => Command::Go(READINESS.0, READINESS.1),
        ["replay"] => Command::Go(REPLAY.0, REPLAY.1),
        ["metrics"] => Command::Go(METRICS.0, METRICS.1),
        ["server"] => Command::Go(5, 0),
        ["settings"] => Command::Go(6, 0),
        ["reload"] => Command::Reload,
        ["quit" | "q" | "exit"] => Command::Quit,
        [] => return Err("type a command".into()),
        _ => return Err(format!("unknown command \"{text}\"")),
    })
}

/// `203.0.113.9 --expires 24h --app shop --reason vulnerability scanner`
fn addresses(list: &str, words: &[&str]) -> Result<AccessChange, String> {
    let mut change = AccessChange {
        kind: "ip".into(),
        list: list.into(),
        dry_run: true,
        ..AccessChange::default()
    };
    let mut words = words.iter();
    while let Some(word) = words.next() {
        let mut value = || {
            let value = words.next();
            value
                .copied()
                .ok_or_else(|| format!("{word} needs a value"))
        };
        match *word {
            "--expires" => change.expires_hours = Some(hours(value()?)?),
            "--app" => change.app = Some(value()?.into()),
            // The rest of the line, because there are no quotes here.
            "--reason" => {
                let mut reason = value()?.to_owned();
                for word in words.by_ref() {
                    reason = reason + " " + word;
                }
                change.reason = reason;
            }
            option if option.starts_with('-') => {
                return Err(format!(
                    "unknown option {option}: --expires, --app, --reason"
                ));
            }
            address => change.values.push(address.into()),
        }
    }
    if change.values.is_empty() {
        return Err("type an IP address or CIDR".into());
    }
    Ok(change)
}

#[derive(Default)]
pub struct Palette {
    input: Input,
    error: String,
}

impl Screen for Palette {
    fn title(&self) -> String {
        "Command palette".into()
    }

    fn keys(&self) -> Keys {
        vec![("Enter", "run"), ("Esc", "close")]
    }

    fn overlay(&self) -> bool {
        true
    }

    fn typing(&self) -> bool {
        true
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        match key.code {
            KeyCode::Esc => cx.close(),
            KeyCode::Enter => match parse(self.input.text.trim()) {
                Err(error) => self.error = error,
                Ok(command) => {
                    cx.close();
                    match command {
                        Command::App(name) => cx.push(AppView::new(&name)),
                        // Needs a reason and an end.
                        Command::Mode(name, "off") => cx.push(apps::mode_form(name, "off")),
                        Command::Mode(name, mode) => {
                            cx.push(apps::change_mode(name, mode, "", None));
                        }
                        Command::Access(change) => cx.push(access::add(AccessChange {
                            own_address: own_address(),
                            ..*change
                        })),
                        Command::Event(id) => cx.push(EventView::new(&id)),
                        Command::Rule(id) => cx.push(RuleView::new(&id)),
                        Command::Go(section, tab) => cx.effects.push(Effect::Go(section, tab)),
                        Command::Reload => cx.push(server::reload()),
                        Command::Quit => cx.effects.push(Effect::Quit),
                    }
                }
            },
            _ => {
                self.error.clear();
                self.input.key(key);
            }
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let area = Rect {
            y: area.bottom().saturating_sub(2),
            height: 2,
            ..area
        };
        frame.render_widget(Clear, area);
        frame.buffer_mut().set_style(area, theme.base());
        let line = Rect { height: 1, ..area };
        self.input
            .draw(frame, line, theme.span(": ", Tone::Brand), true, theme);
        let hint = if self.error.is_empty() {
            theme.span(EXAMPLES, Tone::Muted)
        } else {
            theme.span(format!("✕ {}", clean(&self.error)), Tone::Bad)
        };
        frame.render_widget(
            hint,
            Rect {
                y: area.y + 1,
                ..line
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_commands() {
        assert_eq!(
            parse("app shop mode detect"),
            Ok(Command::Mode("shop".into(), "detect"))
        );
        assert_eq!(
            parse("event RKT-7F3A-91C2"),
            Ok(Command::Event("RKT-7F3A-91C2".into()))
        );
        assert_eq!(parse("doctor"), Ok(Command::Go(5, 1)));
        for wrong in [
            "",
            "app shop mode x",
            "ip block",
            "ip block --expires",
            "ip block 1.1.1.1 --x",
        ] {
            assert!(parse(wrong).is_err(), "{wrong}");
        }
        let Ok(Command::Access(change)) =
            parse("ip block 203.0.113.9 --expires 24h --reason vulnerability scanner")
        else {
            panic!("not understood");
        };
        assert_eq!((&*change.list, change.expires_hours), ("deny", Some(24)));
        assert_eq!(change.values, ["203.0.113.9"]);
        assert_eq!(change.reason, "vulnerability scanner");
    }
}
