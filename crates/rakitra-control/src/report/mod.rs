// SPDX-License-Identifier: AGPL-3.0-only
//! Reports of an incident for people who do not use Rakitra WAF (EZ-14). `story` decides what it
//! says. The other files only decide how that looks, so every format says the same.

mod html;
mod letters;
mod markdown;
mod pdf;
mod story;
#[cfg(test)]
mod tests;
mod widths;
mod words;

use jiff::tz::TimeZone;
use rakitra_client::IncidentDetail;

pub(crate) use words::Language;

pub(crate) const PRODUCT: &str = "Rakitra WAF";
pub(crate) const ADDRESS: &str = "https://waf.rakitra.app";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Pdf,
    Html,
    Markdown,
}

impl Format {
    pub fn parse(name: &str) -> Option<Self> {
        [Self::Pdf, Self::Html, Self::Markdown]
            .into_iter()
            .find(|format| format.extension() == name)
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Html => "html",
            Self::Markdown => "md",
        }
    }

    pub fn content_type(self) -> &'static str {
        match self {
            Self::Pdf => "application/pdf",
            Self::Html => "text/html; charset=utf-8",
            Self::Markdown => "text/markdown; charset=utf-8",
        }
    }
}

/// What a report is about.
pub(crate) struct Subject {
    pub detail: IncidentDetail,
    /// Applications that only record attacks, or do not look at all.
    pub recording: Vec<String>,
    pub author: String,
    pub made: i64,
    /// Times are written for this place.
    pub zone: TimeZone,
    pub language: Language,
    pub kept_days: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    Plain,
    Strong,
    /// Text that a visitor or a machine chose.
    Code,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Part {
    text: String,
    look: Look,
}

/// Text with a few looks. The formats escape it, so it can hold anything.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Line(Vec<Part>);

impl Line {
    fn with(mut self, text: &str, look: Look) -> Self {
        // Visitors choose some of it, and must not make up lines or change the direction.
        let text = rakitra_client::text::printable(text.as_bytes());
        let text = text.replace(['\n', '\t'], " ");
        if !text.is_empty() {
            self.0.push(Part { text, look });
        }
        self
    }

    fn plain(self, text: &str) -> Self {
        self.with(text, Look::Plain)
    }

    fn strong(self, text: &str) -> Self {
        self.with(text, Look::Strong)
    }

    fn code(self, text: &str) -> Self {
        /// Longer ones say nothing more, and make the table hard to read.
        const LONGEST: usize = 160;
        let mut short: String = text.chars().take(LONGEST).collect();
        if short.len() < text.len() {
            short.push('…');
        }
        self.with(&short, Look::Code)
    }
}

impl From<&str> for Line {
    fn from(text: &str) -> Self {
        Self::default().plain(text)
    }
}

impl From<String> for Line {
    fn from(text: String) -> Self {
        Self::from(&*text)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    NotSeen,
    Blocked,
    /// How many.
    NotBlocked(u64),
}

impl State {
    fn text(self, language: Language) -> String {
        match self {
            Self::NotSeen => language.say("state.none").into(),
            Self::Blocked => language.say("state.blocked").into(),
            Self::NotBlocked(count) => language.count("state.passed", count, &[]),
        }
    }
}

/// One stage in the picture of the chain.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Link {
    name: &'static str,
    requests: u64,
    state: State,
}

struct Column {
    name: &'static str,
    /// Its part of the width.
    share: u16,
}

enum Block {
    Heading(&'static str),
    Subheading(&'static str),
    Text(Line),
    Facts(Vec<(&'static str, Line)>),
    Chain(Vec<Link>),
    Table {
        columns: Vec<Column>,
        rows: Vec<Vec<Line>>,
    },
    /// Things to do, in order.
    Steps(Vec<Line>),
}

struct Document {
    language: Language,
    id: String,
    /// `critical`, `high`, `medium`, or `low`.
    level: String,
    blocks: Vec<Block>,
}

pub(crate) fn write(subject: &Subject, format: Format) -> Vec<u8> {
    let document = story::tell(subject);
    match format {
        Format::Pdf => pdf::write(&document),
        Format::Html => html::write(&document).into_bytes(),
        Format::Markdown => markdown::write(&document).into_bytes(),
    }
}
