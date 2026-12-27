// SPDX-License-Identifier: AGPL-3.0-only
//! Cross-site scripting.
//!
//! The value is read as a browser would read it in the places an application may put it: between
//! tags, inside an attribute, and inside a script. Harmless markup such as `<b>` does not count.

use std::sync::LazyLock;

use rakitra_engine::{Detector, Inspection, Match};
use regex::bytes::RegexSet;

use crate::{TEXT, patterns};

pub struct CrossSiteScripting;

/// Whether one value looks like cross-site scripting, for rules that ask this themselves.
pub fn looks_like_scripting(value: &[u8]) -> bool {
    is_scripting(value)
}

impl Detector for CrossSiteScripting {
    fn inspect(&self, input: &Inspection<'_>) -> Result<Option<Match>, String> {
        input.find(TEXT, |_, value| is_scripting(value))
    }
}

/// Elements that run code or load something that does, whatever their attributes are.
const ACTIVE: [&str; 12] = [
    "script",
    "iframe",
    "object",
    "embed",
    "applet",
    "frame",
    "frameset",
    "base",
    "portal",
    "bgsound",
    "isindex",
    "foreignobject",
];

/// Attributes whose value is an address or markup.
const ADDRESSES: [&str; 16] = [
    "href",
    "src",
    "action",
    "formaction",
    "xlink:href",
    "data",
    "from",
    "to",
    "values",
    "poster",
    "background",
    "code",
    "codebase",
    "dynsrc",
    "lowsrc",
    "content",
];

static SCRIPT: LazyLock<RegexSet> = LazyLock::new(|| {
    patterns(&[
        // Calls that attacks use as proof, with an argument that is not prose.
        r#"(?:^|[^\w.$])(?:window\.|self\.|top\.|parent\.|globalthis\.)?(?:alert|prompt|confirm)\s*(?:\?\.)?(?:\(\s*(?:\)|[\d'"`/!\[({]|document|window|location|origin|this|self|string|xss)|`)"#,
        r#"(?:^|[^\w.$])(?:eval|settimeout|setinterval|function|atob|execscript)\s*\(\s*(?:['"`]\s*(?:alert|\w+\()|atob|string\.fromcharcode|location|name\b|unescape|document|window)"#,
        r"\bdocument\s*(?:\.|\[\s*['\x22]\s*)(?:cookie|domain|write(?:ln)?\s*\()",
        r"\b(?:window|self|top|parent|this|globalthis|frames)\s*\[\s*(?:['\x22/`]|\d+\s*\]\s*\.)",
        r"\bstring\s*\.\s*fromcharcode\s*\(",
        r"\blocation\s*(?:\.\s*(?:href|assign|replace)\s*)?(?:=|\()\s*['\x22`]?\s*(?:javascript|data)\s*:",
        r"\bconstructor\s*(?:\.\s*constructor|\[\s*['\x22]constructor['\x22]\s*\])\s*\(",
        r"\b(?:alert|prompt|confirm)\s*\.\s*(?:call|apply|bind)\s*\(|\(\s*(?:alert|prompt|confirm)\s*\)\s*\(",
        // JSFuck and friends.
        r"\[\]\s*\[\s*\(\s*!\s*\[\s*\]",
        r"\(\s*!\s*\[\s*\]\s*\+\s*\[\s*\]\s*\)",
        r"\bimport\s*\(\s*['\x22`]\s*(?:https?:)?//",
        r"\$\{\s*(?:alert|prompt|confirm|eval)\s*[(`]",
    ])
});

static STYLE: LazyLock<RegexSet> = LazyLock::new(|| {
    patterns(&[
        r"\bexpression\s*\(",
        r"-moz-binding\s*:",
        r"behaviou?r\s*:\s*url",
        r"url\s*\(\s*['\x22]?\s*(?:javascript|vbscript|data:text/html)",
        r"@import\s*(?:url|['\x22])",
    ])
});

fn is_scripting(value: &[u8]) -> bool {
    if value.iter().all(|b| b.is_ascii_alphanumeric()) {
        return false;
    }
    // Control characters are ignored by browsers in places that matter here.
    let cleaned: Vec<u8>;
    let value = if value.contains(&0) {
        cleaned = value.iter().copied().filter(|byte| *byte != 0).collect();
        &cleaned
    } else {
        value
    };
    is_script_address(value, true)
        || has_active_markup(value)
        || leaves_attribute(value)
        || SCRIPT.is_match(value)
}

fn has_active_markup(value: &[u8]) -> bool {
    /// Style sheets are only read this far, so that many small ones stay cheap.
    const STYLE_BYTES: usize = 4096;
    let mut from = 0;
    let mut tags = 0u32;
    while let Some(found) = memchr::memchr(b'<', &value[from..]) {
        let start = from + found + 1;
        tags += 1;
        from = start;
        let rest = &value[start..];
        let (closing, rest) = match rest.strip_prefix(b"/") {
            Some(rest) => (true, rest),
            None => (false, rest),
        };
        let length = rest
            .iter()
            .take(40)
            .take_while(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b':' | b'-' | b'_'))
            .count();
        if length == 0 || !rest[0].is_ascii_alphabetic() {
            continue;
        }
        let name = String::from_utf8_lossy(&rest[..length]).to_ascii_lowercase();
        let name = name.rsplit(':').next().unwrap_or_default();
        let after = &rest[length..];
        // `<script` must be followed by something that ends the name, or by nothing at all.
        if after
            .first()
            .is_some_and(|next| !next.is_ascii_whitespace() && !matches!(next, b'/' | b'>' | b'<'))
        {
            continue;
        }
        if ACTIVE.contains(&name) {
            // `<script` in the middle of a sentence never becomes an element. Without either of
            // these characters no later tag can do anything either.
            return memchr::memchr2(b'>', b'=', after).is_some();
        }
        if closing {
            // Leaves the script or text area the application put the value in.
            if matches!(name, "textarea" | "title" | "noscript" | "xmp" | "template")
                && after.contains(&b'<')
                && tags == 1
            {
                return true;
            }
            continue;
        }
        if name == "style" && STYLE.is_match(&after[..after.len().min(STYLE_BYTES)]) {
            return true;
        }
        let (dangerous, consumed) = attributes(name, after);
        if dangerous {
            return true;
        }
        from = start + length + consumed;
    }
    false
}

/// Reads attributes like an HTML parser. Returns whether one of them runs code, and how much of
/// the input belongs to the tag.
fn attributes(element: &str, input: &[u8]) -> (bool, usize) {
    let mut position = 0;
    let mut refreshes = false;
    let mut addresses = false;
    loop {
        while input
            .get(position)
            .is_some_and(|byte| byte.is_ascii_whitespace() || matches!(byte, b'/' | b'"' | b'\''))
        {
            position += 1;
        }
        match input.get(position) {
            None => break,
            Some(b'>') => {
                position += 1;
                break;
            }
            Some(_) => {}
        }
        let start = position;
        // The first character may be `=`, which then belongs to the name.
        position += 1;
        while input
            .get(position)
            .is_some_and(|byte| !byte.is_ascii_whitespace() && !matches!(byte, b'/' | b'>' | b'='))
        {
            position += 1;
        }
        let name = String::from_utf8_lossy(&input[start..position]).to_ascii_lowercase();
        while input.get(position).is_some_and(u8::is_ascii_whitespace) {
            position += 1;
        }
        if input.get(position) != Some(&b'=') {
            continue;
        }
        position += 1;
        while input.get(position).is_some_and(u8::is_ascii_whitespace) {
            position += 1;
        }
        let value = match input.get(position) {
            Some(quote @ (b'"' | b'\'' | b'`')) => {
                position += 1;
                let rest = &input[position..];
                let end = memchr::memchr(*quote, rest).unwrap_or(rest.len());
                position = (position + end + 1).min(input.len());
                &rest[..end]
            }
            _ => {
                let rest = &input[position..];
                let end = rest
                    .iter()
                    .position(|byte| byte.is_ascii_whitespace() || *byte == b'>')
                    .unwrap_or(rest.len());
                position += end;
                &rest[..end]
            }
        };
        let handler = name.len() > 4
            && name.starts_with("on")
            && name[2..].bytes().all(|byte| byte.is_ascii_alphabetic());
        if handler
            || name == "srcdoc"
            || (name == "style" && STYLE.is_match(value))
            || (ADDRESSES.contains(&name.as_str()) && is_script_address(value, false))
        {
            return (true, position);
        }
        refreshes |= name == "http-equiv";
        addresses |= name == "rel" && value.eq_ignore_ascii_case(b"import");
    }
    let dangerous = (element == "meta" && refreshes) || (element == "link" && addresses);
    (dangerous, position)
}

/// `javascript:…`, also when white space hides it. `alone` is for values that are not known to
/// be addresses, where a sentence may start with the word.
fn is_script_address(value: &[u8], alone: bool) -> bool {
    let mut start = Vec::with_capacity(64);
    start.extend(
        value
            .iter()
            .copied()
            .filter(|byte| !byte.is_ascii_whitespace() && *byte >= 0x20)
            .take(64)
            .map(|byte| byte.to_ascii_lowercase()),
    );
    if start.starts_with(b"data:text/html") || start.starts_with(b"data:image/svg+xml") {
        return !alone || start.contains(&b',');
    }
    let Some(script) = start
        .strip_prefix(b"javascript:")
        .or(start.strip_prefix(b"vbscript:"))
        .or(start.strip_prefix(b"livescript:"))
    else {
        return false;
    };
    // `javascript:;` and `javascript:void(0)` are common in links and do nothing.
    let harmless = script.is_empty() || script == b";" || script.starts_with(b"void(0)");
    !harmless && (!alone || script.iter().any(|byte| b"(`=[".contains(byte)))
}

/// `" onfocus=…`: the value ends the attribute it is placed in and adds another one.
fn leaves_attribute(value: &[u8]) -> bool {
    const EVENTS: [&str; 74] = [
        "abort",
        "activate",
        "afterprint",
        "animationend",
        "animationiteration",
        "animationstart",
        "auxclick",
        "beforecopy",
        "beforecut",
        "beforeinput",
        "beforepaste",
        "beforeprint",
        "beforetoggle",
        "beforeunload",
        "begin",
        "blur",
        "bounce",
        "canplay",
        "canplaythrough",
        "change",
        "click",
        "close",
        "contextmenu",
        "copy",
        "cuechange",
        "cut",
        "dblclick",
        "drag",
        "dragend",
        "dragenter",
        "dragleave",
        "dragover",
        "dragstart",
        "drop",
        "durationchange",
        "end",
        "ended",
        "error",
        "finish",
        "focus",
        "focusin",
        "focusout",
        "hashchange",
        "input",
        "invalid",
        "keydown",
        "keypress",
        "keyup",
        "load",
        "loadeddata",
        "loadstart",
        "message",
        "mousedown",
        "mouseenter",
        "mouseleave",
        "mousemove",
        "mouseout",
        "mouseover",
        "mouseup",
        "pageshow",
        "paste",
        "play",
        "playing",
        "pointerdown",
        "pointerenter",
        "pointerover",
        "popstate",
        "readystatechange",
        "resize",
        "scroll",
        "start",
        "toggle",
        "transitionend",
        "wheel",
    ];
    memchr::memmem::find_iter(value, b"=").any(|equals| {
        let before = value[..equals].trim_ascii_end();
        let length = before
            .iter()
            .rev()
            .take(30)
            .take_while(|byte| byte.is_ascii_alphabetic())
            .count();
        let (before, name) = before.split_at(before.len() - length);
        if name.len() < 5 || !name[..2].eq_ignore_ascii_case(b"on") {
            return false;
        }
        let event = String::from_utf8_lossy(&name[2..]).to_ascii_lowercase();
        EVENTS.contains(&event.as_str())
            && before
                .last()
                .is_none_or(|byte| byte.is_ascii_whitespace() || b"\"'`/;".contains(byte))
            // `?onload=1` as text is not an attempt; code or a quote is.
            && value[equals + 1..]
                .iter()
                .any(|byte| b"(`'\"=".contains(byte))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::check;

    #[test]
    fn detects_scripting() {
        check(
            &CrossSiteScripting,
            true,
            &[
                "<script>alert(1)</script>",
                "<ScRiPt src=//x.test></sCrIpT>",
                "<script\n>x",
                "<script/x>",
                "</script><script>x",
                "<img src=x onerror=alert(1)>",
                "<img/src=x/onerror=alert(1)//",
                "<img src=\"x\"onerror=\"alert(1)\">",
                "<svg onload=alert(1)>",
                "<svg/onload=confirm`1`>",
                "<svg><animate onbegin=alert(1) attributeName=x>",
                "<body onpageshow=alert(1)>",
                "<x contenteditable onblur=y>",
                "<details open ontoggle=x>",
                "<a href=javascript:alert(1)>x</a>",
                "<a href=\"java\tscript:alert(1)\">x</a>",
                "<a href=\"javascript&#58;alert(1)\">x</a>",
                "<iframe src=//x.test>",
                "<object data=x>",
                "<embed src=x>",
                "<base href=//x.test>",
                "<meta http-equiv=refresh content='0;url=//x'>",
                "<form><button formaction=javascript:alert(1)>",
                "<math><a xlink:href=\"javascript:alert(1)\">",
                "<div style=\"width:expression(alert(1))\">",
                "<style>@import 'http://x'</style>",
                "\" onmouseover=\"alert(1)",
                "' autofocus onfocus='alert(1)",
                "x onclick=alert(1)",
                "alert.call(null, 1)",
                "(prompt)(1)",
                "javascript:alert(1)",
                "jav\nascript:alert(1)",
                "data:text/html,<b>",
                "data:text/html;base64,PHNjcmlwdD4=",
                "';alert(1)//",
                "\"-prompt(document.domain)-\"",
                "${alert(1)}",
                "x=document.cookie",
                "eval(atob('YWxlcnQoMSk='))",
                "String.fromCharCode(88,83,83)",
                "top['al'+'ert'](1)",
                "[][(![]+[])[+[]]]",
                "\\u003cscript\\u003ealert(1)",
                "&lt;script&gt;alert(1)&lt;/script&gt;",
                "PHNjcmlwdD5hbGVydCgxKTwvc2NyaXB0Pg==",
                "</textarea><b>x",
                "\u{ff1c}script\u{ff1e}",
            ],
        );
    }

    #[test]
    fn accepts_ordinary_text() {
        check(
            &CrossSiteScripting,
            false,
            &[
                "<b>bold</b> and <i>italic</i>",
                "<p class=\"intro\">Hello</p>",
                "<a href=\"https://example.com/?a=1&b=2\">link</a>",
                "<a href=\"javascript:void(0)\">x</a>",
                "<img src=\"/a.png\" alt=\"on sale = yes\">",
                "a < b and c > d",
                "I <3 you",
                "1<script",
                "a binary <script is incorrect",
                "<scripture>",
                "script",
                "javascript: the good parts",
                "JavaScript:Beginner",
                "on time = good",
                "only=1",
                "online = true",
                "once=2",
                "red alert (level 2)",
                "please confirm (by email)",
                "the document. Cookie recipes",
                "window seat",
                "onload=1",
                "location = Jakarta",
                "function (x) { return x }",
                "email <user@example.com>",
                "data:image/png;base64,iVBORw0KGgo=",
                "<style>p { color: red }</style>",
                "<meta charset=utf-8>",
                "<!-- comment -->",
                "x = [1, 2, 3]",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64)",
            ],
        );
    }
}
