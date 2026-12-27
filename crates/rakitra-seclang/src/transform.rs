// SPDX-License-Identifier: AGPL-3.0-only
//! The transformations of `t:`.

use base64::Engine as _;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Transform {
    Lowercase,
    Uppercase,
    UrlDecode,
    UrlDecodeUni,
    UrlEncode,
    HtmlEntityDecode,
    JsDecode,
    CssDecode,
    EscapeSeqDecode,
    Utf8ToUnicode,
    RemoveNulls,
    ReplaceNulls,
    CompressWhitespace,
    RemoveWhitespace,
    Trim,
    TrimLeft,
    TrimRight,
    NormalizePath,
    NormalizePathWin,
    CmdLine,
    Length,
    Sha1,
    HexEncode,
    HexDecode,
    Base64Decode,
    Base64Encode,
    ReplaceComments,
    RemoveComments,
    RemoveCommentsChar,
}

impl Transform {
    pub fn named(name: &str) -> Option<Self> {
        Some(match name.to_ascii_lowercase().as_str() {
            "lowercase" => Self::Lowercase,
            "uppercase" => Self::Uppercase,
            "urldecode" => Self::UrlDecode,
            "urldecodeuni" => Self::UrlDecodeUni,
            "urlencode" => Self::UrlEncode,
            "htmlentitydecode" => Self::HtmlEntityDecode,
            "jsdecode" => Self::JsDecode,
            "cssdecode" => Self::CssDecode,
            "escapeseqdecode" => Self::EscapeSeqDecode,
            "utf8tounicode" => Self::Utf8ToUnicode,
            "removenulls" => Self::RemoveNulls,
            "replacenulls" => Self::ReplaceNulls,
            "compresswhitespace" => Self::CompressWhitespace,
            "removewhitespace" => Self::RemoveWhitespace,
            "trim" => Self::Trim,
            "trimleft" => Self::TrimLeft,
            "trimright" => Self::TrimRight,
            "normalizepath" | "normalisepath" => Self::NormalizePath,
            "normalizepathwin" | "normalisepathwin" => Self::NormalizePathWin,
            "cmdline" => Self::CmdLine,
            "length" => Self::Length,
            "sha1" => Self::Sha1,
            "hexencode" => Self::HexEncode,
            "hexdecode" => Self::HexDecode,
            "base64decode" | "base64decodeext" => Self::Base64Decode,
            "base64encode" => Self::Base64Encode,
            "replacecomments" => Self::ReplaceComments,
            "removecomments" => Self::RemoveComments,
            "removecommentschar" => Self::RemoveCommentsChar,
            _ => return None,
        })
    }

    pub fn apply(self, input: Vec<u8>) -> Vec<u8> {
        match self {
            Self::Lowercase => input.to_ascii_lowercase(),
            Self::Uppercase => input.to_ascii_uppercase(),
            Self::UrlDecode => url_decode(&input, false),
            Self::UrlDecodeUni => url_decode(&input, true),
            Self::UrlEncode => input
                .iter()
                .flat_map(|byte| match byte {
                    b' ' => vec![b'+'],
                    b'*' | b'-' | b'.' | b'_' => vec![*byte],
                    _ if byte.is_ascii_alphanumeric() => vec![*byte],
                    _ => format!("%{byte:02x}").into_bytes(),
                })
                .collect(),
            Self::HtmlEntityDecode => html_decode(&input),
            Self::JsDecode | Self::EscapeSeqDecode => backslash_decode(&input),
            Self::CssDecode => css_decode(&input),
            Self::Utf8ToUnicode => String::from_utf8_lossy(&input)
                .chars()
                .flat_map(|character| {
                    if character.is_ascii() {
                        vec![character as u8]
                    } else {
                        format!("%u{:04x}", u32::from(character)).into_bytes()
                    }
                })
                .collect(),
            Self::RemoveNulls => input.into_iter().filter(|byte| *byte != 0).collect(),
            Self::ReplaceNulls => input
                .into_iter()
                .map(|byte| if byte == 0 { b' ' } else { byte })
                .collect(),
            Self::CompressWhitespace => {
                let mut out = Vec::with_capacity(input.len());
                let mut space = false;
                for byte in input {
                    if is_space(byte) {
                        if !space {
                            out.push(b' ');
                        }
                        space = true;
                    } else {
                        out.push(byte);
                        space = false;
                    }
                }
                out
            }
            Self::RemoveWhitespace => input.into_iter().filter(|b| !is_space(*b)).collect(),
            Self::Trim => trim(&input, true, true),
            Self::TrimLeft => trim(&input, true, false),
            Self::TrimRight => trim(&input, false, true),
            Self::NormalizePath => normalize_path(&input),
            Self::NormalizePathWin => {
                let slashed: Vec<u8> = input
                    .iter()
                    .map(|byte| if *byte == b'\\' { b'/' } else { *byte })
                    .collect();
                normalize_path(&slashed)
            }
            Self::CmdLine => command_line(&input),
            Self::Length => input.len().to_string().into_bytes(),
            Self::Sha1 => openssl::sha::sha1(&input).to_vec(),
            Self::HexEncode => input
                .iter()
                .flat_map(|byte| format!("{byte:02x}").into_bytes())
                .collect(),
            Self::HexDecode => input
                .chunks(2)
                .filter_map(|pair| Some(hex(*pair.first()?)? << 4 | hex(*pair.get(1)?)?))
                .collect(),
            Self::Base64Decode => {
                let valid: Vec<u8> = input
                    .iter()
                    .copied()
                    .take_while(|byte| byte.is_ascii_alphanumeric() || b"+/".contains(byte))
                    .collect();
                base64::engine::general_purpose::STANDARD_NO_PAD
                    .decode(&valid[..valid.len() - usize::from(valid.len() % 4 == 1)])
                    .unwrap_or(input)
            }
            Self::Base64Encode => base64::engine::general_purpose::STANDARD
                .encode(input)
                .into_bytes(),
            Self::ReplaceComments => comments(&input, b" "),
            Self::RemoveComments => comments(&input, b""),
            Self::RemoveCommentsChar => {
                let mut out = Vec::with_capacity(input.len());
                let mut at = 0;
                while at < input.len() {
                    let rest = &input[at..];
                    let skip = [&b"<!--"[..], b"-->", b"/*", b"*/", b"--", b"#"]
                        .into_iter()
                        .find(|mark| rest.starts_with(mark));
                    match skip {
                        Some(mark) => at += mark.len(),
                        None => {
                            out.push(input[at]);
                            at += 1;
                        }
                    }
                }
                out
            }
        }
    }
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c | 0xa0)
}

fn trim(input: &[u8], left: bool, right: bool) -> Vec<u8> {
    let start = if left {
        input
            .iter()
            .position(|b| !is_space(*b))
            .unwrap_or(input.len())
    } else {
        0
    };
    let end = if right {
        input
            .iter()
            .rposition(|b| !is_space(*b))
            .map_or(0, |at| at + 1)
    } else {
        input.len()
    };
    input[start..end.max(start)].to_vec()
}

fn hex(byte: u8) -> Option<u8> {
    char::from(byte)
        .to_digit(16)
        .and_then(|digit| u8::try_from(digit).ok())
}

fn hex_number(digits: &[u8]) -> Option<u32> {
    digits
        .iter()
        .try_fold(0, |value, byte| Some(value << 4 | u32::from(hex(*byte)?)))
}

/// A code point as one byte, the way ModSecurity folds full-width characters to ASCII.
fn narrow(code: u32) -> u8 {
    let code = if (0xff01..=0xff5e).contains(&code) {
        code - 0xfee0
    } else {
        code
    };
    code.to_le_bytes()[0]
}

pub(crate) fn url_decode(input: &[u8], unicode: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut at = 0;
    while at < input.len() {
        match input[at] {
            b'+' => out.push(b' '),
            b'%' => {
                let rest = &input[at + 1..];
                if unicode
                    && matches!(rest.first(), Some(b'u' | b'U'))
                    && let Some(code) = rest.get(1..5).and_then(hex_number)
                {
                    out.push(narrow(code));
                    at += 6;
                    continue;
                }
                if let Some(code) = rest.get(..2).and_then(hex_number) {
                    out.push(narrow(code));
                    at += 3;
                    continue;
                }
                out.push(b'%');
            }
            byte => out.push(byte),
        }
        at += 1;
    }
    out
}

fn html_decode(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut at = 0;
    while at < input.len() {
        if input[at] == b'&' {
            let rest = &input[at + 1..];
            let numbered = rest.first() == Some(&b'#');
            let hexadecimal = numbered && matches!(rest.get(1), Some(b'x' | b'X'));
            let start = usize::from(numbered) + usize::from(hexadecimal);
            let radix = if hexadecimal { 16 } else { 10 };
            let length = rest[start.min(rest.len())..]
                .iter()
                .take_while(|byte| {
                    if numbered {
                        char::from(**byte).is_digit(radix)
                    } else {
                        byte.is_ascii_alphanumeric()
                    }
                })
                // Numbers may lead with any number of zeros; names are short.
                .take(if numbered { usize::MAX } else { 8 })
                .count();
            let word = std::str::from_utf8(rest.get(start..start + length).unwrap_or_default())
                .unwrap_or_default();
            let found = if numbered {
                (!word.is_empty()).then(|| {
                    narrow(word.chars().fold(0u32, |code, digit| {
                        code.saturating_mul(radix)
                            .saturating_add(digit.to_digit(radix).unwrap_or_default())
                    }))
                })
            } else {
                match word.to_ascii_lowercase().as_str() {
                    "lt" => Some(b'<'),
                    "gt" => Some(b'>'),
                    "amp" => Some(b'&'),
                    "quot" => Some(b'"'),
                    "apos" => Some(b'\''),
                    "nbsp" => Some(0xa0),
                    _ => None,
                }
            };
            if let Some(found) = found {
                out.push(found);
                at += 1 + start + length;
                at += usize::from(input.get(at) == Some(&b';'));
                continue;
            }
        }
        out.push(input[at]);
        at += 1;
    }
    out
}

/// `\n`, `\x41`, `\u0041` and octal escapes.
fn backslash_decode(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut at = 0;
    while at < input.len() {
        if input[at] != b'\\' || at + 1 >= input.len() {
            out.push(input[at]);
            at += 1;
            continue;
        }
        let next = input[at + 1];
        let (byte, used) = match next {
            b'u' => match input.get(at + 2..at + 6).and_then(hex_number) {
                Some(code) => (narrow(code), 6),
                None => (next, 2),
            },
            b'x' | b'X' => match input.get(at + 2..at + 4).and_then(hex_number) {
                Some(code) => (narrow(code), 4),
                None => (next, 2),
            },
            b'0'..=b'7' => {
                let digits = input[at + 1..]
                    .iter()
                    .take(3)
                    .take_while(|byte| (b'0'..=b'7').contains(byte));
                let (code, count) = digits.fold((0u32, 0), |(code, count), byte| {
                    (code * 8 + u32::from(byte - b'0'), count + 1)
                });
                (narrow(code), 1 + count)
            }
            b'a' => (0x07, 2),
            b'b' => (0x08, 2),
            b'f' => (0x0c, 2),
            b'n' => (b'\n', 2),
            b'r' => (b'\r', 2),
            b't' => (b'\t', 2),
            b'v' => (0x0b, 2),
            _ => (next, 2),
        };
        out.push(byte);
        at += used;
    }
    out
}

fn css_decode(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut at = 0;
    while at < input.len() {
        if input[at] != b'\\' {
            out.push(input[at]);
            at += 1;
            continue;
        }
        let digits = input[at + 1..]
            .iter()
            .take(6)
            .take_while(|byte| byte.is_ascii_hexdigit())
            .count();
        if digits > 0 {
            if let Some(code) = hex_number(&input[at + 1..at + 1 + digits]) {
                out.push(narrow(code));
            }
            at += 1 + digits;
            at += usize::from(input.get(at).is_some_and(|byte| is_space(*byte)));
        } else {
            if let Some(next) = input.get(at + 1).filter(|byte| **byte != b'\n') {
                out.push(*next);
            }
            at += 2;
        }
    }
    out
}

/// Resolves `.` and `..` and merges slashes.
fn normalize_path(input: &[u8]) -> Vec<u8> {
    let mut parts: Vec<&[u8]> = Vec::new();
    let absolute = input.first() == Some(&b'/');
    let trailing = input.len() > 1 && input.last() == Some(&b'/');
    for part in input.split(|byte| *byte == b'/') {
        match part {
            b"" | b"." => {}
            b".." => {
                if parts.last().is_some_and(|last| *last != b"..") {
                    parts.pop();
                } else if !absolute {
                    parts.push(part);
                }
            }
            _ => parts.push(part),
        }
    }
    let mut out = if absolute { vec![b'/'] } else { Vec::new() };
    out.extend(parts.join(&b'/'));
    if trailing && out.last() != Some(&b'/') {
        out.push(b'/');
    }
    out
}

fn command_line(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut space = false;
    for byte in input {
        match byte {
            b'\\' | b'"' | b'\'' | b'^' => {}
            b' ' | b',' | b';' | b'\t' | b'\r' | b'\n' => space = true,
            _ => {
                // Spaces before a slash or an opening parenthesis mean nothing to a shell.
                if space && !matches!(byte, b'/' | b'(') {
                    out.push(b' ');
                }
                space = false;
                out.push(byte.to_ascii_lowercase());
            }
        }
    }
    if space {
        out.push(b' ');
    }
    out
}

/// Removes `/* */`, `<!-- -->` and what follows `--` or `#`.
fn comments(input: &[u8], replacement: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut at = 0;
    while at < input.len() {
        let rest = &input[at..];
        let pair = [(&b"/*"[..], &b"*/"[..]), (b"<!--", b"-->")]
            .into_iter()
            .find(|(open, _)| rest.starts_with(open));
        if let Some((open, close)) = pair {
            out.extend_from_slice(replacement);
            let end = rest[open.len()..]
                .windows(close.len())
                .position(|window| window == close);
            at += end.map_or(rest.len(), |end| open.len() + end + close.len());
        } else if replacement.is_empty() && (rest.starts_with(b"--") || rest.starts_with(b"#")) {
            break;
        } else {
            out.push(input[at]);
            at += 1;
        }
    }
    out
}
