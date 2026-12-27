// SPDX-License-Identifier: AGPL-3.0-only

use std::fmt::Write as _;
use std::net::IpAddr;
use std::path::Path;

use ipnet::IpNet;
use regex::bytes::{Regex, RegexBuilder};

/// The patterns of CRS are large, so they get more room than the rules people write here.
const PATTERN_BYTES: usize = 16 * 1024 * 1024;

pub(crate) enum Operator {
    Regex(Regex),
    /// Any of many words, ignoring case.
    Phrases(Regex),
    /// The argument may hold macros such as `%{tx.x}`.
    Text(Comparison, String),
    Number(Order, String),
    IpMatch(Vec<IpNet>),
    DetectSqli,
    DetectXss,
    ByteRange(Box<[bool; 256]>),
    UrlEncoding,
    Utf8Encoding,
    Unconditional,
    NoMatch,
}

#[derive(Clone, Copy)]
pub(crate) enum Comparison {
    Equals,
    Contains,
    ContainsWord,
    BeginsWith,
    EndsWith,
    /// The value is part of the argument.
    Within,
}

#[derive(Clone, Copy)]
pub(crate) enum Order {
    Eq,
    Ge,
    Gt,
    Le,
    Lt,
}

impl Operator {
    pub fn parse(name: &str, argument: &str, folder: &Path) -> Result<Self, String> {
        let text = |kind| Ok(Self::Text(kind, argument.to_owned()));
        let number = |order| Ok(Self::Number(order, argument.to_owned()));
        match name.to_ascii_lowercase().as_str() {
            "rx" => regex(argument, false).map(Self::Regex),
            "pm" => phrases(argument.split_ascii_whitespace()).map(Self::Phrases),
            "pmfromfile" | "pmf" => {
                let mut words = Vec::new();
                for name in argument.split_ascii_whitespace() {
                    let path = folder.join(name);
                    let content = std::fs::read_to_string(&path)
                        .map_err(|error| format!("{}: {error}", path.display()))?;
                    words.extend(
                        content
                            .lines()
                            .map(str::trim)
                            .filter(|line| !line.is_empty() && !line.starts_with('#'))
                            .map(str::to_owned),
                    );
                }
                phrases(words.iter().map(String::as_str)).map(Self::Phrases)
            }
            "streq" => text(Comparison::Equals),
            "contains" | "strmatch" => text(Comparison::Contains),
            "containsword" => text(Comparison::ContainsWord),
            "beginswith" => text(Comparison::BeginsWith),
            "endswith" => text(Comparison::EndsWith),
            "within" => text(Comparison::Within),
            "eq" => number(Order::Eq),
            "ge" => number(Order::Ge),
            "gt" => number(Order::Gt),
            "le" => number(Order::Le),
            "lt" => number(Order::Lt),
            "ipmatch" => argument
                .split(',')
                .map(str::trim)
                .map(|item| {
                    item.parse::<IpNet>()
                        .or_else(|_| item.parse::<IpAddr>().map(IpNet::from))
                        .map_err(|_| format!("{item} is not an IP address"))
                })
                .collect::<Result<_, _>>()
                .map(Self::IpMatch),
            "detectsqli" => Ok(Self::DetectSqli),
            "detectxss" => Ok(Self::DetectXss),
            "validatebyterange" => {
                let mut allowed = Box::new([false; 256]);
                for part in argument.split(',') {
                    let (from, to) = part.split_once('-').unwrap_or((part, part));
                    let parse = |text: &str| {
                        text.trim()
                            .parse::<u8>()
                            .map_err(|_| format!("cannot read the byte range {part}"))
                    };
                    for byte in parse(from)?..=parse(to)? {
                        allowed[usize::from(byte)] = true;
                    }
                }
                Ok(Self::ByteRange(allowed))
            }
            "validateurlencoding" => Ok(Self::UrlEncoding),
            "validateutf8encoding" => Ok(Self::Utf8Encoding),
            "unconditionalmatch" => Ok(Self::Unconditional),
            "nomatch" => Ok(Self::NoMatch),
            _ => Err(format!("operator @{name} is not supported")),
        }
    }

    /// Whether a value fits. `expand` fills in macros. With `capture`, the groups of a regular
    /// expression are returned.
    pub fn matches(
        &self,
        value: &[u8],
        expand: &dyn Fn(&str) -> Vec<u8>,
        capture: bool,
    ) -> Option<Vec<Vec<u8>>> {
        let holds = match self {
            Self::Regex(regex) if capture => {
                return regex.captures(value).map(|found| {
                    found
                        .iter()
                        .take(10)
                        .map(|group| group.map_or_else(Vec::new, |g| g.as_bytes().to_vec()))
                        .collect()
                });
            }
            Self::Phrases(regex) if capture => {
                return regex
                    .find(value)
                    .map(|found| vec![found.as_bytes().to_vec()]);
            }
            Self::Regex(regex) | Self::Phrases(regex) => regex.is_match(value),
            Self::Text(kind, argument) => {
                let argument = expand(argument);
                let argument = argument.as_slice();
                match kind {
                    Comparison::Equals => value == argument,
                    Comparison::Contains => contains(value, argument),
                    Comparison::ContainsWord => contains_word(value, argument),
                    Comparison::BeginsWith => value.starts_with(argument),
                    Comparison::EndsWith => value.ends_with(argument),
                    Comparison::Within => !value.is_empty() && contains(argument, value),
                }
            }
            Self::Number(order, argument) => {
                let (value, argument) = (number(value), number(&expand(argument)));
                match order {
                    Order::Eq => value == argument,
                    Order::Ge => value >= argument,
                    Order::Gt => value > argument,
                    Order::Le => value <= argument,
                    Order::Lt => value < argument,
                }
            }
            Self::IpMatch(networks) => std::str::from_utf8(value)
                .ok()
                .and_then(|text| text.parse::<IpAddr>().ok())
                .is_some_and(|ip| networks.iter().any(|net| net.contains(&ip))),
            Self::DetectSqli => rakitra_detect::looks_like_sql_injection(value),
            Self::DetectXss => rakitra_detect::looks_like_scripting(value),
            Self::ByteRange(allowed) => value.iter().any(|byte| !allowed[usize::from(*byte)]),
            Self::UrlEncoding => !is_url_encoded(value),
            Self::Utf8Encoding => std::str::from_utf8(value).is_err(),
            Self::Unconditional => true,
            Self::NoMatch => false,
        };
        holds.then(|| vec![value.to_vec()])
    }
}

/// Rewrites what Rust reads differently from PCRE without UTF mode: `\<` and `\>` are the
/// characters themselves, and anything beyond ASCII is a sequence of bytes.
fn as_bytes_pattern(pattern: &str) -> String {
    let mut cleaned = String::with_capacity(pattern.len());
    let mut characters = pattern.chars();
    let literal = |cleaned: &mut String, character: char| {
        for byte in character.encode_utf8(&mut [0; 4]).bytes() {
            let _ = write!(cleaned, "\\x{byte:02x}");
        }
    };
    while let Some(character) = characters.next() {
        if !character.is_ascii() {
            literal(&mut cleaned, character);
            continue;
        }
        if character != '\\' {
            cleaned.push(character);
            continue;
        }
        match characters.next() {
            Some(next @ ('<' | '>')) => cleaned.push(next),
            // `\x{ff}` is one byte to PCRE, and a code point to Rust.
            Some('x') if characters.as_str().starts_with('{') => {
                let rest = characters.as_str();
                let byte = rest.find('}').and_then(|end| {
                    let byte = u8::from_str_radix(&rest[1..end], 16).ok()?;
                    Some((byte, end))
                });
                match byte {
                    Some((byte, end)) => {
                        let _ = write!(cleaned, "\\x{byte:02x}");
                        characters = rest[end + 1..].chars();
                    }
                    None => cleaned.push_str("\\x"),
                }
            }
            Some(next) if !next.is_ascii() => literal(&mut cleaned, next),
            Some(next) => {
                cleaned.push('\\');
                cleaned.push(next);
            }
            None => cleaned.push('\\'),
        }
    }
    cleaned
}

fn regex(pattern: &str, ignore_case: bool) -> Result<Regex, String> {
    let cleaned = as_bytes_pattern(pattern);
    RegexBuilder::new(&cleaned)
        .unicode(false)
        .case_insensitive(ignore_case)
        .size_limit(PATTERN_BYTES)
        .build()
        .map_err(|error| {
            let reason = error.to_string();
            let reason = reason.lines().last().unwrap_or_default().trim();
            format!("the pattern cannot be used: {reason}")
        })
}

fn phrases<'a>(words: impl Iterator<Item = &'a str>) -> Result<Regex, String> {
    let list: Vec<String> = words.map(regex::escape).collect();
    if list.is_empty() {
        return Err("the word list is empty".into());
    }
    regex(&list.join("|"), true)
}

fn contains(value: &[u8], part: &[u8]) -> bool {
    part.is_empty() || value.windows(part.len()).any(|window| window == part)
}

fn contains_word(value: &[u8], word: &[u8]) -> bool {
    if word.is_empty() {
        return true;
    }
    let boundary =
        |byte: Option<&u8>| byte.is_none_or(|b| !b.is_ascii_alphanumeric() && *b != b'_');
    value.windows(word.len()).enumerate().any(|(at, window)| {
        window == word
            && boundary(at.checked_sub(1).and_then(|before| value.get(before)))
            && boundary(value.get(at + word.len()))
    })
}

/// The leading integer, as ModSecurity reads numbers. Anything else is zero.
pub(crate) fn number(value: &[u8]) -> i64 {
    let text = value.trim_ascii_start();
    let negative = text.first() == Some(&b'-');
    let digits = &text[usize::from(matches!(text.first(), Some(b'-' | b'+')))..];
    let number =
        digits
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .fold(0i64, |number, byte| {
                number
                    .saturating_mul(10)
                    .saturating_add(i64::from(byte - b'0'))
            });
    if negative { -number } else { number }
}

fn is_url_encoded(value: &[u8]) -> bool {
    value.iter().enumerate().all(|(at, byte)| {
        *byte != b'%'
            || value
                .get(at + 1..at + 3)
                .is_some_and(|pair| pair.iter().all(u8::is_ascii_hexdigit))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_are_read_as_bytes() {
        let found = |pattern: &str, value: &[u8]| regex(pattern, false).unwrap().is_match(value);
        assert!(found(r"^[a-z\x7f-\x{ff}]+\(", b"a\xc3\xa9("));
        assert!(found(r"\x{bc}script", b"\xbcscript"));
        assert!(found("^é+$", "é".as_bytes()));
        assert!(found(r"^\<a\>$", b"<a>"));
    }
}
