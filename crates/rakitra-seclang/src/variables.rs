// SPDX-License-Identifier: AGPL-3.0-only
//! The variables rules look at. They are read from the request once, decoded the way
//! ModSecurity does it, which is less than the built-in detectors decode.

use rakitra_engine::decode::{html_reference, push_char};
use rakitra_engine::{Request, Source};
use serde_json::Value;

use crate::transform::url_decode;

/// Values beyond this are not collected; the limits of the application refuse such requests.
const MOST_VALUES: usize = 2000;
const MOST_DEPTH: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Collection {
    Args,
    ArgsGet,
    ArgsPost,
    ArgsNames,
    ArgsGetNames,
    ArgsPostNames,
    ArgsCombinedSize,
    Headers,
    HeaderNames,
    Cookies,
    CookieNames,
    Files,
    FileNames,
    FilesCombinedSize,
    PartHeaders,
    Xml,
    Uri,
    UriRaw,
    Filename,
    Basename,
    Line,
    Method,
    Protocol,
    QueryString,
    Body,
    BodyLength,
    BodyProcessor,
    BodyError,
    StrictError,
    UnmatchedBoundary,
    RemoteAddr,
    UniqueId,
    Duration,
    Tx,
    MatchedVar,
    MatchedVarName,
    MatchedVars,
    MatchedVarsNames,
    /// Known, and always without values here.
    Absent,
}

impl Collection {
    pub fn named(name: &str) -> Option<Self> {
        Some(match name.to_ascii_uppercase().as_str() {
            "ARGS" => Self::Args,
            "ARGS_GET" => Self::ArgsGet,
            "ARGS_POST" => Self::ArgsPost,
            "ARGS_NAMES" => Self::ArgsNames,
            "ARGS_GET_NAMES" => Self::ArgsGetNames,
            "ARGS_POST_NAMES" => Self::ArgsPostNames,
            "ARGS_COMBINED_SIZE" => Self::ArgsCombinedSize,
            "REQUEST_HEADERS" => Self::Headers,
            "REQUEST_HEADERS_NAMES" => Self::HeaderNames,
            "REQUEST_COOKIES" => Self::Cookies,
            "REQUEST_COOKIES_NAMES" => Self::CookieNames,
            "FILES" => Self::Files,
            "FILES_NAMES" => Self::FileNames,
            "FILES_COMBINED_SIZE" => Self::FilesCombinedSize,
            "MULTIPART_PART_HEADERS" => Self::PartHeaders,
            "XML" => Self::Xml,
            "REQUEST_URI" => Self::Uri,
            "REQUEST_URI_RAW" => Self::UriRaw,
            "REQUEST_FILENAME" => Self::Filename,
            "REQUEST_BASENAME" => Self::Basename,
            "REQUEST_LINE" => Self::Line,
            "REQUEST_METHOD" => Self::Method,
            "REQUEST_PROTOCOL" => Self::Protocol,
            "QUERY_STRING" => Self::QueryString,
            "REQUEST_BODY" => Self::Body,
            "REQUEST_BODY_LENGTH" => Self::BodyLength,
            "REQBODY_PROCESSOR" => Self::BodyProcessor,
            "REQBODY_ERROR" => Self::BodyError,
            "MULTIPART_STRICT_ERROR" => Self::StrictError,
            "MULTIPART_UNMATCHED_BOUNDARY" => Self::UnmatchedBoundary,
            "REMOTE_ADDR" => Self::RemoteAddr,
            "UNIQUE_ID" => Self::UniqueId,
            "DURATION" => Self::Duration,
            "TX" => Self::Tx,
            "MATCHED_VAR" => Self::MatchedVar,
            "MATCHED_VAR_NAME" => Self::MatchedVarName,
            "MATCHED_VARS" => Self::MatchedVars,
            "MATCHED_VARS_NAMES" => Self::MatchedVarsNames,
            "IP" | "GLOBAL" | "SESSION" | "USER" | "RESOURCE" | "GEO" | "ENV" => Self::Absent,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Args | Self::ArgsGet | Self::ArgsPost => "ARGS",
            Self::ArgsNames | Self::ArgsGetNames | Self::ArgsPostNames => "ARGS_NAMES",
            Self::Headers => "REQUEST_HEADERS",
            Self::HeaderNames => "REQUEST_HEADERS_NAMES",
            Self::Cookies => "REQUEST_COOKIES",
            Self::CookieNames => "REQUEST_COOKIES_NAMES",
            Self::Files => "FILES",
            Self::FileNames => "FILES_NAMES",
            Self::Xml => "XML",
            Self::Uri | Self::UriRaw => "REQUEST_URI",
            Self::Filename => "REQUEST_FILENAME",
            Self::Body => "REQUEST_BODY",
            Self::Tx => "TX",
            _ => "REQUEST",
        }
    }

    /// Where in the request a match of this collection is, as events show it.
    pub fn source(self) -> Source {
        match self {
            Self::ArgsGet | Self::ArgsGetNames | Self::QueryString => Source::Query,
            Self::Args
            | Self::ArgsNames
            | Self::ArgsPost
            | Self::ArgsPostNames
            | Self::Body
            | Self::Xml => Source::Body,
            Self::Headers | Self::HeaderNames => Source::Header,
            Self::Cookies | Self::CookieNames => Source::Cookie,
            Self::Files | Self::PartHeaders => Source::File,
            Self::FileNames => Source::FileName,
            Self::Uri | Self::UriRaw | Self::Filename | Self::Basename | Self::Line => Source::Path,
            _ => Source::Request,
        }
    }
}

/// Splits `ARGS|!ARGS:/a|b/|TX:x` at the separators that are not inside a pattern.
pub(crate) fn split(list: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut inside = false;
    let mut previous = ' ';
    for (at, character) in list.char_indices() {
        match character {
            '/' if previous == ':' => inside = true,
            '/' if inside && previous != '\\' => inside = false,
            '|' | ',' if !inside => {
                parts.push(&list[start..at]);
                start = at + 1;
            }
            _ => {}
        }
        previous = character;
    }
    parts.push(&list[start..]);
    parts.retain(|part| !part.trim().is_empty());
    parts
}

pub(crate) struct Item {
    pub name: String,
    pub value: Vec<u8>,
}

fn item(name: impl Into<String>, value: impl Into<Vec<u8>>) -> Item {
    Item {
        name: name.into(),
        value: value.into(),
    }
}

#[derive(Default)]
pub(crate) struct Variables {
    pub query: Vec<Item>,
    pub body_arguments: Vec<Item>,
    pub headers: Vec<Item>,
    pub cookies: Vec<Item>,
    pub files: Vec<Item>,
    pub part_headers: Vec<Item>,
    pub xml: Vec<Item>,
    pub processor: &'static str,
    pub broken: bool,
    pub files_size: usize,
    pub uri: Vec<u8>,
    pub filename: Vec<u8>,
}

impl Variables {
    pub fn read(request: &Request<'_>) -> Self {
        let mut found = Self {
            filename: url_decode(request.path, false),
            uri: request.path.to_vec(),
            ..Self::default()
        };
        if let Some(query) = request.query {
            found.uri.push(b'?');
            found.uri.extend_from_slice(query);
            pairs(query, &mut found.query);
        }
        for (name, value) in request.headers {
            if found.headers.len() >= MOST_VALUES {
                break;
            }
            found.headers.push(item(*name, value.to_vec()));
            if name.eq_ignore_ascii_case("cookie") {
                for cookie in value.split(|byte| *byte == b';') {
                    let cookie = cookie.trim_ascii();
                    if cookie.is_empty() || found.cookies.len() >= MOST_VALUES {
                        continue;
                    }
                    let at = cookie.iter().position(|byte| *byte == b'=');
                    let (name, value) = cookie.split_at(at.unwrap_or(cookie.len()));
                    found.cookies.push(item(
                        String::from_utf8_lossy(name),
                        value.strip_prefix(b"=").unwrap_or(value),
                    ));
                }
            }
        }
        found.read_body(request);
        found
    }

    fn read_body(&mut self, request: &Request<'_>) {
        let kind = request
            .header("content-type")
            .map(String::from_utf8_lossy)
            .unwrap_or_default()
            .into_owned();
        let media = kind.split(';').next().unwrap_or_default().trim();
        let media = media.to_ascii_lowercase();
        if request.body.is_empty() {
            return;
        }
        if media == "application/x-www-form-urlencoded" {
            self.processor = "URLENCODED";
            pairs(request.body, &mut self.body_arguments);
        } else if media.starts_with("multipart/") {
            self.processor = "MULTIPART";
            self.multipart(request.body, &kind);
        } else if media.ends_with("json") {
            self.processor = "JSON";
            match serde_json::from_slice::<Value>(request.body) {
                Ok(value) => flatten(&value, "json", 0, &mut self.body_arguments),
                Err(_) => self.broken = true,
            }
        } else if media.ends_with("xml") {
            self.processor = "XML";
            self.xml = texts(request.body);
        }
    }

    fn multipart(&mut self, body: &[u8], kind: &str) {
        let boundary = kind.split(';').find_map(|part| {
            let (name, value) = part.split_once('=')?;
            name.trim()
                .eq_ignore_ascii_case("boundary")
                .then(|| value.trim().trim_matches('"'))
        });
        let Some(boundary) = boundary.filter(|boundary| !boundary.is_empty()) else {
            self.unreadable(body);
            return;
        };
        let mark = format!("--{boundary}").into_bytes();
        let mut parts = Vec::new();
        let mut start = None;
        let mut at = 0;
        while at + mark.len() <= body.len() {
            if body[at..].starts_with(&mark) {
                match start {
                    Some(from) => parts.push(&body[from..at]),
                    // Text before the first part is read by some parsers.
                    None if !body[..at].trim_ascii().is_empty() => self.unreadable(&body[..at]),
                    None => {}
                }
                at += mark.len();
                start = Some(at);
            } else {
                at += 1;
            }
        }
        // What follows the last delimiter, unless that one closed the body.
        match start {
            Some(from) if !body[from..].starts_with(b"--") => self.unreadable(&body[from..]),
            Some(_) => {}
            None => self.unreadable(body),
        }
        for part in parts.into_iter().take(MOST_VALUES) {
            self.part(part);
        }
    }

    /// What cannot be taken apart is inspected whole.
    fn unreadable(&mut self, content: &[u8]) {
        self.broken = true;
        self.body_arguments.push(item("", content));
    }

    /// Lines may end in `\r\n` or `\n`, as backends accept both.
    fn part(&mut self, part: &[u8]) {
        let mut rest = after_line_end(part);
        let mut name = String::new();
        let mut file = None;
        let mut headers = Vec::new();
        loop {
            let Some(end) = rest.iter().position(|byte| *byte == b'\n') else {
                self.unreadable(part);
                return;
            };
            let line = rest[..end].strip_suffix(b"\r").unwrap_or(&rest[..end]);
            rest = &rest[end + 1..];
            if line.is_empty() {
                break;
            }
            headers.push(line);
            let line = String::from_utf8_lossy(line);
            if line
                .to_ascii_lowercase()
                .starts_with("content-disposition:")
            {
                for setting in settings(&line).skip(1) {
                    let (key, value) = setting.split_once('=').unwrap_or((setting, ""));
                    let value = value.trim().trim_matches('"').to_owned();
                    match key.trim().to_ascii_lowercase().as_str() {
                        "name" => name = value,
                        "filename" | "filename*" => file = Some(value),
                        _ => {}
                    }
                }
            }
        }
        // Named after their part, which only `Content-Disposition` tells.
        self.part_headers
            .extend(headers.into_iter().map(|line| item(name.clone(), line)));
        // The last line break belongs to the delimiter.
        let content = rest.strip_suffix(b"\n").unwrap_or(rest);
        let content = content.strip_suffix(b"\r").unwrap_or(content);
        match file {
            Some(file) => {
                self.files_size += content.len();
                self.files.push(item(name, file.into_bytes()));
            }
            None => self.body_arguments.push(item(name, content)),
        }
    }
}

fn after_line_end(part: &[u8]) -> &[u8] {
    let part = part.strip_prefix(b"\r").unwrap_or(part);
    part.strip_prefix(b"\n").unwrap_or(part)
}

/// The pieces of a header between semicolons that are not inside quotes.
fn settings(line: &str) -> impl Iterator<Item = &str> {
    let mut quoted = false;
    let mut escaped = false;
    line.split(move |character| {
        let boundary = character == ';' && !quoted;
        if character == '"' && !escaped {
            quoted = !quoted;
        }
        escaped = character == '\\' && !escaped;
        boundary
    })
}

/// Splits `a=1&b=2`, decoding once.
fn pairs(input: &[u8], into: &mut Vec<Item>) {
    for pair in input.split(|byte| *byte == b'&') {
        if pair.is_empty() || into.len() >= MOST_VALUES {
            continue;
        }
        let at = pair.iter().position(|byte| *byte == b'=');
        let (name, value) = pair.split_at(at.unwrap_or(pair.len()));
        let name = url_decode(name, false);
        let value = url_decode(value.strip_prefix(b"=").unwrap_or(value), false);
        into.push(item(String::from_utf8_lossy(&name), value));
    }
}

fn flatten(value: &Value, name: &str, depth: usize, into: &mut Vec<Item>) {
    if depth > MOST_DEPTH || into.len() >= MOST_VALUES {
        return;
    }
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                flatten(value, &format!("{name}.{key}"), depth + 1, into);
            }
        }
        Value::Array(list) => {
            for (at, value) in list.iter().enumerate() {
                flatten(value, &format!("{name}.array_{at}"), depth + 1, into);
            }
        }
        Value::String(text) => into.push(item(name, text.as_bytes())),
        other => into.push(item(name, other.to_string())),
    }
}

/// The text and attribute values of an XML document, with references decoded as a backend reads
/// them. Entities are never expanded from outside.
fn texts(body: &[u8]) -> Vec<Item> {
    let mut found = Vec::new();
    let mut add = |value: &[u8]| {
        if !value.trim_ascii().is_empty() && found.len() < MOST_VALUES {
            // Spaces stay: rules look for them.
            found.push(item("", references(value)));
        }
    };
    let mut rest = body;
    while !rest.is_empty() {
        let end = position(rest, b"<").unwrap_or(rest.len());
        add(&rest[..end]);
        let markup = &rest[end..];
        if markup.is_empty() {
            break;
        }
        rest = if let Some(data) = markup.strip_prefix(b"<![CDATA[") {
            let end = position(data, b"]]>").unwrap_or(data.len());
            add(&data[..end]);
            data.get(end + 3..).unwrap_or_default()
        } else if let Some(comment) = markup.strip_prefix(b"<!--") {
            let end = position(comment, b"-->").unwrap_or(comment.len());
            comment.get(end + 3..).unwrap_or_default()
        } else {
            // A `>` between quotes does not end the tag.
            let mut quote = None;
            let mut at = 1;
            while let Some(&byte) = markup.get(at) {
                match quote {
                    Some((mark, from)) if mark == byte => {
                        add(&markup[from..at]);
                        quote = None;
                    }
                    Some(_) => {}
                    None if byte == b'"' || byte == b'\'' => quote = Some((byte, at + 1)),
                    None if byte == b'>' => break,
                    None => {}
                }
                at += 1;
            }
            if let Some((_, from)) = quote {
                add(&markup[from..]);
            }
            markup.get(at + 1..).unwrap_or_default()
        };
    }
    found
}

fn position(input: &[u8], wanted: &[u8]) -> Option<usize> {
    input
        .windows(wanted.len())
        .position(|window| window == wanted)
}

fn references(input: &[u8]) -> Vec<u8> {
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
    output
}
