// SPDX-License-Identifier: AGPL-3.0-only
//! One file without scripts or anything from elsewhere, so that it can be sent by mail.

use std::fmt::Write;

use rakitra_client::level_name;

use super::{ABOUT, ADDRESS, Block, Document, Line, Look, PRODUCT, State};

const STYLE: &str = include_str!("report.css");
/// The symbol of the logo.
const SYMBOL: &str = r##"<svg width="34" height="24" viewBox="5 18 87 61" fill="#A64B00" aria-hidden="true"><path d="M41 78.4C41 58.6 57 42.5 76.8 42.5V56.9C65 56.9 55.3 66.5 55.3 78.4Z"/><path d="M5.2 78.4C5.2 58.6 21.2 42.5 41 42.5V56.9C29.1 56.9 19.5 66.5 19.5 78.4Z"/><path d="M76.8 56.9H91.2V78.4H76.8ZM76.8 32.4H91.2V42.5H76.8Z"/><path d="M5.2 18H76.8C84.8 18 91.2 24.5 91.2 32.4H5.2Z"/></svg>"##;

fn escape(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => safe.push_str("&amp;"),
            '<' => safe.push_str("&lt;"),
            '>' => safe.push_str("&gt;"),
            '"' => safe.push_str("&quot;"),
            '\'' => safe.push_str("&#39;"),
            _ => safe.push(c),
        }
    }
    safe
}

fn inline(line: &Line) -> String {
    let parts = line.0.iter().map(|part| {
        let text = escape(&part.text);
        match part.look {
            Look::Plain => text,
            Look::Strong => format!("<strong>{text}</strong>"),
            Look::Code => format!("<code>{text}</code>"),
        }
    });
    parts.collect()
}

fn block(out: &mut String, block: &Block) {
    // Writing to a string cannot fail.
    let _ = match block {
        Block::Heading(text) => writeln!(out, "<h2>{text}</h2>"),
        Block::Subheading(text) => writeln!(out, "<h3>{text}</h3>"),
        Block::Text(line) => writeln!(out, "<p>{}</p>", inline(line)),
        Block::Facts(facts) => {
            let rows = facts.iter().map(|(name, value)| {
                format!("<div><dt>{name}</dt><dd>{}</dd></div>", inline(value))
            });
            writeln!(out, "<dl>{}</dl>", rows.collect::<String>())
        }
        Block::Chain(links) => {
            let items = links.iter().map(|link| {
                let class = match link.state {
                    State::NotSeen => "none",
                    State::Blocked => "good",
                    State::NotBlocked(_) => "bad",
                };
                format!(
                    "<li class=\"{class}\"><b>{}</b><span>{}</span><i>{}</i></li>",
                    link.name,
                    link.requests,
                    link.state.text()
                )
            });
            writeln!(
                out,
                "<ol class=\"chain\" aria-label=\"Stages of the attack\">{}</ol>",
                items.collect::<String>()
            )
        }
        Block::Table { columns, rows } => {
            let head = columns
                .iter()
                .map(|column| format!("<th style=\"width:{}%\">{}</th>", column.share, column.name))
                .collect::<String>();
            let rows = rows.iter().map(|cells| {
                let cells = cells
                    .iter()
                    .map(|cell| format!("<td>{}</td>", inline(cell)));
                format!("<tr>{}</tr>\n", cells.collect::<String>())
            });
            writeln!(
                out,
                "<div class=\"wide\"><table><thead><tr>{head}</tr></thead><tbody>\n{}</tbody></table></div>",
                rows.collect::<String>()
            )
        }
        Block::Steps(steps) => {
            let items = steps
                .iter()
                .map(|step| format!("<li>{}</li>", inline(step)));
            writeln!(out, "<ol>{}</ol>", items.collect::<String>())
        }
    };
}

pub(super) fn write(document: &Document) -> String {
    let id = escape(&document.id);
    let level = level_name(&document.level);
    let mut out = format!(
        "<!doctype html>
<html lang=\"en\">
<head>
<meta charset=\"utf-8\">
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">
<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\">
<meta name=\"generator\" content=\"{PRODUCT}\">
<title>Incident report {id}</title>
<style>{STYLE}</style>
</head>
<body>
<main>
<header>
<p class=\"brand\">{SYMBOL}{PRODUCT}</p>
<h1>Incident report</h1>
<p class=\"id\"><code>{id}</code> <span class=\"level {}\">Severity: {level}</span></p>
</header>
",
        level.to_ascii_lowercase()
    );
    for item in &document.blocks {
        block(&mut out, item);
    }
    let _ = write!(
        out,
        "<footer>Made with <a href=\"https://{ADDRESS}\" rel=\"noreferrer\">{PRODUCT}</a>, {ABOUT}.</footer>
</main>
</body>
</html>
"
    );
    out
}
