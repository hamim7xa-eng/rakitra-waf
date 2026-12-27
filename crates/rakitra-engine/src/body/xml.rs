// SPDX-License-Identifier: AGPL-3.0-only

use std::borrow::Cow;

use memchr::memmem;

use crate::decode::{html_reference, push_char};
use crate::input::{Collector, Problem, Source};

const MALFORMED: Problem = Problem::Malformed("xml");

/// Reports text, attributes and the document type. References to declared entities stay as they
/// are written: the declaration itself is what the XXE detector looks at.
pub(super) fn parse(collector: &mut Collector<'_>, input: &[u8]) -> Result<(), Problem> {
    let mut open: Vec<&[u8]> = Vec::new();
    let mut rest = input;
    while !rest.is_empty() {
        let end = memchr::memchr(b'<', rest).unwrap_or(rest.len());
        let (text, markup) = rest.split_at(end);
        if !text.trim_ascii().is_empty() {
            collector.node(&place(&open), references(text))?;
        }
        let Some(markup) = markup.strip_prefix(b"<") else {
            break;
        };
        rest = if let Some(data) = markup.strip_prefix(b"![CDATA[") {
            let (data, after) = until(data, b"]]>")?;
            collector.node(&place(&open), Cow::Borrowed(data))?;
            after
        } else if let Some(comment) = markup.strip_prefix(b"!--") {
            until(comment, b"-->")?.1
        } else if markup.first() == Some(&b'!') {
            let (declaration, after) = document_type(markup)?;
            let mut full = b"<".to_vec();
            full.extend_from_slice(declaration);
            collector.node("!DOCTYPE", Cow::Owned(full))?;
            after
        } else if markup.first() == Some(&b'?') {
            until(markup, b"?>")?.1
        } else if let Some(closing) = markup.strip_prefix(b"/") {
            open.pop().ok_or(MALFORMED)?;
            until(closing, b">")?.1
        } else {
            let length = markup
                .iter()
                .position(|byte| byte.is_ascii_whitespace() || matches!(byte, b'/' | b'>'))
                .ok_or(MALFORMED)?;
            let (name, attributes) = markup.split_at(length);
            if name.is_empty() {
                return Err(MALFORMED);
            }
            open.push(name);
            if open.len() > collector.limits.depth {
                return Err(Problem::Limit("depth"));
            }
            collector.name(Source::Body, name)?;
            let (empty, after) = read_attributes(collector, &place(&open), attributes)?;
            if empty {
                open.pop();
            }
            after
        };
    }
    if open.is_empty() {
        Ok(())
    } else {
        Err(MALFORMED)
    }
}

fn place(open: &[&[u8]]) -> String {
    open.last()
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .unwrap_or_default()
}

fn until<'a>(input: &'a [u8], end: &[u8]) -> Result<(&'a [u8], &'a [u8]), Problem> {
    let found = memmem::find(input, end).ok_or(MALFORMED)?;
    Ok((&input[..found], &input[found + end.len()..]))
}

/// Reads `!DOCTYPE …>` including an internal subset between brackets.
fn document_type(input: &[u8]) -> Result<(&[u8], &[u8]), Problem> {
    let mut quote = None;
    let mut subset = false;
    for (index, &byte) in input.iter().enumerate() {
        match (quote, byte) {
            (Some(open), _) if open == byte => quote = None,
            (Some(_), _) => {}
            (None, b'"' | b'\'') => quote = Some(byte),
            (None, b'[') => subset = true,
            (None, b']') => subset = false,
            (None, b'>') if !subset => return Ok((&input[..=index], &input[index + 1..])),
            _ => {}
        }
    }
    Err(MALFORMED)
}

/// Returns whether the element is empty (`<a/>`), and what follows it.
fn read_attributes<'a>(
    collector: &mut Collector<'_>,
    element: &str,
    input: &'a [u8],
) -> Result<(bool, &'a [u8]), Problem> {
    let mut rest = input;
    loop {
        rest = rest.trim_ascii_start();
        match rest {
            [b'>', after @ ..] => return Ok((false, after)),
            [b'/', b'>', after @ ..] => return Ok((true, after)),
            _ => {}
        }
        let equals = rest
            .iter()
            .position(|byte| matches!(byte, b'=' | b'>' | b'<'))
            .ok_or(MALFORMED)?;
        if rest[equals] != b'=' {
            return Err(MALFORMED);
        }
        let name = rest[..equals].trim_ascii();
        rest = rest[equals + 1..].trim_ascii_start();
        let (&quote, value) = rest.split_first().ok_or(MALFORMED)?;
        if !matches!(quote, b'"' | b'\'') {
            return Err(MALFORMED);
        }
        let (value, after) = until(value, &[quote])?;
        let place = format!("{element}@{}", String::from_utf8_lossy(name));
        collector.node(&place, references(value))?;
        rest = after;
    }
}

fn references(input: &[u8]) -> Cow<'_, [u8]> {
    if !input.contains(&b'&') {
        return Cow::Borrowed(input);
    }
    let mut output = Vec::with_capacity(input.len());
    let mut rest = input;
    while let Some((&byte, tail)) = rest.split_first() {
        if byte == b'&'
            && let Some((code, after)) = html_reference(tail)
        {
            push_char(&mut output, code);
            rest = after;
        } else {
            output.push(byte);
            rest = tail;
        }
    }
    Cow::Owned(output)
}
