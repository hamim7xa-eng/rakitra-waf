// SPDX-License-Identifier: AGPL-3.0-only
//! Splits SecLang text into directives and their arguments.

pub(crate) struct Directive {
    /// The line it starts on, from 1.
    pub line: usize,
    pub name: String,
    pub arguments: Vec<String>,
}

pub(crate) fn directives(text: &str) -> Vec<Result<Directive, (usize, String)>> {
    let mut found = Vec::new();
    let mut pending = String::new();
    let mut start = 0;
    for (number, line) in (1..).zip(text.lines()) {
        let line = line.trim_end();
        if pending.is_empty() {
            let trimmed = line.trim_start();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            start = number;
        }
        // A backslash at the end continues the line, unless it is escaped itself.
        let backslashes = line.len() - line.trim_end_matches('\\').len();
        if backslashes % 2 == 1 {
            pending.push_str(&line[..line.len() - 1]);
            continue;
        }
        pending.push_str(line);
        found.push(directive(start, &pending));
        pending.clear();
    }
    if !pending.is_empty() {
        found.push(directive(start, &pending));
    }
    found
}

fn directive(line: usize, text: &str) -> Result<Directive, (usize, String)> {
    let mut arguments = Vec::new();
    let mut rest = text.trim();
    while !rest.is_empty() {
        let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''));
        let mut argument = String::new();
        let mut used = None;
        let body = &rest[usize::from(quote.is_some())..];
        let mut characters = body.char_indices().peekable();
        while let Some((at, character)) = characters.next() {
            match (quote, character) {
                // Only the quote itself is unescaped, so that patterns keep their backslashes.
                (Some(end), '\\') => match characters.next() {
                    Some((_, next)) if next == end => argument.push(next),
                    Some((_, next)) => {
                        argument.push('\\');
                        argument.push(next);
                    }
                    None => argument.push('\\'),
                },
                (Some(end), _) if character == end => {
                    used = Some(at + 2);
                    break;
                }
                (None, _) if character.is_whitespace() => {
                    used = Some(at);
                    break;
                }
                _ => argument.push(character),
            }
        }
        let used = match used {
            Some(used) => used,
            None if quote.is_some() => return Err((line, "unclosed quote".into())),
            None => rest.len(),
        };
        arguments.push(argument);
        rest = rest[used..].trim_start();
    }
    if arguments.is_empty() {
        return Err((line, "empty line".into()));
    }
    let name = arguments.remove(0);
    Ok(Directive {
        line,
        name,
        arguments,
    })
}

/// Splits a list of actions at the commas that are not inside single quotes.
pub(crate) fn actions(text: &str) -> Vec<(String, String)> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut escaped = false;
    for character in text.chars() {
        match character {
            '\\' if !escaped => {
                escaped = true;
                current.push(character);
                continue;
            }
            '\'' if !escaped => quoted = !quoted,
            ',' if !quoted => {
                parts.push(std::mem::take(&mut current));
                continue;
            }
            _ => {}
        }
        escaped = false;
        current.push(character);
    }
    parts.push(current);
    parts
        .iter()
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .map(|part| {
            let (name, value) = part.split_once(':').unwrap_or((part, ""));
            let value = value.trim();
            let value = value
                .strip_prefix('\'')
                .and_then(|value| value.strip_suffix('\''))
                .unwrap_or(value);
            (name.trim().to_owned(), value.replace("\\'", "'"))
        })
        .collect()
}
