// SPDX-License-Identifier: AGPL-3.0-only

use std::fmt::Write;

use super::{ADDRESS, Block, Document, Line, Look, PRODUCT};

/// Everything that Markdown could read as more than text.
fn escape(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' | '`' | '*' | '_' | '[' | ']' | '#' | '|' | '~' | '!' => safe.extend(['\\', c]),
            '<' => safe.push_str("&lt;"),
            '>' => safe.push_str("&gt;"),
            '&' => safe.push_str("&amp;"),
            _ => safe.push(c),
        }
    }
    safe
}

/// Text between backticks. It needs more of them than it contains itself.
fn code(text: &str) -> String {
    let longest = text
        .split(|c| c != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    let fence = "`".repeat(longest + 1);
    let space = if longest > 0 { " " } else { "" };
    // A table ends its cell at this sign, also inside of backticks.
    let text = text.replace('|', "\\|");
    format!("{fence}{space}{text}{space}{fence}")
}

fn inline(line: &Line) -> String {
    let parts = line.0.iter().map(|part| match part.look {
        Look::Plain => escape(&part.text),
        Look::Strong => format!("**{}**", escape(&part.text)),
        Look::Code => code(&part.text),
    });
    parts.collect()
}

fn row(cells: impl Iterator<Item = String>) -> String {
    format!("| {} |\n", cells.collect::<Vec<_>>().join(" | "))
}

pub(super) fn write(document: &Document) -> String {
    let language = document.language;
    let level = language.level(&document.level);
    let mut out = format!(
        "# {} {}\n\n**{}**\n",
        language.say("title"),
        document.id,
        language.fill("severity", &[("level", level)])
    );
    let head = |names: &[&str]| {
        let names = names.iter().map(|name| language.say(name).to_owned());
        row(names)
    };
    for block in &document.blocks {
        out.push('\n');
        match block {
            Block::Heading(text) => {
                let _ = writeln!(out, "## {text}");
            }
            Block::Subheading(text) => {
                let _ = writeln!(out, "### {text}");
            }
            Block::Text(line) => {
                let _ = writeln!(out, "{}", inline(line));
            }
            Block::Facts(facts) => {
                out.push_str(&head(&["fact", "value"]));
                out.push_str("|---|---|\n");
                for (name, value) in facts {
                    out.push_str(&row([(*name).to_owned(), inline(value)].into_iter()));
                }
            }
            Block::Chain(links) => {
                out.push_str(&head(&["stage", "column.requests", "column.result"]));
                out.push_str("|---|---|---|\n");
                for link in links {
                    let cells = [
                        link.name.to_owned(),
                        link.requests.to_string(),
                        link.state.text(language),
                    ];
                    out.push_str(&row(cells.into_iter()));
                }
            }
            Block::Table { columns, rows } => {
                out.push_str(&row(columns.iter().map(|column| column.name.to_owned())));
                let _ = writeln!(out, "|{}", "---|".repeat(columns.len()));
                for cells in rows {
                    out.push_str(&row(cells.iter().map(inline)));
                }
            }
            Block::Steps(steps) => {
                for (index, step) in steps.iter().enumerate() {
                    let _ = writeln!(out, "{}. {}", index + 1, inline(step));
                }
            }
        }
    }
    let link = format!("[{PRODUCT}]({ADDRESS})");
    let about = language.say("about");
    let made = language.fill("made", &[("product", &link), ("about", about)]);
    let _ = write!(out, "\n---\n\n{made}\n");
    out
}
