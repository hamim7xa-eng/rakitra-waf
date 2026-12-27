// SPDX-License-Identifier: AGPL-3.0-only
//! Request body parsers (DT-02). They are lenient like the applications behind the WAF, never
//! expand entities, and stop at the limits of the [`Collector`].

mod json;
mod multipart;
mod protobuf;
mod xml;

use std::borrow::Cow;
use std::io::Read;

use crate::input::{Collector, Problem, Source};

/// Reports the values of a JSON document.
pub(crate) fn json(collector: &mut Collector<'_>, input: &[u8]) -> Result<(), Problem> {
    json::parse(collector, input)
}

/// Parses a body into fields according to its declared type, and its real one when they differ.
pub(crate) fn parse(collector: &mut Collector<'_>, body: &[u8], kind: &str, encoding: &str) {
    if body.is_empty() {
        return;
    }
    let body = match decompress(body, encoding, collector.limits.body_bytes) {
        Ok(body) => body,
        Err(problem) => return collector.report(problem),
    };
    let body = to_utf8(&body);
    let media = kind
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if let Some(charset) = parameter(kind, "charset")
        && !is_ascii_compatible(&charset)
    {
        collector.report(Problem::Malformed("charset"));
    }

    if media == "application/x-protobuf" || media.starts_with("application/grpc") {
        let result = protobuf::parse(collector, &body);
        return finish(collector, result, &body);
    }
    if media.starts_with("multipart/") {
        let result = match parameter(kind, "boundary").filter(|boundary| !boundary.is_empty()) {
            Some(boundary) => multipart::parse(collector, &body, boundary.as_bytes()),
            None => Err(Problem::Malformed("multipart")),
        };
        return finish(collector, result, &body);
    }
    if is_binary(&media) {
        return collector.file("", &body);
    }

    let first = body.trim_ascii_start().first().copied();
    let is_json = media.ends_with("json");
    let is_xml = media.ends_with("xml");
    let is_declared_form = media == "application/x-www-form-urlencoded";
    let start = collector.mark();
    let result = if is_json || matches!(first, Some(b'{' | b'[')) {
        json::parse(collector, &body).map_err(|problem| hide_guess(problem, is_json))
    } else if is_xml || first == Some(b'<') {
        xml::parse(collector, &body).map_err(|problem| hide_guess(problem, is_xml))
    } else {
        Err(Problem::Guess)
    };
    if result == Err(Problem::Guess) {
        collector.rewind(start);
        if is_declared_form || is_form(&body) {
            return collector.pairs(&body, Source::Body);
        }
    } else if is_declared_form && body.iter().any(|byte| matches!(byte, b'&' | b'=')) {
        // The application may read the form even though the body also is a document.
        collector.pairs(&body, Source::Body);
    }
    finish(collector, result, &body);
}

/// A body that only looked like JSON or XML is ordinary text, not a broken document.
fn hide_guess(problem: Problem, declared: bool) -> Problem {
    match problem {
        Problem::Malformed(_) if !declared => Problem::Guess,
        other => other,
    }
}

/// When parsing failed the application may still read something else, so inspect it all as text.
fn finish(collector: &mut Collector<'_>, result: Result<(), Problem>, body: &[u8]) {
    let Err(problem) = result else { return };
    let text = !matches!(problem, Problem::Limit(_));
    collector.report(problem);
    if text {
        collector.value(Source::Body, "", Cow::Borrowed(body));
        if is_form(body) {
            collector.pairs(body, Source::Body);
        }
    }
}

/// Whether the body starts like `name=value`.
fn is_form(body: &[u8]) -> bool {
    let end = body
        .iter()
        .position(|byte| matches!(byte, b'=' | b'&' | b'\n' | b' ' | b'<' | b'"'));
    end.is_some_and(|end| end > 0 && body[end] == b'=')
}

fn is_binary(media: &str) -> bool {
    ["image/", "audio/", "video/", "font/"]
        .iter()
        .any(|prefix| media.starts_with(prefix) && !media.ends_with("xml"))
        || matches!(
            media,
            "application/octet-stream" | "application/pdf" | "application/zip"
        )
}

fn is_ascii_compatible(charset: &str) -> bool {
    let charset = charset.to_ascii_lowercase();
    // Everything else can spell an attack in bytes that no detector would recognize.
    [
        "utf-8", "utf8", "us-ascii", "ascii", "utf-16", "utf-16le", "utf-16be",
    ]
    .contains(&charset.as_str())
        || charset.starts_with("iso-8859-")
        || charset.starts_with("windows-125")
}

fn decompress<'a>(body: &'a [u8], encoding: &str, limit: usize) -> Result<Cow<'a, [u8]>, Problem> {
    let reader: Box<dyn Read + '_> = match encoding.trim().to_ascii_lowercase().as_str() {
        "" | "identity" => return Ok(Cow::Borrowed(body)),
        "gzip" | "x-gzip" => Box::new(flate2::read::MultiGzDecoder::new(body)),
        "deflate" if body.first().is_some_and(|byte| byte & 0x0f == 8) => {
            Box::new(flate2::read::ZlibDecoder::new(body))
        }
        "deflate" => Box::new(flate2::read::DeflateDecoder::new(body)),
        _ => return Err(Problem::Limit("encoding")),
    };
    let mut output = Vec::new();
    let max = u64::try_from(limit).unwrap_or(u64::MAX).saturating_add(1);
    if reader.take(max).read_to_end(&mut output).is_err() {
        return Err(Problem::Limit("encoding"));
    }
    if output.len() > limit {
        return Err(Problem::Limit("body"));
    }
    Ok(Cow::Owned(output))
}

/// Converts UTF-16, which JSON and XML parsers accept, and drops a byte order mark.
fn to_utf8(body: &[u8]) -> Cow<'_, [u8]> {
    let (rest, big_endian) = match body {
        [0xef, 0xbb, 0xbf, rest @ ..] => return Cow::Borrowed(rest),
        [0xfe, 0xff, rest @ ..] => (rest, true),
        [0xff, 0xfe, rest @ ..] => (rest, false),
        [0, b'<' | b'{' | b'[', ..] => (body, true),
        [b'<' | b'{' | b'[', 0, ..] => (body, false),
        _ => return Cow::Borrowed(body),
    };
    let units = rest.as_chunks::<2>().0.iter().map(|pair| {
        if big_endian {
            u16::from_be_bytes([pair[0], pair[1]])
        } else {
            u16::from_le_bytes([pair[0], pair[1]])
        }
    });
    let text: String = char::decode_utf16(units)
        .map(|unit| unit.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect();
    Cow::Owned(text.into_bytes())
}

/// Value of a parameter in a header such as `multipart/form-data; boundary=x`.
fn parameter(header: &str, name: &str) -> Option<String> {
    parameters(header.as_bytes())
        .into_iter()
        .find(|(found, _)| found == name)
        .map(|(_, value)| String::from_utf8_lossy(&value).into_owned())
}

/// Splits `value; name=value; name="value"` into its parameters, with names in lower case.
fn parameters(header: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    let mut rest = header;
    while let Some(start) = rest.iter().position(|byte| *byte == b';') {
        rest = rest[start + 1..].trim_ascii_start();
        let Some(end) = rest.iter().position(|byte| matches!(byte, b'=' | b';')) else {
            break;
        };
        if rest[end] == b';' {
            rest = &rest[end..];
            continue;
        }
        let name = String::from_utf8_lossy(rest[..end].trim_ascii()).to_ascii_lowercase();
        rest = rest[end + 1..].trim_ascii_start();
        let mut value = Vec::new();
        if let Some(quoted) = rest.strip_prefix(b"\"") {
            let mut index = 0;
            while let Some(&byte) = quoted.get(index) {
                match (byte, quoted.get(index + 1)) {
                    (b'"', _) => break,
                    // Browsers do not escape backslashes in file names, so only quotes count.
                    (b'\\', Some(b'"')) => {
                        value.push(b'"');
                        index += 1;
                    }
                    _ => value.push(byte),
                }
                index += 1;
            }
            rest = quoted.get(index + 1..).unwrap_or_default();
        } else {
            let end = rest
                .iter()
                .position(|byte| *byte == b';')
                .unwrap_or(rest.len());
            value.extend_from_slice(rest[..end].trim_ascii_end());
            rest = &rest[end..];
        }
        found.push((name, value));
    }
    found
}
