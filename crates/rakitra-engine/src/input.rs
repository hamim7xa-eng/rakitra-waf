// SPDX-License-Identifier: AGPL-3.0-only
//! Splits a request into the values detectors look at.

use std::borrow::Cow;
use std::fmt;
use std::net::IpAddr;
use std::time::Instant;

use crate::body;
use crate::decode::{base64_text, normalize, unescape};

/// Values in JSON and XML are cheaper to send than form parameters, and ordinary documents have
/// many of them, so this many are allowed for each allowed parameter.
const NODES_PER_PARAMETER: usize = 20;
/// Values inside values, such as JSON in Base64 in a parameter, are followed this deep.
const MAX_NESTING: usize = 3;

/// The parts of a request that detectors look at, exactly as received (not decoded).
#[derive(Debug, Clone, Copy, Default)]
pub struct Request<'a> {
    pub method: &'a str,
    pub path: &'a [u8],
    pub query: Option<&'a [u8]>,
    pub headers: &'a [(&'a str, &'a [u8])],
    pub body: &'a [u8],
    /// The body was longer than the limit and is not in `body`.
    pub body_too_large: bool,
    pub client: Client<'a>,
}

/// What is known about the sender.
#[derive(Debug, Clone, Copy, Default)]
pub struct Client<'a> {
    pub ip: Option<IpAddr>,
    /// ISO 3166-1 code, such as `ID`.
    pub country: Option<&'a str>,
    pub asn: Option<u32>,
}

impl<'a> Request<'a> {
    pub fn header(&self, name: &str) -> Option<&'a [u8]> {
        self.headers
            .iter()
            .find(|(found, _)| found.eq_ignore_ascii_case(name))
            .map(|(_, value)| *value)
    }

    fn header_text(&self, name: &str) -> &'a str {
        self.header(name)
            .and_then(|value| std::str::from_utf8(value).ok())
            .unwrap_or_default()
    }
}

/// Limits of one request (DT-09, NF-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub url_bytes: usize,
    pub headers: usize,
    /// Size of a single header.
    pub header_bytes: usize,
    /// Query, form and cookie parameters together.
    pub parameters: usize,
    /// Nesting of JSON and XML.
    pub depth: usize,
    /// Largest body, also after decompression.
    pub body_bytes: usize,
    /// Everything in the body except uploaded files.
    pub text_bytes: usize,
    pub time: std::time::Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            url_bytes: 32 * 1024,
            headers: 100,
            header_bytes: 16 * 1024,
            parameters: 1000,
            depth: 32,
            body_bytes: 8 * 1024 * 1024,
            text_bytes: 1024 * 1024,
            // Long enough for the most text that is allowed, also on a slow processor.
            time: std::time::Duration::from_millis(250),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Path,
    Query,
    Header,
    Cookie,
    Body,
    FileName,
    File,
    /// The request as a whole, for limits and access lists.
    Request,
    Response,
}

/// Where in the request a detector matched. Never holds a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub source: Source,
    pub name: String,
}

impl Location {
    /// Names that do not look like names are left out, since they may be values (SC-04).
    pub fn new(source: Source, name: &str) -> Self {
        let name = if name.len() <= 100 && !is_unusual(name.as_bytes()) {
            name.to_owned()
        } else {
            "?".to_owned()
        };
        Self { source, name }
    }
}

impl Location {
    /// Reads what [`fmt::Display`] writes. Fails for hidden names, which fit more than one value.
    pub fn parse(text: &str) -> Option<Self> {
        let (source, name) = text.split_once(':').unwrap_or((text, ""));
        let source = match source {
            "path" => Source::Path,
            "query" => Source::Query,
            "header" => Source::Header,
            "cookie" => Source::Cookie,
            "body" => Source::Body,
            "filename" => Source::FileName,
            "file" => Source::File,
            "request" => Source::Request,
            "response" => Source::Response,
            _ => return None,
        };
        let location = Self::new(source, name);
        (location.name != "?").then_some(location)
    }
}

impl fmt::Display for Location {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let source = match self.source {
            Source::Path => "path",
            Source::Query => "query",
            Source::Header => "header",
            Source::Cookie => "cookie",
            Source::Body => "body",
            Source::FileName => "filename",
            Source::File => "file",
            Source::Request => "request",
            Source::Response => "response",
        };
        formatter.write_str(source)?;
        if !self.name.is_empty() {
            write!(formatter, ":{}", self.name)?;
        }
        Ok(())
    }
}

/// One value of the request.
#[derive(Debug)]
pub struct Field {
    pub location: Location,
    /// The decoded value, followed by other readings of it (HTML and script escapes, Base64).
    pub variants: Vec<Vec<u8>>,
    /// Encoded in more layers than are decoded.
    pub exhausted: bool,
}

impl Field {
    /// The value as the application most likely reads it.
    pub fn value(&self) -> &[u8] {
        self.variants.first().map(Vec::as_slice).unwrap_or_default()
    }
}

#[derive(Debug)]
pub struct File {
    pub location: Location,
    pub content: Vec<u8>,
}

/// Why a body could not be read completely.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Problem {
    Limit(&'static str),
    Malformed(&'static str),
    /// It is not of the type it was guessed to be.
    Guess,
}

/// A request split into values, ready for detectors.
#[derive(Debug)]
pub struct Inspection<'a> {
    pub request: &'a Request<'a>,
    pub fields: Vec<Field>,
    pub files: Vec<File>,
    /// Names of the limits that were exceeded.
    pub exceeded: Vec<&'static str>,
    /// Part of the request that is broken or ambiguous.
    pub malformed: Option<&'static str>,
    deadline: Instant,
}

impl<'a> Inspection<'a> {
    pub fn new(request: &'a Request<'a>, limits: &Limits) -> Self {
        let deadline = Instant::now() + limits.time;
        let mut collector = Collector::new(limits);
        collector.request(request);
        Self {
            request,
            fields: collector.fields,
            files: collector.files,
            exceeded: collector.exceeded,
            malformed: collector.malformed,
            deadline,
        }
    }

    /// Fails once the time limit of the request has passed.
    pub fn check_time(&self) -> Result<(), String> {
        if Instant::now() > self.deadline {
            return Err("time limit reached".into());
        }
        Ok(())
    }

    /// First value from one of `sources` for which `matches` holds in any reading.
    pub fn find(
        &self,
        sources: &[Source],
        matches: impl Fn(&Field, &[u8]) -> bool,
    ) -> Result<Option<crate::Match>, String> {
        for field in &self.fields {
            if !sources.contains(&field.location.source) {
                continue;
            }
            self.check_time()?;
            if field.variants.iter().any(|value| matches(field, value)) {
                return Ok(Some(crate::Match {
                    location: field.location.clone(),
                }));
            }
        }
        Ok(None)
    }
}

/// Gathers values while enforcing the limits.
pub(crate) struct Collector<'l> {
    pub(crate) limits: &'l Limits,
    fields: Vec<Field>,
    files: Vec<File>,
    exceeded: Vec<&'static str>,
    malformed: Option<&'static str>,
    parameters: usize,
    nodes: usize,
    text: usize,
    /// How many values this one is inside of.
    nesting: usize,
}

impl<'l> Collector<'l> {
    fn new(limits: &'l Limits) -> Self {
        Self {
            limits,
            fields: Vec::new(),
            files: Vec::new(),
            exceeded: Vec::new(),
            malformed: None,
            parameters: 0,
            nodes: 0,
            text: 0,
            nesting: 0,
        }
    }

    fn request(&mut self, request: &Request<'_>) {
        let query = request.query.unwrap_or_default();
        if request.path.len() + query.len() > self.limits.url_bytes {
            // Only as much as is allowed is inspected, so that the cost stays bounded.
            return self.report(Problem::Limit("url"));
        }
        self.value(Source::Path, "", Cow::Borrowed(request.path));
        self.pairs(query, Source::Query);
        if request.headers.len() > self.limits.headers {
            return self.report(Problem::Limit("headers"));
        }
        for (name, value) in request.headers {
            if value.len() > self.limits.header_bytes {
                self.report(Problem::Limit("header"));
            } else {
                self.header(name, value);
            }
        }
        if request.body_too_large || request.body.len() > self.limits.body_bytes {
            return self.report(Problem::Limit("body"));
        }
        body::parse(
            self,
            request.body,
            request.header_text("content-type"),
            request.header_text("content-encoding"),
        );
    }

    fn header(&mut self, name: &str, value: &[u8]) {
        let name = name.to_ascii_lowercase();
        match name.as_str() {
            "cookie" => {
                for cookie in value.split(|byte| *byte == b';') {
                    let (name, value) = split_pair(cookie.trim_ascii());
                    let name = String::from_utf8_lossy(name);
                    if let Err(problem) =
                        self.parameter(Source::Cookie, &name, Cow::Borrowed(value))
                    {
                        return self.report(problem);
                    }
                }
            }
            // The address of another page, whose parameters are inspected one by one.
            "referer" => {
                let query = value.iter().position(|byte| *byte == b'?');
                let (address, query) = value.split_at(query.unwrap_or(value.len()));
                self.value(Source::Header, &name, Cow::Borrowed(address));
                for pair in query.split(|byte| matches!(byte, b'?' | b'&')).take(100) {
                    let (_, value) = split_pair(pair);
                    self.add(Source::Header, &name, value, true);
                }
            }
            // Validated by the proxy, or not free text.
            "host"
            | "content-length"
            | "transfer-encoding"
            | "connection"
            | "date"
            | "if-modified-since"
            | "if-unmodified-since" => {}
            _ => self.value(Source::Header, &name, Cow::Borrowed(value)),
        }
    }

    /// Position to return to when a guess about the type of the body was wrong.
    pub(crate) fn mark(&self) -> (usize, usize, usize) {
        (self.fields.len(), self.nodes, self.text)
    }

    pub(crate) fn rewind(&mut self, (fields, nodes, text): (usize, usize, usize)) {
        self.fields.truncate(fields);
        self.nodes = nodes;
        self.text = text;
    }

    pub(crate) fn report(&mut self, problem: Problem) {
        match problem {
            Problem::Limit(name) if !self.exceeded.contains(&name) => self.exceeded.push(name),
            Problem::Malformed(part) => self.malformed = Some(part),
            Problem::Limit(_) | Problem::Guess => {}
        }
    }

    /// Splits `a=1&b=2`.
    pub(crate) fn pairs(&mut self, input: &[u8], source: Source) {
        for pair in input.split(|byte| *byte == b'&') {
            if pair.is_empty() {
                continue;
            }
            let (name, value) = split_pair(pair);
            let name = normalize(name, true).value;
            let result = self.name(source, &name).and_then(|()| {
                self.count_parameter(value.len(), source)?;
                self.add(source, &String::from_utf8_lossy(&name), value, true);
                Ok(())
            });
            if let Err(problem) = result {
                return self.report(problem);
            }
        }
    }

    /// A value the client chose the name of.
    pub(crate) fn parameter(
        &mut self,
        source: Source,
        name: &str,
        value: Cow<'_, [u8]>,
    ) -> Result<(), Problem> {
        self.count_parameter(value.len(), source)?;
        self.value(source, name, value);
        Ok(())
    }

    fn count_parameter(&mut self, length: usize, source: Source) -> Result<(), Problem> {
        self.parameters += 1;
        if self.parameters > self.limits.parameters {
            return Err(Problem::Limit("parameters"));
        }
        self.text(length, source)
    }

    /// A value inside a JSON or XML document.
    pub(crate) fn node(&mut self, place: &str, value: Cow<'_, [u8]>) -> Result<(), Problem> {
        self.nodes += 1;
        if self.nodes > self.limits.parameters.saturating_mul(NODES_PER_PARAMETER) {
            return Err(Problem::Limit("parameters"));
        }
        self.text(value.len(), Source::Body)?;
        self.value(Source::Body, place, value);
        Ok(())
    }

    /// Inspects a name like a value when it holds more than names usually do.
    pub(crate) fn name(&mut self, source: Source, name: &[u8]) -> Result<(), Problem> {
        if is_unusual(name) {
            self.text(name.len(), source)?;
            self.value(source, "?", Cow::Borrowed(name));
        }
        Ok(())
    }

    fn text(&mut self, length: usize, source: Source) -> Result<(), Problem> {
        if matches!(source, Source::Body | Source::FileName) {
            self.text += length;
            if self.text > self.limits.text_bytes {
                return Err(Problem::Limit("text"));
            }
        }
        Ok(())
    }

    /// Adds a value without counting it.
    pub(crate) fn value(&mut self, source: Source, name: &str, value: Cow<'_, [u8]>) {
        self.add(source, name, &value, false);
    }

    /// `form` values write a space as `+`.
    fn add(&mut self, source: Source, name: &str, value: &[u8], form: bool) {
        let decoded = normalize(value, form);
        let mut variants = vec![decoded.value.into_owned()];
        if let Some(unescaped) = unescape(&variants[0]) {
            variants.push(unescaped);
        }
        if self.nesting < MAX_NESTING {
            let nested = if source == Source::Path {
                // Applications read values from the segments of a path as well.
                let segments = variants[0].split(|byte| *byte == b'/');
                segments.flat_map(|value| self.nested(value)).collect()
            } else {
                self.nested(&variants[0])
            };
            variants.extend(nested);
        }
        self.fields.push(Field {
            location: Location::new(source, name),
            variants,
            exhausted: decoded.exhausted,
        });
    }

    /// Other values that are written inside this one, as Base64 or as a JSON document.
    fn nested(&self, value: &[u8]) -> Vec<Vec<u8>> {
        let mut inner = Self::new(self.limits);
        inner.nesting = self.nesting + 1;
        if let Some(hidden) = base64_text(value) {
            inner.add(Source::Body, "", &hidden, false);
        }
        let text = value.trim_ascii();
        if matches!(
            (text.first(), text.last()),
            (Some(b'{'), Some(b'}')) | (Some(b'['), Some(b']'))
        ) {
            // The whole value is inspected as text anyway, so a broken document is no loss.
            let _ = body::json(&mut inner, text);
        }
        inner
            .fields
            .into_iter()
            .flat_map(|field| field.variants)
            .collect()
    }

    pub(crate) fn file(&mut self, name: &str, content: &[u8]) {
        self.files.push(File {
            location: Location::new(Source::File, name),
            content: content.to_vec(),
        });
    }
}

fn split_pair(pair: &[u8]) -> (&[u8], &[u8]) {
    match pair.iter().position(|byte| *byte == b'=') {
        Some(index) => (&pair[..index], &pair[index + 1..]),
        None => (pair, &[]),
    }
}

fn is_unusual(name: &[u8]) -> bool {
    !name
        .iter()
        .all(|byte| byte.is_ascii_alphanumeric() || b"_-.[]$:@!".contains(byte))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inspect(kind: &str, body: &[u8], limits: &Limits, check: impl FnOnce(&Inspection<'_>)) {
        let headers = [("Content-Type", kind.as_bytes())];
        let request = Request {
            method: "POST",
            path: b"/",
            headers: &headers,
            body,
            ..Request::default()
        };
        check(&Inspection::new(&request, limits));
    }

    /// Fields of the body as `name=value`.
    fn fields(kind: &str, body: &[u8]) -> Vec<String> {
        let mut found = Vec::new();
        inspect(kind, body, &Limits::default(), |inspection| {
            assert!(inspection.exceeded.is_empty(), "{:?}", inspection.exceeded);
            found = inspection
                .fields
                .iter()
                .filter(|field| matches!(field.location.source, Source::Body | Source::FileName))
                .map(|field| {
                    let value = String::from_utf8_lossy(field.value());
                    format!("{}={value}", field.location.name)
                })
                .collect();
        });
        found
    }

    fn malformed(kind: &str, body: &[u8]) -> bool {
        let mut result = false;
        inspect(kind, body, &Limits::default(), |inspection| {
            result = inspection.malformed.is_some();
        });
        result
    }

    fn exceeded(kind: &str, body: &[u8], limits: &Limits) -> Vec<&'static str> {
        let mut result = Vec::new();
        inspect(kind, body, limits, |inspection| {
            result.clone_from(&inspection.exceeded);
        });
        result
    }

    const FORM: &str = "application/x-www-form-urlencoded";
    const JSON: &str = "application/json";
    const XML: &str = "application/xml";
    const MULTIPART: &str = "multipart/form-data; boundary=XX";

    #[test]
    fn reads_forms() {
        assert_eq!(
            fields(FORM, b"a=1+2&b=%3Cx%3E&&c"),
            ["a=1 2", "b=<x>", "c="]
        );
        assert_eq!(fields(FORM, b"<x>=1"), ["?=<x>", "?=1"]);
        assert_eq!(fields("", b"a=1"), ["a=1"]);
    }

    #[test]
    fn reads_json() {
        assert_eq!(
            fields(
                JSON,
                br#"{"a":"x\u003cy","b":[1,{"c":true}],"a":"2","e":""}"#
            ),
            ["a=x<y", "b[]=1", "b[].c=true", "a=2", "e="]
        );
        assert_eq!(fields(JSON, b"\"\\ud83d\\ude00\""), ["=\u{1f600}"]);
        assert_eq!(fields("text/plain", br#"{"a":"1"}"#), ["a=1"]);
        assert_eq!(fields(FORM, br#"{"a":"1"}"#), ["a=1"]);
        let utf16: Vec<u8> = "{\"a\":\"1\"}"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(fields(JSON, &utf16), ["a=1"]);
    }

    #[test]
    fn inspects_broken_json_as_text() {
        for body in [&br#"{"a":"1""#[..], b"{a:1}", b"[1,", br#"{"a" 1}"#] {
            assert!(malformed(JSON, body));
            assert!(
                fields(JSON, body)
                    .iter()
                    .any(|field| field.as_bytes().ends_with(body))
            );
        }
        // Not declared as JSON, so nothing is wrong with it.
        assert!(!malformed("text/plain", b"[draft] hello"));
        assert_eq!(fields("text/plain", b"[draft] hello"), ["=[draft] hello"]);
    }

    #[test]
    fn reads_xml() {
        assert_eq!(
            fields(
                XML,
                b"<?xml version='1.0'?><a x='1&lt;'><b>t&amp;u</b><c/><![CDATA[<i>]]></a>"
            ),
            ["a@x=1<", "b=t&u", "a=<i>"]
        );
        let doctype = b"<!DOCTYPE a [<!ENTITY x SYSTEM 'file:///etc/passwd'>]><a>&x;</a>";
        assert_eq!(
            fields(XML, doctype),
            [
                "!DOCTYPE=<!DOCTYPE a [<!ENTITY x SYSTEM 'file:///etc/passwd'>]>",
                "a=&x;"
            ]
        );
        assert!(malformed(XML, b"<a><b></b>"));
        assert!(malformed(XML, b"<a x=1></a>"));
    }

    #[test]
    fn reads_multipart() {
        let body = b"--XX\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\n1\r\n\
            --XX\r\nContent-Disposition: form-data; name=\"f\"; filename=\"x;y.php\"\r\n\
            Content-Type: text/plain\r\n\r\nline\r\n--XXnot a boundary? \r\n--XX--\r\n";
        // `--XX` at the start of a line always counts, so this content is ambiguous.
        assert!(malformed(MULTIPART, body));

        let body = b"--XX\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\n1\r\n\
            --XX\r\nContent-Disposition: form-data; name=\"f\"; filename=\"x;y.php\"\r\n\r\n\
            a --XX b\r\n--XX--\r\n";
        assert!(!malformed(MULTIPART, body));
        assert_eq!(fields(MULTIPART, body), ["a=1", "f=x;y.php"]);
        inspect(MULTIPART, body, &Limits::default(), |inspection| {
            assert_eq!(inspection.files.len(), 1);
            assert_eq!(inspection.files[0].content, b"a --XX b");
        });
    }

    #[test]
    fn ambiguous_multipart_is_malformed() {
        for (kind, body) in [
            (
                MULTIPART,
                &b"--XX\r\nContent-Disposition: form-data; name=\"f\"; filename=\"a.txt\"; \
                   filename=\"a.php\"\r\n\r\nx\r\n--XX--"[..],
            ),
            (
                MULTIPART,
                b"--XX\r\nContent-Disposition: form-data; name=\"f\"\r\n\r\nx",
            ),
            (MULTIPART, b"--XX\r\n\r\nx\r\n--XX--"),
            (MULTIPART, b"no boundary"),
            ("multipart/form-data", b"--XX\r\n"),
            (
                MULTIPART,
                b"--XX\r\nContent-Disposition: form-data; name=\"f\"\r\n\r\nx\r\n--XX--\r\nmore",
            ),
        ] {
            assert!(malformed(kind, body), "{}", String::from_utf8_lossy(body));
        }
    }

    #[test]
    fn unknown_charsets_are_malformed() {
        assert!(malformed("application/json; charset=ibm037", b"{}"));
        assert!(!malformed("application/json; charset=UTF-8", b"{}"));
    }

    #[test]
    fn follows_values_inside_values() {
        // {"a":"JTNDeCUzRQ=="} in Base64, whose value is `%3Cx%3E` in Base64.
        let body = b"a=eyJhIjoiSlRORGVDVXpSUT09In0%3D";
        inspect(FORM, body, &Limits::default(), |inspection| {
            let field = inspection.fields.last().unwrap();
            assert_eq!(field.location.to_string(), "body:a");
            assert!(field.variants.iter().any(|value| value == b"<x>"));
        });
    }

    #[test]
    fn follows_values_inside_path_segments() {
        let request = Request {
            path: b"/data/PHN2ZyBvbmxvYWQ9eD4/x",
            ..Request::default()
        };
        let limits = Limits::default();
        let inspection = Inspection::new(&request, &limits);
        let path = &inspection.fields[0];
        assert!(path.variants.iter().any(|value| value == b"<svg onload=x>"));
    }

    #[test]
    fn enforces_limits() {
        let limits = Limits {
            depth: 3,
            parameters: 2,
            text_bytes: 50,
            body_bytes: 200,
            ..Limits::default()
        };
        assert_eq!(exceeded(JSON, b"[[[[1]]]]", &limits), ["depth"]);
        assert!(exceeded(JSON, b"[[[1]]]", &limits).is_empty());
        assert_eq!(
            exceeded(XML, b"<a><a><a><a/></a></a></a>", &limits),
            ["depth"]
        );
        assert_eq!(exceeded(FORM, b"a=1&b=2&c=3", &limits), ["parameters"]);
        let many = format!("[{}1]", "1,".repeat(40));
        assert_eq!(exceeded(JSON, many.as_bytes(), &limits), ["parameters"]);
        let long = format!("a={}", "x".repeat(60));
        assert_eq!(exceeded(FORM, long.as_bytes(), &limits), ["text"]);
        assert_eq!(exceeded(FORM, &[b'x'; 201], &limits), ["body"]);
    }

    #[test]
    fn decompresses_within_the_limit() {
        use std::io::Write;
        let gzip = |content: &[u8]| {
            let mut encoder = flate2::write::GzEncoder::new(Vec::new(), Default::default());
            encoder.write_all(content).unwrap();
            encoder.finish().unwrap()
        };
        let check = |body: &[u8], encoding: &str| {
            let headers = [("content-encoding", encoding.as_bytes())];
            let request = Request {
                headers: &headers,
                body,
                ..Request::default()
            };
            let inspection = Inspection::new(&request, &Limits::default());
            let value = inspection
                .fields
                .iter()
                .find(|field| field.location.source == Source::Body)
                .map(|field| String::from_utf8_lossy(field.value()).into_owned());
            (value, inspection.exceeded)
        };
        assert_eq!(check(&gzip(b"a=1"), "gzip"), (Some("1".into()), vec![]));
        let bomb = gzip(&vec![b'0'; 9 * 1024 * 1024]);
        assert_eq!(check(&bomb, "gzip"), (None, vec!["body"]));
        assert_eq!(check(b"a=1", "gzip"), (None, vec!["encoding"]));
        assert_eq!(check(b"a=1", "br"), (None, vec!["encoding"]));
    }

    #[test]
    fn locations_do_not_show_values() {
        let secret = Location::new(Source::Body, r#"{"password":"x"}"#);
        assert_eq!(secret.to_string(), "body:?");
        assert_eq!(Location::new(Source::Query, "id").to_string(), "query:id");
        assert_eq!(Location::new(Source::Path, "").to_string(), "path");
    }

    /// Cheap stand-in for the fuzz targets: broken variants of valid input must not panic, and
    /// must finish within the limits.
    #[test]
    fn survives_damaged_input() {
        let seeds: [(&str, &[u8]); 4] = [
            (FORM, b"a=%25%u0041&b=\xc0\xae&%zz=+&c=\xef\xbc\x9c&d=%f"),
            (
                JSON,
                br#"{"a":["\ud83d\ude00\u00","\n",-1.5e3,{"b":null}],"c":"\\"}"#,
            ),
            (
                XML,
                b"<!DOCTYPE a [<!ENTITY x 'y'>]><a b='&#x41;'><![CDATA[x]]><!-- --><c/></a>",
            ),
            (
                MULTIPART,
                b"--XX\r\nContent-Disposition: form-data; name=\"a\"; filename=\"\\\"b\"\r\n\r\n\
                  x\r\n--XX\r\nContent-Disposition: form-data; name=c\r\n\r\ny\r\n--XX--\r\n",
            ),
        ];
        let mut state = 0x2545_f491_4f6c_dd1d_u64;
        let mut random = |below: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            usize::try_from(state % u64::try_from(below.max(1)).unwrap()).unwrap()
        };
        for (kind, seed) in seeds {
            for _ in 0..4000 {
                let mut body = seed.to_vec();
                for _ in 0..=random(4) {
                    let position = random(body.len());
                    match random(4) {
                        0 => body.truncate(position),
                        1 if !body.is_empty() => body[position] = random(256).to_le_bytes()[0],
                        2 if !body.is_empty() => {
                            body.remove(position);
                        }
                        _ => {
                            let copy = body[position..].to_vec();
                            body.extend(copy);
                        }
                    }
                }
                inspect(kind, &body, &Limits::default(), |_| {});
            }
        }
    }
}
