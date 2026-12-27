// SPDX-License-Identifier: AGPL-3.0-only

use std::borrow::Cow;

use memchr::memmem;

use super::parameters;
use crate::input::{Collector, Problem, Source};

const MALFORMED: Problem = Problem::Malformed("multipart");

/// Reports text parts as fields, and files with their name and content.
///
/// Anything two parsers could read differently, such as a repeated `filename`, is malformed.
pub(super) fn parse(
    collector: &mut Collector<'_>,
    input: &[u8],
    boundary: &[u8],
) -> Result<(), Problem> {
    let mut delimiter = b"--".to_vec();
    delimiter.extend_from_slice(boundary);
    let finder = memmem::Finder::new(&delimiter);
    let mut rest = input;
    let first = finder.find(rest).ok_or(MALFORMED)?;
    if !rest[..first].trim_ascii().is_empty() {
        // Text before the first part is ignored by some parsers and read by others.
        collector.report(MALFORMED);
        collector.value(Source::Body, "", Cow::Borrowed(&rest[..first]));
    }
    rest = &rest[first + delimiter.len()..];
    loop {
        if let Some(after) = rest.strip_prefix(b"--") {
            if !after.trim_ascii().is_empty() {
                collector.report(MALFORMED);
                collector.value(Source::Body, "", Cow::Borrowed(after));
            }
            return Ok(());
        }
        let part = after_line_end(rest).ok_or(MALFORMED)?;
        let end = next_delimiter(part, &finder).ok_or(MALFORMED)?;
        read_part(collector, &part[..end])?;
        rest = &part[end..];
        let start = finder.find(rest).ok_or(MALFORMED)?;
        rest = &rest[start + delimiter.len()..];
    }
}

/// Start of the line break before the next delimiter. Delimiters only count at line starts.
fn next_delimiter(part: &[u8], finder: &memmem::Finder<'_>) -> Option<usize> {
    let mut from = 0;
    loop {
        let found = from + finder.find(&part[from..])?;
        match part[..found] {
            [.., b'\r', b'\n'] => return Some(found - 2),
            [.., b'\n'] => return Some(found - 1),
            [] => return Some(0),
            _ => from = found + 1,
        }
    }
}

fn after_line_end(input: &[u8]) -> Option<&[u8]> {
    let end = input.iter().position(|byte| *byte == b'\n')?;
    input[..end]
        .iter()
        .all(u8::is_ascii_whitespace)
        .then(|| &input[end + 1..])
}

fn read_part(collector: &mut Collector<'_>, part: &[u8]) -> Result<(), Problem> {
    let mut disposition = None;
    let mut rest = part;
    loop {
        let end = rest
            .iter()
            .position(|byte| *byte == b'\n')
            .ok_or(MALFORMED)?;
        let line = rest[..end].strip_suffix(b"\r").unwrap_or(&rest[..end]);
        rest = &rest[end + 1..];
        if line.is_empty() {
            break;
        }
        let colon = line
            .iter()
            .position(|byte| *byte == b':')
            .ok_or(MALFORMED)?;
        let (name, value) = (&line[..colon], &line[colon + 1..]);
        if name.eq_ignore_ascii_case(b"content-disposition") {
            if disposition.replace(value).is_some() {
                return Err(MALFORMED);
            }
        } else if name.eq_ignore_ascii_case(b"content-transfer-encoding")
            && ![&b"binary"[..], b"8bit", b"7bit"]
                .iter()
                .any(|known| value.trim_ascii().eq_ignore_ascii_case(known))
        {
            return Err(MALFORMED);
        }
    }

    let parameters = parameters(disposition.ok_or(MALFORMED)?);
    let get = |wanted: &str| {
        let mut values = parameters
            .iter()
            .filter(|(name, _)| name == wanted)
            .map(|(_, value)| value);
        match (values.next(), values.next()) {
            (_, Some(_)) => Err(MALFORMED),
            (value, None) => Ok(value),
        }
    };
    let name = String::from_utf8_lossy(get("name")?.ok_or(MALFORMED)?);
    collector.name(Source::Body, name.as_bytes())?;
    let plain = get("filename")?;
    // `filename*=UTF-8''name` takes precedence in some frameworks, so both are inspected.
    let extended = get("filename*")?;
    if plain.is_none() && extended.is_none() {
        return collector.parameter(Source::Body, &name, Cow::Borrowed(rest));
    }
    for file_name in [plain, extended].into_iter().flatten() {
        collector.parameter(Source::FileName, &name, Cow::Borrowed(file_name))?;
    }
    collector.file(&name, rest);
    Ok(())
}
