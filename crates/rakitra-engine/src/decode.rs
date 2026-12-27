// SPDX-License-Identifier: AGPL-3.0-only
//! Bounded decoding, shared by input parsing and masking (DT-01).

use std::borrow::Cow;

/// Layers of percent-encoding that are undone. Deeper input is reported as exhausted.
pub const MAX_LAYERS: u8 = 3;

/// Result of repeatedly decoding an input.
pub struct Decoded<'a> {
    pub value: Cow<'a, [u8]>,
    /// The input still contained encoded bytes when the layer limit was reached.
    pub exhausted: bool,
}

/// Percent-decodes `input` until it stops changing, at most `max_layers` times.
pub fn percent_decode(input: &[u8], max_layers: u8) -> Decoded<'_> {
    repeat(input, max_layers, |value| decode_percent(value, false))
}

/// Undoes every encoding a server may undo by itself: percent-encoding, `%uXXXX`, overlong
/// UTF-8 and full-width characters. `plus` also turns `+` into a space, as forms do.
pub fn normalize(input: &[u8], plus: bool) -> Decoded<'_> {
    if plus && input.contains(&b'+') {
        let spaced: Vec<u8> = input
            .iter()
            .map(|byte| if *byte == b'+' { b' ' } else { *byte })
            .collect();
        let decoded = repeat(&spaced, MAX_LAYERS, decode_layer);
        return Decoded {
            value: Cow::Owned(decoded.value.into_owned()),
            exhausted: decoded.exhausted,
        };
    }
    repeat(input, MAX_LAYERS, decode_layer)
}

fn repeat(input: &[u8], max_layers: u8, layer: impl Fn(&[u8]) -> Option<Vec<u8>>) -> Decoded<'_> {
    let mut value = Cow::Borrowed(input);
    for _ in 0..max_layers {
        match layer(&value) {
            Some(next) => value = Cow::Owned(next),
            None => {
                return Decoded {
                    value,
                    exhausted: false,
                };
            }
        }
    }
    let exhausted = layer(&value).is_some();
    Decoded { value, exhausted }
}

fn decode_layer(input: &[u8]) -> Option<Vec<u8>> {
    let decoded = decode_percent(input, true);
    match fold_unicode(decoded.as_deref().unwrap_or(input)) {
        Some(folded) => Some(folded),
        None => decoded,
    }
}

/// Decodes one layer, or returns `None` when there is nothing to decode.
fn decode_percent(input: &[u8], unicode: bool) -> Option<Vec<u8>> {
    let first = input.iter().position(|byte| *byte == b'%')?;
    let mut output = Vec::with_capacity(input.len());
    output.extend_from_slice(&input[..first]);
    let mut changed = false;
    let mut rest = &input[first..];
    while let Some((&byte, tail)) = rest.split_first() {
        if byte == b'%' {
            if let [high, low, after @ ..] = tail
                && let (Some(high), Some(low)) = (hex(*high), hex(*low))
            {
                output.push(high << 4 | low);
                changed = true;
                rest = after;
                continue;
            }
            if unicode
                && let [b'u' | b'U', digits @ ..] = tail
                && let Some((code, after)) = hex_number(digits, 4, 4)
            {
                push_char(&mut output, code);
                changed = true;
                rest = after;
                continue;
            }
        }
        output.push(byte);
        rest = tail;
    }
    changed.then_some(output)
}

/// Maps full-width forms and overlong UTF-8 to the ASCII characters lenient servers read.
fn fold_unicode(input: &[u8]) -> Option<Vec<u8>> {
    let first = input.iter().position(|byte| *byte >= 0xc0)?;
    let mut output = Vec::with_capacity(input.len());
    output.extend_from_slice(&input[..first]);
    let mut changed = false;
    let mut rest = &input[first..];
    loop {
        let (byte, after) = match rest {
            [] => break,
            // Overlong forms of U+0000 to U+007F.
            [lead @ (0xc0 | 0xc1), next @ 0x80..=0xbf, after @ ..] => {
                (Some((lead & 1) << 6 | (next & 0x3f)), after)
            }
            [0xe0, middle @ (0x80 | 0x81), next @ 0x80..=0xbf, after @ ..] => {
                (Some((middle & 1) << 6 | (next & 0x3f)), after)
            }
            // U+FF01 to U+FF5E mirror U+0021 to U+007E.
            [0xef, 0xbc, next @ 0x81..=0xbf, after @ ..] => (Some(next - 0x60), after),
            [0xef, 0xbd, next @ 0x80..=0x9e, after @ ..] => (Some(next - 0x20), after),
            [_, after @ ..] => (None, after),
        };
        match byte {
            Some(byte) => {
                output.push(byte);
                changed = true;
            }
            None => output.push(rest[0]),
        }
        rest = after;
    }
    changed.then_some(output)
}

/// Undoes HTML character references and JavaScript escapes, or returns `None` when there are none.
pub fn unescape(input: &[u8]) -> Option<Vec<u8>> {
    let first = input.iter().position(|byte| matches!(byte, b'&' | b'\\'))?;
    let mut output = Vec::with_capacity(input.len());
    output.extend_from_slice(&input[..first]);
    let mut changed = false;
    let mut rest = &input[first..];
    while let Some((&byte, tail)) = rest.split_first() {
        let found = match byte {
            b'&' => html_reference(tail),
            b'\\' => script_escape(tail),
            _ => None,
        };
        match found {
            Some((code, after)) => {
                push_char(&mut output, code);
                changed = true;
                rest = after;
            }
            None => {
                output.push(byte);
                rest = tail;
            }
        }
    }
    changed.then_some(output)
}

/// Decodes what follows `&`. The semicolon is optional for numbers, as it is in browsers.
pub fn html_reference(input: &[u8]) -> Option<(u32, &[u8])> {
    const NAMED: [(&[u8], char); 13] = [
        (b"lt;", '<'),
        (b"gt;", '>'),
        (b"amp;", '&'),
        (b"quot;", '"'),
        (b"apos;", '\''),
        (b"tab;", '\t'),
        (b"newline;", '\n'),
        (b"colon;", ':'),
        (b"lpar;", '('),
        (b"rpar;", ')'),
        (b"sol;", '/'),
        (b"nbsp;", ' '),
        (b"equals;", '='),
    ];
    if let [b'#', number @ ..] = input {
        let (digits, radix) = match number {
            [b'x' | b'X', digits @ ..] => (digits, 16),
            digits => (digits, 10),
        };
        // Browsers read every digit, however many zeros lead.
        let length = digits
            .iter()
            .take_while(|byte| char::from(**byte).is_digit(radix))
            .count();
        if length == 0 {
            return None;
        }
        let code = digits[..length].iter().fold(0u32, |code, byte| {
            let digit = char::from(*byte).to_digit(radix).unwrap_or_default();
            code.saturating_mul(radix).saturating_add(digit)
        });
        let after = &digits[length..];
        return Some((code, after.strip_prefix(b";").unwrap_or(after)));
    }
    NAMED.iter().find_map(|(name, character)| {
        let start = input.get(..name.len())?;
        start
            .eq_ignore_ascii_case(name)
            .then(|| (u32::from(*character), &input[name.len()..]))
    })
}

/// Decodes what follows `\`: `xHH`, `uHHHH` or `u{H…}`.
fn script_escape(input: &[u8]) -> Option<(u32, &[u8])> {
    match input {
        [b'x', digits @ ..] => hex_number(digits, 2, 2),
        [b'u', b'{', digits @ ..] => {
            let (code, after) = hex_number(digits, 1, 6)?;
            Some((code, after.strip_prefix(b"}")?))
        }
        [b'u', digits @ ..] => hex_number(digits, 4, 4),
        _ => None,
    }
}

/// Reads between `min` and `max` hexadecimal digits.
pub(crate) fn hex_number(input: &[u8], min: usize, max: usize) -> Option<(u32, &[u8])> {
    let mut code = 0u32;
    let mut length = 0;
    while length < max
        && let Some(digit) = input.get(length).copied().and_then(hex)
    {
        code = code << 4 | u32::from(digit);
        length += 1;
    }
    (length >= min).then(|| (code, &input[length..]))
}

/// Appends a code point as UTF-8. Values that are not characters become U+FFFD.
pub fn push_char(output: &mut Vec<u8>, code: u32) {
    let character = char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER);
    output.extend_from_slice(character.encode_utf8(&mut [0; 4]).as_bytes());
}

fn hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Decodes Base64 that hides text. Returns `None` for ordinary words, numbers and binary data.
pub fn base64_text(input: &[u8]) -> Option<Vec<u8>> {
    let input = input.trim_ascii();
    let end = input
        .iter()
        .rposition(|byte| *byte != b'=')
        .map_or(0, |last| last + 1);
    let (digits, padding) = input.split_at(end);
    if digits.len() < 8 || digits.len() % 4 == 1 || padding.len() > 2 {
        return None;
    }
    let mut output = Vec::with_capacity(digits.len() / 4 * 3 + 2);
    let mut bits = 0u32;
    let mut count = 0;
    for byte in digits {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            // A `+` in a query arrives here as a space.
            b'+' | b'-' | b' ' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        bits = bits << 6 | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            output.push((bits >> count).to_le_bytes()[0]);
            // Only the bits that are still pending stay relevant.
            bits &= (1 << count) - 1;
        }
    }
    let text = std::str::from_utf8(&output).ok()?;
    let readable = |c: char| !c.is_control() || matches!(c, '\t' | '\r' | '\n');
    text.chars().all(readable).then_some(output)
}

#[cfg(test)]
mod tests {
    #[test]
    fn numbered_references_may_have_any_number_of_zeros() {
        for text in [&b"#000000000000000060;x"[..], b"#x00000000000003c;x"] {
            assert_eq!(super::html_reference(text), Some((60, &b"x"[..])));
        }
    }

    use super::*;

    #[test]
    fn decodes_nested_layers() {
        let decoded = percent_decode(b"%25252e", 3);
        assert_eq!(&*decoded.value, b".");
        assert!(!decoded.exhausted);
    }

    #[test]
    fn reports_input_nested_beyond_the_limit() {
        assert!(percent_decode(b"%2525252e", 3).exhausted);
        assert!(normalize(b"%2525252e", false).exhausted);
    }

    #[test]
    fn keeps_invalid_escapes() {
        for input in [&b"100%"[..], b"%zz", b"%2", b"%u12"] {
            assert_eq!(&*percent_decode(input, 3).value, input);
            assert_eq!(&*normalize(input, false).value, input);
        }
    }

    #[test]
    fn normalizes_what_servers_accept() {
        for (input, expected) in [
            ("%u002e%u002e/", "../"),
            ("%c0%ae%c0%ae/", "../"),
            ("%e0%80%ae/", "./"),
            ("\u{ff1c}script\u{ff1e}", "<script>"),
            ("%uff1cb", "<b"),
            ("a+b%2Bc", "a b+c"),
            ("caf\u{e9}", "caf\u{e9}"),
        ] {
            let decoded = normalize(input.as_bytes(), true);
            assert_eq!(&*decoded.value, expected.as_bytes(), "{input}");
        }
    }

    #[test]
    fn unescapes_html_and_scripts() {
        for (input, expected) in [
            ("&lt;b&GT;", "<b>"),
            ("&#60;b&#x3e;", "<b>"),
            ("java&#0000115cript", "javascript"),
            (r"\u003cb\x3e", "<b>"),
            (r"\u{61}lert", "alert"),
        ] {
            assert_eq!(
                unescape(input.as_bytes()).unwrap(),
                expected.as_bytes(),
                "{input}"
            );
        }
        for input in ["R&D", "a\\b", "&#;", "&unknown;", "plain"] {
            assert!(unescape(input.as_bytes()).is_none(), "{input}");
        }
    }

    #[test]
    fn reads_text_hidden_in_base64() {
        for (input, expected) in [
            ("PHNjcmlwdD4=", "<script>"),
            ("PHNjcmlwdD4", "<script>"),
            ("Jz8/Pj4+Jw==", "'??>>>'"),
            ("Jz8/Pj4 Jw==", "'??>>>'"),
        ] {
            assert_eq!(
                base64_text(input.as_bytes()).unwrap(),
                expected.as_bytes(),
                "{input}"
            );
        }
        for input in ["password", "short", "with.dots.inside", "////////"] {
            assert!(base64_text(input.as_bytes()).is_none(), "{input}");
        }
    }
}
