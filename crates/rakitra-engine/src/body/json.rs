// SPDX-License-Identifier: AGPL-3.0-only

use std::borrow::Cow;

use crate::decode::{hex_number, push_char};
use crate::input::{Collector, Problem, Source};

const MALFORMED: Problem = Problem::Malformed("json");

/// Reports every string and number with its place, such as `user.tags[0]`. Repeated keys are all
/// reported, because parsers disagree about which one counts.
pub(super) fn parse(collector: &mut Collector<'_>, input: &[u8]) -> Result<(), Problem> {
    let mut parser = Parser {
        input,
        position: 0,
        place: String::new(),
    };
    parser.value(collector, 0)?;
    // More documents may follow, as in newline-delimited JSON.
    while parser.peek().is_some() {
        parser.value(collector, 0)?;
    }
    Ok(())
}

struct Parser<'a> {
    input: &'a [u8],
    position: usize,
    place: String,
}

impl<'a> Parser<'a> {
    /// Next byte that is not white space, without consuming it.
    fn peek(&mut self) -> Option<u8> {
        while let Some(byte) = self.input.get(self.position) {
            if !byte.is_ascii_whitespace() {
                return Some(*byte);
            }
            self.position += 1;
        }
        None
    }

    fn take(&mut self, expected: u8) -> bool {
        let found = self.peek() == Some(expected);
        if found {
            self.position += 1;
        }
        found
    }

    fn value(&mut self, collector: &mut Collector<'_>, depth: usize) -> Result<(), Problem> {
        if depth > collector.limits.depth {
            return Err(Problem::Limit("depth"));
        }
        let length = self.place.len();
        match self.peek().ok_or(MALFORMED)? {
            b'{' => {
                self.position += 1;
                if self.take(b'}') {
                    return Ok(());
                }
                loop {
                    if self.peek() != Some(b'"') {
                        return Err(MALFORMED);
                    }
                    let key = self.string()?;
                    collector.name(Source::Body, &key)?;
                    if length > 0 {
                        self.place.push('.');
                    }
                    self.place.push_str(&String::from_utf8_lossy(&key));
                    if !self.take(b':') {
                        return Err(MALFORMED);
                    }
                    self.value(collector, depth + 1)?;
                    self.place.truncate(length);
                    if self.take(b'}') {
                        return Ok(());
                    }
                    if !self.take(b',') {
                        return Err(MALFORMED);
                    }
                }
            }
            b'[' => {
                self.position += 1;
                if self.take(b']') {
                    return Ok(());
                }
                // One name for all items, so that long lists do not need long names.
                self.place.push_str("[]");
                loop {
                    self.value(collector, depth + 1)?;
                    if self.take(b']') {
                        self.place.truncate(length);
                        return Ok(());
                    }
                    if !self.take(b',') {
                        return Err(MALFORMED);
                    }
                }
            }
            b'"' => {
                let value = self.string()?;
                collector.node(&self.place, value)
            }
            _ => {
                let start = self.position;
                while self
                    .input
                    .get(self.position)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || b"+-.".contains(byte))
                {
                    self.position += 1;
                }
                let literal = &self.input[start..self.position];
                let known = [
                    &b"true"[..],
                    b"false",
                    b"null",
                    b"NaN",
                    b"Infinity",
                    b"-Infinity",
                ];
                let number = literal.iter().any(|byte| byte.is_ascii_digit());
                if !number && !known.contains(&literal) {
                    return Err(MALFORMED);
                }
                collector.node(&self.place, Cow::Borrowed(literal))
            }
        }
    }

    fn string(&mut self) -> Result<Cow<'a, [u8]>, Problem> {
        self.position += 1;
        let start = self.position;
        let mut output: Option<Vec<u8>> = None;
        loop {
            let byte = *self.input.get(self.position).ok_or(MALFORMED)?;
            match byte {
                b'"' => {
                    let raw = &self.input[start..self.position];
                    self.position += 1;
                    return Ok(output.map_or(Cow::Borrowed(raw), Cow::Owned));
                }
                b'\\' => {
                    let output =
                        output.get_or_insert_with(|| self.input[start..self.position].to_vec());
                    let escape = *self.input.get(self.position + 1).ok_or(MALFORMED)?;
                    self.position += 2;
                    match escape {
                        b'n' => output.push(b'\n'),
                        b'r' => output.push(b'\r'),
                        b't' => output.push(b'\t'),
                        b'b' => output.push(8),
                        b'f' => output.push(12),
                        b'u' => {
                            let rest = &self.input[self.position..];
                            let (mut code, after) = hex_number(rest, 4, 4).ok_or(MALFORMED)?;
                            self.position += 4;
                            if (0xd800..0xdc00).contains(&code)
                                && let Some(low) = after.strip_prefix(b"\\u")
                                && let Some((low, _)) = hex_number(low, 4, 4)
                                && (0xdc00..0xe000).contains(&low)
                            {
                                code = 0x10000 + ((code - 0xd800) << 10) + (low - 0xdc00);
                                self.position += 6;
                            }
                            push_char(output, code);
                        }
                        other => output.push(other),
                    }
                }
                _ => {
                    if let Some(output) = &mut output {
                        output.push(byte);
                    }
                    self.position += 1;
                }
            }
        }
    }
}
