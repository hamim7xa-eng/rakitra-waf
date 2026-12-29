// SPDX-License-Identifier: AGPL-3.0-only
//! Colors and statuses. A status always has a symbol and a text as well (UI-03), so that nothing
//! is lost without colors.

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Depth {
    /// `NO_COLOR`
    None,
    Sixteen,
    Indexed,
    True,
}

/// What a color means. The values are the dark tokens of the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Muted,
    Brand,
    Good,
    Attention,
    Bad,
    Note,
}

#[derive(Debug, Clone, Copy)]
pub struct Theme(Depth);

impl Theme {
    pub fn detect() -> Self {
        Self::choose(|name| std::env::var(name).unwrap_or_default())
    }

    fn choose(variable: impl Fn(&str) -> String) -> Self {
        let term = variable("TERM");
        // https://no-color.org: any value except an empty one.
        Self(if !variable("NO_COLOR").is_empty() || term == "dumb" {
            Depth::None
        } else if matches!(variable("COLORTERM").as_str(), "truecolor" | "24bit") {
            Depth::True
        } else if term.contains("256color") {
            Depth::Indexed
        } else {
            Depth::Sixteen
        })
    }

    #[cfg(test)]
    pub fn without_colors() -> Self {
        Self(Depth::None)
    }

    fn color(self, tone: Tone) -> Option<Color> {
        let (rgb, indexed, basic) = match tone {
            Tone::Plain => (0xf4_f5f8, 255, Color::Reset),
            Tone::Muted => (0xb4_b8c4, 250, Color::Reset),
            Tone::Brand => (0xff_9100, 208, Color::Yellow),
            Tone::Good => (0x86_e3ac, 115, Color::Green),
            Tone::Attention => (0xf8_d975, 222, Color::LightYellow),
            Tone::Bad => (0xff_a2a7, 217, Color::LightRed),
            Tone::Note => (0xa5_c9ff, 153, Color::LightBlue),
        };
        match self.0 {
            Depth::None => None,
            Depth::Sixteen => Some(basic),
            Depth::Indexed => Some(Color::Indexed(indexed)),
            Depth::True => Some(Color::from_u32(rgb)),
        }
    }

    pub fn style(self, tone: Tone) -> Style {
        self.color(tone)
            .map_or_else(Style::new, |color| Style::new().fg(color))
    }

    /// Everything that has no color of its own.
    pub fn base(self) -> Style {
        match self.0 {
            Depth::None | Depth::Sixteen => Style::new(),
            Depth::Indexed => self.style(Tone::Plain).bg(Color::Indexed(234)),
            Depth::True => self.style(Tone::Plain).bg(Color::from_u32(0x15_161a)),
        }
    }

    pub fn border(self) -> Style {
        match self.0 {
            Depth::None | Depth::Sixteen => Style::new().add_modifier(Modifier::DIM),
            Depth::Indexed => Style::new().fg(Color::Indexed(240)),
            // Lighter than on the panel, because the lines are thinner here.
            Depth::True => Style::new().fg(Color::from_u32(0x5a_5d68)),
        }
    }

    /// The row or field that keys apply to.
    pub fn selected(self) -> Style {
        match self.0 {
            Depth::None | Depth::Sixteen => Style::new().add_modifier(Modifier::REVERSED),
            Depth::Indexed => Style::new().bg(Color::Indexed(237)).bold(),
            Depth::True => Style::new().bg(Color::from_u32(0x3a_3c43)).bold(),
        }
    }

    pub fn heading(self) -> Style {
        self.style(Tone::Brand).bold()
    }
}

/// The same symbols and texts as on the panel.
pub fn badge(name: &str) -> (&'static str, Tone) {
    match name {
        "block" => ("● Protect", Tone::Good),
        "detect" => ("◐ Detect", Tone::Attention),
        "off" => ("○ Off", Tone::Muted),
        "offline" => ("✕ Offline", Tone::Bad),
        "blocked" => ("⊘ Blocked", Tone::Bad),
        "flagged" => ("⚑ Flagged", Tone::Attention),
        "allowed" => ("✓ Allowed now", Tone::Good),
        "active" => ("● Active", Tone::Good),
        "reset" => ("◐ Waiting", Tone::Attention),
        "disabled" => ("○ Disabled", Tone::Muted),
        "expired" => ("○ Expired", Tone::Muted),
        "revoked" => ("○ Revoked", Tone::Muted),
        "critical" => ("✕ Critical", Tone::Bad),
        "high" => ("▲ High", Tone::Bad),
        "medium" => ("⚠ Medium", Tone::Attention),
        "low" => ("○ Low", Tone::Muted),
        "ok" => ("✓ Passed", Tone::Good),
        "succeeded" => ("✓ Succeeded", Tone::Good),
        "refused" => ("✕ Refused", Tone::Attention),
        "denied" => ("⊘ Not permitted", Tone::Bad),
        "allow" => ("✓ Always let in", Tone::Good),
        "only" => ("◉ Only these get in", Tone::Note),
        "deny" => ("⊘ Blocked", Tone::Bad),
        _ => ("ℹ Info", Tone::Note),
    }
}

/// What a rule does, which is not the mode of an application.
pub fn rule_mode(mode: &str) -> (&'static str, Tone) {
    match mode {
        "block" => ("● Block", Tone::Good),
        "detect" => ("◐ Only record", Tone::Attention),
        _ => ("○ Off", Tone::Muted),
    }
}

impl Theme {
    pub fn rule_mode(self, mode: &str) -> Span<'static> {
        let (text, tone) = rule_mode(mode);
        self.span(text, tone)
    }

    pub fn badge(self, name: &str) -> Span<'static> {
        let (text, tone) = badge(name);
        self.span(text, tone)
    }

    pub fn span(self, text: impl Into<String>, tone: Tone) -> Span<'static> {
        Span::styled(text.into(), self.style(tone))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_terminal() {
        let choose = |set: &[(&str, &str)]| {
            let theme = Theme::choose(|name| {
                let found = set.iter().find(|(known, _)| *known == name);
                found
                    .map(|(_, value)| (*value).to_owned())
                    .unwrap_or_default()
            });
            theme.0
        };
        let full = [("TERM", "xterm-256color"), ("COLORTERM", "truecolor")];
        assert_eq!(choose(&[("TERM", "xterm")]), Depth::Sixteen);
        assert_eq!(choose(&[("TERM", "xterm-256color")]), Depth::Indexed);
        assert_eq!(choose(&[full[0], ("COLORTERM", "truecolor")]), Depth::True);
        assert_eq!(
            choose(&[("COLORTERM", "truecolor"), ("NO_COLOR", "1")]),
            Depth::None
        );
        assert_eq!(
            choose(&[("COLORTERM", "truecolor"), ("NO_COLOR", "")]),
            Depth::True
        );
    }
}
