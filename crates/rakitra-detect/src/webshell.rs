// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::LazyLock;

use rakitra_engine::{Detector, Inspection, Match, Source};
use regex::bytes::RegexSet;

use crate::patterns;

/// Backdoors that are being uploaded, or used when they are already in place (DT-18).
pub struct Webshell;

static NAMES: LazyLock<RegexSet> = LazyLock::new(|| {
    patterns(&[
        r"/(?:c99|c100|r57|wso\d*|b374k|alfa(?:shell)?|indoxploit|webshell|web-shell|phpshell|cmd|shell\d*|backdoor|adminer-shell|weevely|chopper|antsword|behinder|godzilla|filesman|mini-?shell|0x\w{0,8}shell)\.(?:php\d?|phtml|asp|aspx|ashx|jsp|jspx|cgi|pl)(?:/|$)",
        // Scripts in folders that only hold uploads.
        r"/(?:upload(?:s|files?|ed)?|files|images|img|media|avatars?|attachments?)/(?:[\w.-]+/){0,5}[\w.-]+\.(?:php\d?|phtml|phar|asp|aspx|ashx|jsp|jspx)(?:\.(?:jpe?g|png|gif|txt))?(?:/|$)",
    ])
});

static CONTENT: LazyLock<RegexSet> = LazyLock::new(|| {
    patterns(&[
        r"<\?(?:php|=)?[^?]*\b(?:eval|assert|system|exec|shell_exec|passthru|popen|proc_open|pcntl_exec|create_function|call_user_func(?:_array)?|move_uploaded_file)\s*\(",
        r"<\?(?:php|=)?[^?]*\$_(?:get|post|request|cookie|server|files)\b",
        r"<\?(?:php|=)?\s*[^?]*(?:base64_decode|gzinflate|str_rot13)\s*\(",
        r"<\?=\s*`",
        r"<%[^%]*(?:getruntime\s*\(|processbuilder|createobject\s*\(|process\.start|eval\s*\(?\s*request|execute\s*\(?\s*request|definclass|defineclass)",
        r"<jsp:(?:scriptlet|declaration)>|<script\s+[^>]*runat\s*=\s*['\x22]?server",
        r"^#!\s*/(?:usr/)?(?:local/)?bin/",
        r"__halt_compiler\s*\(",
    ])
});

impl Detector for Webshell {
    fn inspect(&self, input: &Inspection<'_>) -> Result<Option<Match>, String> {
        for file in &input.files {
            input.check_time()?;
            if CONTENT.is_match(&file.content) {
                return Ok(Some(Match {
                    location: file.location.clone(),
                }));
            }
        }
        input.find(&[Source::Path, Source::Body], |field, value| {
            if field.location.source == Source::Path {
                NAMES.is_match(value)
            } else {
                CONTENT.is_match(value)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use rakitra_engine::Request;

    use super::*;
    use crate::testing::request;

    fn path(path: &str) -> bool {
        request(
            &Webshell,
            &Request {
                path: path.as_bytes(),
                ..Request::default()
            },
        )
    }

    fn upload(content: &[u8]) -> bool {
        request(
            &Webshell,
            &Request {
                path: b"/upload",
                headers: &[("content-type", b"image/png")],
                body: content,
                ..Request::default()
            },
        )
    }

    #[test]
    fn detects_use() {
        for target in [
            "/c99.php",
            "/x/shell.php",
            "/wso2.php",
            "/uploads/2024/a.php",
            "/uploadfiles/a.php.jpeg",
        ] {
            assert!(path(target), "missed {target}");
        }
        for target in [
            "/index.php",
            "/uploads/a.png",
            "/shell",
            "/eggshell.php",
            "/images/",
        ] {
            assert!(!path(target), "false positive for {target}");
        }
    }

    #[test]
    fn detects_content() {
        for content in [
            &b"<?php eval($_POST['x']); ?>"[..],
            b"\x89PNG\r\n\x1a\nabc<?php system($_GET[0]);",
            b"<?=`$_GET[0]`?>",
            b"<%@page import=\"java.util.*\"%><% Runtime.getRuntime().exec(\"id\"); %>",
            b"<%eval request(\"x\")%>",
            b"#!/bin/sh\nid",
        ] {
            assert!(upload(content), "missed {}", content.escape_ascii());
        }
        assert!(!upload(b"\x89PNG\r\n\x1a\nabc<? xyz %>"));
        assert!(!upload(b"<?xml version=\"1.0\"?><svg></svg>"));
    }
}
