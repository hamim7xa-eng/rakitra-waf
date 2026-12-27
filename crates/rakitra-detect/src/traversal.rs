// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::LazyLock;

use rakitra_engine::{Detector, Inspection, Match, Source};
use regex::bytes::RegexSet;

use crate::{TEXT, patterns};

/// Detects `..` path segments, and the files such attacks are after.
///
/// Input encoded in more layers than are decoded counts as a match, because its real content is
/// unknown.
pub struct PathTraversal;

impl Detector for PathTraversal {
    fn inspect(&self, input: &Inspection<'_>) -> Result<Option<Match>, String> {
        input.find(TEXT, |field, value| {
            let climbs = match field.location.source {
                Source::Path => has_parent_segment(value),
                Source::Query | Source::FileName | Source::Cookie => {
                    has_separator(value) && has_parent_segment(value)
                }
                // Source code and articles mention relative paths, but not as their only content.
                _ => {
                    has_separator(value)
                        && !value.iter().any(u8::is_ascii_whitespace)
                        && has_parent_segment(value)
                }
            };
            let addressed = matches!(
                field.location.source,
                Source::Path | Source::Query | Source::Body
            );
            climbs || (addressed && field.exhausted) || FILES.is_match(value)
        })
    }
}

static FILES: LazyLock<RegexSet> = LazyLock::new(|| {
    patterns(&[
        r"(?:^|[/\\=:])etc[/\\]+(?:\.[/\\]+)*(?:passwd|shadow|group|hosts|issue|motd|sudoers|crontab|my\.cnf|mysql|apache2?|httpd|nginx|ssh)\b",
        r"(?:^|[/\\])proc[/\\]+(?:self|version|cmdline|\d+)\b",
        r"(?:^|[/\\])(?:windows|winnt)[/\\]+(?:win\.ini|system32|system\.ini|repair)|\bboot\.ini\b",
        r"(?:^|[/\\])(?:web-inf|meta-inf)[/\\]",
        r"(?:^|[/\\])\.(?:htaccess|htpasswd|bash_history|ssh[/\\]|aws[/\\]|git[/\\](?:config|head|index|logs)|svn[/\\](?:entries|wc\.db)|env(?:\.\w+)?$)",
        r"\bwp-config\.php(?:[~.]|$)",
        r"^\s*file:/",
    ])
});

fn is_separator(byte: &u8) -> bool {
    matches!(byte, b'/' | b'\\')
}

fn has_separator(value: &[u8]) -> bool {
    value.iter().any(is_separator)
}

/// A NUL byte also ends a segment, since C based applications stop reading there. So does `;`,
/// which starts a path parameter in Java servers (`/..;/`). `....//` becomes `../` in
/// applications that remove `../` once.
fn has_parent_segment(value: &[u8]) -> bool {
    value
        .split(|byte| is_separator(byte) || matches!(byte, 0 | b';'))
        .any(|part| part == b".." || part == b"....")
}

#[cfg(test)]
mod tests {
    use rakitra_engine::Request;

    use super::*;
    use crate::testing::request;

    fn matches(target: &str) -> bool {
        let (path, query) = match target.split_once('?') {
            Some((path, query)) => (path, Some(query.as_bytes())),
            None => (target, None),
        };
        request(
            &PathTraversal,
            &Request {
                method: "GET",
                path: path.as_bytes(),
                query,
                ..Request::default()
            },
        )
    }

    #[test]
    fn detects_traversal() {
        for target in [
            "/../etc/passwd",
            "/static/%2e%2e/%2e%2e/etc/passwd",
            "/static/..%2fsecret",
            "/static/%252e%252e%252fsecret",
            "/static/..\\secret",
            "/app/..;/manager",
            "/static/%c0%ae%c0%ae/secret",
            "/static/%u002e%u002e/secret",
            "/download?file=../../etc/passwd",
            "/download?a=1&file=%2e%2e%2fsecret",
            "/download?%2e%2e%2fsecret",
            "/download?file=%2525252e",
            "/download?file=....//....//secret",
            "/download?file=/etc/passwd",
            "/download?file=c:\\windows\\win.ini",
            "/download?file=file:///x",
            "/download?file=Li4vLi4vZXRjL3Bhc3N3ZA==",
            "/.git/config",
            "/.env",
            "/WEB-INF/web.xml",
            "/wp-config.php.bak",
        ] {
            assert!(matches(target), "missed {target}");
        }
    }

    #[test]
    fn accepts_ordinary_requests() {
        for target in [
            "/",
            "/products/1?color=red",
            "/a..b/file...txt",
            "/.well-known/acme-challenge/x",
            "/search?q=wait..",
            "/search?q=..",
            "/search?diskon=100%25",
            "/search?url=https://example.com/a/b",
            "/docs/.environment",
            "/etc/",
            "/profile?file=photo.jpg",
        ] {
            assert!(!matches(target), "false positive for {target}");
        }
    }

    #[test]
    fn accepts_relative_paths_in_text() {
        let body = |body: &'static [u8]| {
            request(
                &PathTraversal,
                &Request {
                    path: b"/",
                    body,
                    ..Request::default()
                },
            )
        };
        assert!(!body(br#"{"code":"import x from '../lib/x'"}"#));
        assert!(body(br#"{"file":"../../secret"}"#));
    }
}
