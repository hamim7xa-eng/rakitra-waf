// SPDX-License-Identifier: AGPL-3.0-only
//! Copies of requests without their secrets, for replay (SC-04).
//!
//! The rest stays as it was received, because rules have to find the same things in it.

use super::Masker;
use crate::decode::{percent_decode, unescape};
use crate::input::{Inspection, Limits, Request, Source};

/// Takes the place of a secret. Only letters, so that it means nothing in any language.
pub const MASKED: &str = "REDACTED";
/// Shorter values are not recognised as tokens.
const TOKEN_LENGTH: usize = 20;
/// Longest name that is looked up.
const NAME_LENGTH: usize = 200;

/// A request that is safe to store.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recorded {
    /// Path and query.
    pub target: Vec<u8>,
    pub headers: Vec<(String, Vec<u8>)>,
    /// `None` when there was a body that cannot be masked reliably.
    pub body: Option<Vec<u8>>,
}

impl Masker {
    /// Text of any kind without the values that have a secret name, and without tokens.
    pub fn hide(&self, text: &str) -> String {
        String::from_utf8_lossy(&self.text(text.as_bytes())).into_owned()
    }

    /// Copies a request without passwords, tokens and cookies.
    pub fn record(&self, request: &Request<'_>, limits: &Limits) -> Recorded {
        let headers = request
            .headers
            .iter()
            .map(|(name, value)| ((*name).to_owned(), self.header(name, value)))
            .collect();
        let mut recorded = Recorded {
            target: self.target(request.path, request.query),
            headers,
            body: self.body(request),
        };
        // The parser of the engine has the last word on what is a password.
        if self.reveals(request, &recorded, limits, Source::Body) {
            recorded.body = None;
        }
        if self.reveals(request, &recorded, limits, Source::Query) {
            recorded.target = tokens(request.path);
            recorded.target.push(b'?');
            recorded.target.extend_from_slice(MASKED.as_bytes());
        }
        recorded
    }

    fn reveals(
        &self,
        request: &Request<'_>,
        recorded: &Recorded,
        limits: &Limits,
        source: Source,
    ) -> bool {
        let headers: Vec<_> = recorded
            .headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_slice()))
            .collect();
        let (path, query) = split(&recorded.target);
        let copy = Request {
            path,
            query,
            headers: &headers,
            body: recorded.body.as_deref().unwrap_or_default(),
            ..*request
        };
        let inspection = Inspection::new(&copy, limits);
        let hidden = |value: &Vec<u8>| value.is_empty() || value == MASKED.as_bytes();
        (source == Source::Body && !inspection.files.is_empty())
            || inspection.fields.iter().any(|field| {
                field.location.source == source
                    && self.is_secret_name(field.location.name.as_bytes())
                    && !field.variants.iter().all(hidden)
            })
    }

    fn target(&self, path: &[u8], query: Option<&[u8]>) -> Vec<u8> {
        let mut target = tokens(path);
        if let Some(query) = query {
            target.push(b'?');
            target.extend(self.pairs(query));
        }
        target
    }

    fn header(&self, name: &str, value: &[u8]) -> Vec<u8> {
        if name.eq_ignore_ascii_case("cookie") {
            let hide = |cookie: &[u8]| {
                let name = cookie.iter().position(|byte| *byte == b'=');
                let mut hidden = name.map_or(Vec::new(), |end| tokens(&cookie[..=end]));
                hidden.extend_from_slice(MASKED.as_bytes());
                hidden
            };
            let cookies: Vec<_> = value.split(|byte| *byte == b';').map(hide).collect();
            return cookies.join(&b';');
        }
        if self.is_secret_name(name.as_bytes()) {
            return MASKED.into();
        }
        match split(value) {
            (address, Some(query)) if name.eq_ignore_ascii_case("referer") => {
                self.target(address, Some(query))
            }
            _ => self.text(value),
        }
    }

    fn body(&self, request: &Request<'_>) -> Option<Vec<u8>> {
        if request.body_too_large {
            return None;
        }
        // Compressed and binary content would have to be understood first.
        if request.header("content-encoding").is_some() || request.body.contains(&0) {
            return request.body.is_empty().then(Vec::new);
        }
        let kind = request.header("content-type").unwrap_or_default();
        let form = kind
            .to_ascii_lowercase()
            .starts_with(b"application/x-www-form-urlencoded");
        Some(if form {
            self.pairs(request.body)
        } else {
            self.text(request.body)
        })
    }

    /// `a=1&b=2`, which stays encoded as it was.
    fn pairs(&self, input: &[u8]) -> Vec<u8> {
        let mut output = Vec::with_capacity(input.len());
        for pair in input.split_inclusive(|byte| *byte == b'&') {
            let (pair, end) = match pair.split_last() {
                Some((b'&', pair)) => (pair, &b"&"[..]),
                _ => (pair, &b""[..]),
            };
            match pair.iter().position(|byte| *byte == b'=') {
                Some(equals) => {
                    let (name, value) = (&pair[..equals], &pair[equals + 1..]);
                    output.extend(tokens(name));
                    output.push(b'=');
                    if self.is_secret_name(name) && !value.is_empty() {
                        output.extend_from_slice(MASKED.as_bytes());
                    } else {
                        output.extend(self.value(value));
                    }
                }
                None => output.extend(self.value(pair)),
            }
            output.extend_from_slice(end);
        }
        output
    }

    /// An encoded value. It only changes when there is a secret inside, for example in JSON.
    fn value(&self, value: &[u8]) -> Vec<u8> {
        let decoded = percent_decode(value, 3);
        if decoded.exhausted {
            return MASKED.into();
        }
        let masked = self.text(&decoded.value);
        if masked == *decoded.value {
            return value.to_vec();
        }
        let mut output = Vec::with_capacity(masked.len());
        for byte in masked {
            // A `+` is still the encoded space it was in the input.
            if byte.is_ascii_alphanumeric() || b"-_.~+".contains(&byte) {
                output.push(byte);
            } else {
                output.extend_from_slice(format!("%{byte:02X}").as_bytes());
            }
        }
        output
    }

    /// Any other text, such as JSON, XML, multipart or a header. Names are recognised by what
    /// follows them, so that broken and nested documents are masked as well.
    fn text(&self, input: &[u8]) -> Vec<u8> {
        let mut output = Vec::with_capacity(input.len());
        let mut position = 0;
        while position < input.len() {
            let rest = &input[position..];
            let secret = self
                .quoted_name(rest)
                .or_else(|| self.plain_name(rest))
                .or_else(|| self.element(rest));
            if let Some((start, end)) = secret {
                output.extend_from_slice(&rest[..start]);
                output.extend_from_slice(MASKED.as_bytes());
                position += end.max(start).max(1);
                continue;
            }
            // Names are only read from their beginning.
            let length = rest.iter().take_while(|byte| is_name(**byte)).count();
            let length = length.max(1);
            output.extend_from_slice(&rest[..length]);
            position += length;
        }
        tokens(&output)
    }

    /// `"password": …`, also inside a string, where the quotes are escaped. Returns the range of
    /// the value.
    fn quoted_name(&self, input: &[u8]) -> Option<(usize, usize)> {
        let open = quote(input)?;
        let near = &input[open..input.len().min(open + NAME_LENGTH)];
        let length = closing(near, open)?;
        let name = &input[open..open + length];
        // It may have fewer backslashes than the opening one.
        let after = open + length + quote(&input[open + length..])?;
        let start = separator(&input[after..], b":")? + after;
        let readable = unescape(name);
        let secret =
            self.is_secret_name(name) || readable.is_some_and(|name| self.is_secret_name(&name));
        secret.then(|| value_range(input, start)).flatten()
    }

    /// `password=…` and `password: …`.
    fn plain_name(&self, input: &[u8]) -> Option<(usize, usize)> {
        let length = input
            .iter()
            .take(NAME_LENGTH + 1)
            .take_while(|byte| is_name(**byte))
            .count();
        if length == 0 || length > NAME_LENGTH {
            return None;
        }
        let name = &input[..length];
        let start = separator(&input[length..], b":=")? + length;
        if self.is_secret_name(name) {
            return value_range(input, start);
        }
        // `Content-Disposition: form-data; name="password"`, an empty line, and the value.
        if name.eq_ignore_ascii_case(b"name") {
            let open = quote(&input[start..])?;
            let value = &input[start + open..];
            let end = closing(&value[..value.len().min(NAME_LENGTH)], open)?;
            if self.is_secret_name(&value[..end]) {
                let head = &value[end..value.len().min(end + 1000)];
                let blank = memchr::memmem::find(head, b"\r\n\r\n")? + 4;
                let first = start + open + end + blank;
                let length = memchr::memmem::find(&input[first..], b"\r\n--");
                return Some((first, first + length.unwrap_or(input.len() - first)));
            }
        }
        None
    }

    /// `<password>…</password>`
    fn element(&self, input: &[u8]) -> Option<(usize, usize)> {
        let input_name = input.strip_prefix(b"<")?;
        let length = input_name
            .iter()
            .take(NAME_LENGTH)
            .take_while(|byte| is_name(**byte) || **byte == b':')
            .count();
        if length == 0 || !self.is_secret_name(&input_name[..length]) {
            return None;
        }
        let start = memchr::memchr(b'>', &input[..input.len().min(1000)])? + 1;
        let content = &input[start..];
        // CDATA may hold anything, so it is masked up to its own end.
        let length = if content.starts_with(b"<![CDATA[") {
            memchr::memmem::find(content, b"]]>").map(|end| end + 3)
        } else {
            memchr::memchr(b'<', content)
        };
        Some((start, start + length.unwrap_or(content.len())))
    }
}

fn is_name(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"_-.[]$@%".contains(&byte) || byte >= 0x80
}

/// Length of an opening quote with the backslashes before it.
fn quote(input: &[u8]) -> Option<usize> {
    let slashes = input
        .iter()
        .take(16)
        .take_while(|byte| **byte == b'\\')
        .count();
    matches!(input.get(slashes), Some(b'"' | b'\'')).then_some(slashes + 1)
}

/// Where the string ends that a quote of length `open` started. `input` begins after that quote.
fn closing(input: &[u8], open: usize) -> Option<usize> {
    let mut slashes = 0;
    for (index, byte) in input.iter().enumerate() {
        match byte {
            b'\\' => slashes += 1,
            b'"' | b'\'' if slashes < open => return Some(index - slashes),
            _ => slashes = 0,
        }
    }
    None
}

/// Skips spaces around one of `signs`. Returns where the value starts.
fn separator(input: &[u8], signs: &[u8]) -> Option<usize> {
    let spaces = |input: &[u8]| {
        input
            .iter()
            .take(100)
            .take_while(|byte| byte.is_ascii_whitespace())
            .count()
    };
    let before = spaces(input);
    let sign = input.get(before)?;
    signs
        .contains(sign)
        .then(|| before + 1 + spaces(&input[before + 1..]))
}

/// The value that starts at `start`, without its quotes.
fn value_range(input: &[u8], start: usize) -> Option<(usize, usize)> {
    let value = &input[start..];
    if let Some(open) = quote(value) {
        let length = closing(&value[open..], open).unwrap_or(value.len() - open);
        return (length > 0).then_some((start + open, start + open + length));
    }
    if matches!(value.first(), Some(b'{' | b'[')) {
        let mut depth = 0u32;
        let mut position = 0;
        while let Some(byte) = value.get(position) {
            match byte {
                b'{' | b'[' => depth += 1,
                b'}' | b']' => depth -= 1,
                _ => {
                    if let Some(open) = quote(&value[position..]) {
                        let text = &value[position + open..];
                        let length = closing(text, open)
                            .map_or(text.len(), |end| end + quote(&text[end..]).unwrap_or(1));
                        position += open + length;
                        continue;
                    }
                }
            }
            position += 1;
            if depth == 0 {
                break;
            }
        }
        return Some((start, start + position));
    }
    let length = value
        .iter()
        .take_while(|byte| !b"&,;}])<\"'\r\n".contains(byte))
        .count();
    (length > 0).then_some((start, start + length))
}

/// Replaces everything that looks like a random token, whatever its name is.
fn tokens(input: &[u8]) -> Vec<u8> {
    let mut output = Vec::with_capacity(input.len());
    let mut rest = input;
    while !rest.is_empty() {
        let length = rest
            .iter()
            .take_while(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
            .count();
        let (part, after) = rest.split_at(length);
        if is_token(part) {
            output.extend_from_slice(MASKED.as_bytes());
        } else {
            output.extend_from_slice(part);
        }
        let next = after.len().min(1);
        output.extend_from_slice(&after[..next]);
        rest = &after[next..];
    }
    output
}

/// Long and random. Words joined by dashes, as in the address of an article, are not.
fn is_token(part: &[u8]) -> bool {
    if part.len() < TOKEN_LENGTH {
        return false;
    }
    let mixes = |part: &[u8]| {
        part.iter().any(u8::is_ascii_digit) && part.iter().any(u8::is_ascii_alphabetic)
    };
    let cases = part.iter().any(u8::is_ascii_uppercase) && part.iter().any(u8::is_ascii_lowercase);
    let uuid = part.len() == 36
        && part.iter().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                *byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        });
    uuid || (mixes(part) && cases)
        || part
            .split(|byte| matches!(byte, b'-' | b'_'))
            .any(|run| run.len() >= TOKEN_LENGTH && mixes(run))
}

fn split(target: &[u8]) -> (&[u8], Option<&[u8]>) {
    match target.iter().position(|byte| *byte == b'?') {
        Some(index) => (&target[..index], Some(&target[index + 1..])),
        None => (target, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(kind: &str, target: &str, headers: &[(&str, &str)], body: &str) -> Recorded {
        let (path, query) = split(target.as_bytes());
        let mut list = vec![("content-type", kind.as_bytes())];
        list.extend(
            headers
                .iter()
                .map(|(name, value)| (*name, value.as_bytes())),
        );
        let request = Request {
            method: "POST",
            path,
            query,
            headers: &list,
            body: body.as_bytes(),
            ..Request::default()
        };
        Masker::new(&["national_id".into()]).record(&request, &Limits::default())
    }

    fn body(kind: &str, body: &str) -> Option<String> {
        let recorded = record(kind, "/", &[], body);
        recorded.body.map(|body| String::from_utf8(body).unwrap())
    }

    /// Anyone can send this, and a panic here would lose the events that wait to be written.
    #[test]
    fn quotes_that_do_not_belong_together_are_read() {
        let masker = Masker::new(&[]);
        for text in [
            r#"\"a""#,
            r#"\"password""#,
            r#"\\"a\""#,
            r#"password: [\"a""#,
            r#"password: {\'a'"#,
        ] {
            assert!(!masker.hide(text).is_empty(), "{text}");
        }
        assert_eq!(masker.hide(r#"\"password": x"#), "\\\"password\": REDACTED");
        // Every short text of the characters that mean something.
        let signs = ["\\", "\"", "'", "a", ":", "[", "]", "password", "name", "="];
        let mut texts = vec![String::new()];
        for _ in 0..5 {
            texts = texts
                .iter()
                .flat_map(|text| signs.map(|sign| format!("{text}{sign}")))
                .collect();
            for text in &texts {
                masker.hide(text);
            }
        }
    }

    #[test]
    fn no_secret_survives() {
        const JSON: &str = "application/json";
        const FORM: &str = "application/x-www-form-urlencoded";
        for (kind, text) in [
            (FORM, "user=a&password=SECRET&x=1"),
            (FORM, "user%5Bpass%77ord%5D=SECRET"),
            (FORM, "data=%7B%22password%22%3A%22SECRET%22%7D"),
            (FORM, "data=%257B%2522token%2522%253A%2522SECRET%2522%257D"),
            (JSON, r#"{"password":"SECRET","x":1}"#),
            (JSON, r#"{"password" : "RAH\"ASIA"}"#),
            (JSON, r#"{"pass\u0077ord":"SECRET"}"#),
            (JSON, r#"{"kata sandi":"SECRET"}"#),
            (JSON, r#"{"tokens":["SECRET",{"a":"SECRET]"}],"x":1}"#),
            (JSON, r#"{"password":{"new":"SECRET"}}"#),
            (JSON, r#"{"data":"{\"password\":\"SECRET\"}"}"#),
            (JSON, r#"{"password":"SECRET"#),
            (JSON, r#"{"national_id":3171234567890001}"#),
            ("text/xml", "<a><password>SECRET</password></a>"),
            (
                "text/xml",
                "<ns:token x='1'><![CDATA[<SECRET>]]></ns:token>",
            ),
            ("text/xml", "<a password='SECRET'/>"),
            ("text/plain", "login token=SECRET\npassword: two SECRET"),
            (
                "multipart/form-data; boundary=x",
                "--x\r\nContent-Disposition: form-data; name=\"password\"\r\n\r\nSECRET\r\n--x--",
            ),
            (
                "multipart/form-data; boundary=x",
                "--x\r\nContent-Disposition: form-data; name=password\r\n\r\nSECRET\r\n--x--",
            ),
        ] {
            let masked = body(kind, text).unwrap_or_default();
            assert!(
                !masked.contains("ASIA") && !masked.contains("317123"),
                "{text} became {masked}"
            );
        }
    }

    #[test]
    fn hides_cookies_headers_and_addresses() {
        let recorded = record(
            "",
            "/reset/9f86d081884c7d659a2feaa0c55ad015/x?token=SECRET&q=a+b",
            &[
                ("Cookie", "sesi=SECRET; theme=SECRET"),
                ("Authorization", "Basic SECRET"),
                ("X-Api-Key", "SECRET"),
                ("Referer", "https://a.test/x?sid=SECRET&q=1"),
            ],
            "",
        );
        let text = format!(
            "{} {:?}",
            String::from_utf8_lossy(&recorded.target),
            recorded
                .headers
                .iter()
                .map(|(name, value)| format!("{name}: {}", String::from_utf8_lossy(value)))
                .collect::<Vec<_>>()
        );
        assert!(!text.contains("SECRET"), "{text}");
        assert!(
            text.starts_with("/reset/REDACTED/x?token=REDACTED&q=a+b "),
            "{text}"
        );
        assert!(text.contains("sesi=REDACTED; theme"), "{text}");
        assert!(text.contains("sid=REDACTED&q=1"), "{text}");
    }

    #[test]
    fn files_are_not_recorded() {
        let upload = "--x\r\nContent-Disposition: form-data; name=\"f\"; filename=\"a.txt\"\r\n\r\n\
                      data\r\n--x--";
        assert_eq!(body("multipart/form-data; boundary=x", upload), None);
        assert_eq!(body("application/octet-stream", "a\0b"), None);
    }

    #[test]
    fn everything_else_stays_as_it_was() {
        for (kind, text) in [
            (
                "application/json",
                r#"{"id":"1' or '1'='1","note":"<script>alert(1)</script>","n":[1,2]}"#,
            ),
            (
                "application/x-www-form-urlencoded",
                "q=%27+union+select+1%2C2--&file=..%2F..%2Fetc%2Fpasswd&a=%3Csvg%2Fonload%3Dx%3E",
            ),
            (
                "text/plain",
                "how-to-bake-a-good-cake-2024; cat /etc/passwd",
            ),
        ] {
            assert_eq!(body(kind, text).as_deref(), Some(text));
        }
    }

    #[test]
    fn time_is_linear() {
        for text in [
            "\\\"",
            "\"a",
            "password",
            "password:",
            "[{",
            "<token>",
            "name=\"",
            "a:",
        ] {
            let started = std::time::Instant::now();
            Masker::default().text(text.repeat(64 * 1024 / text.len()).as_bytes());
            let elapsed = started.elapsed();
            assert!(elapsed.as_millis() < 1500, "{text}: {elapsed:?}");
        }
    }
}
