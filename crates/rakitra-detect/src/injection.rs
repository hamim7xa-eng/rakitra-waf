// SPDX-License-Identifier: AGPL-3.0-only
//! Smaller detectors (DT-04) and broken bodies.

use std::sync::LazyLock;

use rakitra_engine::{Detector, Inspection, Location, Match, Source};
use regex::bytes::RegexSet;

use crate::patterns;

/// External entities, entity expansion and XInclude, in bodies, parameters and uploaded files.
pub struct Xxe;

static XXE: LazyLock<RegexSet> = LazyLock::new(|| {
    patterns(&[
        r"<!entity\s",
        // The document types of HTML pages are public, and harmless without a subset.
        r"<!doctype\s+[^>\[]*\ssystem\s",
        r"<!doctype\s+[^>\[]*\[[^\]]*%",
        r"<(?:\w+:)?include\s[^>]*\bhref\s*=[^>]*(?:file:|http|parse\s*=)",
        r"<\?xml-stylesheet\s[^>]*href\s*=\s*['\x22](?:https?:|file:|//)",
        r"\bxmlns(?::\w+)?\s*=\s*['\x22]http://www\.w3\.org/2001/xinclude",
    ])
});

impl Detector for Xxe {
    fn inspect(&self, input: &Inspection<'_>) -> Result<Option<Match>, String> {
        for file in &input.files {
            input.check_time()?;
            if looks_like_xml(&file.content) && XXE.is_match(&file.content) {
                return Ok(Some(Match {
                    location: file.location.clone(),
                }));
            }
        }
        input.find(
            &[Source::Query, Source::Body, Source::Cookie],
            |_, value| XXE.is_match(value),
        )
    }
}

/// Entities in the middle of an image or archive are never read.
fn looks_like_xml(content: &[u8]) -> bool {
    let content = content.strip_prefix(b"\xef\xbb\xbf").unwrap_or(content);
    content.trim_ascii_start().first() == Some(&b'<')
}

/// LDAP filters that change the one of the application.
pub struct Ldap;

static LDAP: LazyLock<RegexSet> = LazyLock::new(|| {
    const NAMES: &str = r"(?:uid|cn|sn|ou|dc|dn|mail|objectclass|objectcategory|samaccountname|userpassword|username|user|password|pass|gidnumber|uidnumber|memberof|member|givenname|displayname|department|telephonenumber|homedirectory|description|admin)";
    let filter = format!(r"\)\s*\(\s*(?:[|&!]\s*\(\s*)?{NAMES}\s*(?:[~<>]?=|:=)");
    let start = format!(r"^\s*\*?\s*\(\s*[|&!]\s*\(\s*{NAMES}\s*[~<>]?=");
    patterns(&[
        &filter,
        &start,
        r"\*\s*\)\s*\(\s*[|&!(]",
        r"\)\s*\(\s*[|&]\s*(?:\(|\)|$)",
        r"^\*\)+\s*(?:\(|%00|\x00|$)",
        r"\*\)\s*\)\s*(?:%00|\x00)",
    ])
});

impl Detector for Ldap {
    fn inspect(&self, input: &Inspection<'_>) -> Result<Option<Match>, String> {
        input.find(
            &[Source::Query, Source::Body, Source::Cookie],
            |_, value| value.contains(&b')') && LDAP.is_match(value),
        )
    }
}

/// XPath expressions. Conditions such as `' or '1'='1` are found by the SQL detector.
pub struct XPath;

static XPATH: LazyLock<RegexSet> = LazyLock::new(|| {
    patterns(&[
        r"(?:'|\x22|\]|\)|\bor|\band)\s*(?:or|and|\|)?\s*(?:count|name|local-name|string-length|starts-with|normalize-space|namespace-uri)\s*\(\s*(?:/|\.|\)|name\s*\(|parent::|child::|self::|\*)",
        r"\b(?:count|name|local-name|string-length|substring)\s*\(\s*(?:/{1,2}[\w*]|parent::|child::|/\*)",
        r"/(?:text|node|comment|processing-instruction)\s*\(\s*\)",
        r"\bposition\s*\(\s*\)\s*(?:=|<|>)",
        r"\b(?:ancestor|child|descendant|following|parent|preceding|attribute|self|namespace)(?:-or-self|-sibling)?::(?:\*|node\s*\(|text\s*\(|\w+\s*\[)",
        r"\]\s*\|\s*/{1,2}(?:\w|\*)",
        r"/\*\[\s*(?:\d+|name|local-name|contains)",
        r"\bdoc(?:-available)?\s*\(\s*(?:concat\s*\(|['\x22](?:https?|file):)",
    ])
});

impl Detector for XPath {
    fn inspect(&self, input: &Inspection<'_>) -> Result<Option<Match>, String> {
        input.find(
            &[Source::Query, Source::Body, Source::Cookie],
            |_, value| XPATH.is_match(value),
        )
    }
}

/// Line breaks that add headers or a whole response.
pub struct Crlf;

static HEADERS: LazyLock<RegexSet> = LazyLock::new(|| {
    patterns(&[
        r"[\r\n]\s*(?:set-cookie|location|content-type|content-length|content-disposition|transfer-encoding|access-control-[a-z-]+|x-[a-z-]+|refresh|link|host|status)\s*:",
        r"[\r\n]\s*(?:http/\d|(?:get|post|put|head|delete|options)\s+\S+\s+http/\d)",
    ])
});
/// Letters and code samples in a text area contain `Location:`, so bodies need clearer signs.
static HEADERS_IN_BODY: LazyLock<RegexSet> = LazyLock::new(|| {
    patterns(&[
        r"^[^\r\n]*\r?\n\s*set-cookie\s*:\s*[\w.-]+=",
        r"^[^\r\n]*\r\n\r\n\s*http/\d\.\d\s+\d{3}",
    ])
});

impl Detector for Crlf {
    fn inspect(&self, input: &Inspection<'_>) -> Result<Option<Match>, String> {
        let sources = [
            Source::Path,
            Source::Query,
            Source::Cookie,
            Source::Header,
            Source::Body,
        ];
        input.find(&sources, |field, value| {
            value.iter().any(|byte| matches!(byte, b'\r' | b'\n'))
                && match field.location.source {
                    Source::Path => true,
                    Source::Body => HEADERS_IN_BODY.is_match(value),
                    _ => HEADERS.is_match(value),
                }
        })
    }
}

/// Bodies that do not follow their own format, which the application may read differently.
pub struct MalformedBody;

impl Detector for MalformedBody {
    fn inspect(&self, input: &Inspection<'_>) -> Result<Option<Match>, String> {
        Ok(input.malformed.map(|part| Match {
            location: Location::new(Source::Body, part),
        }))
    }
}

#[cfg(test)]
mod tests {
    use rakitra_engine::Request;

    use super::*;
    use crate::testing::{check, in_query, request};

    #[test]
    fn external_entities() {
        check(
            &Xxe,
            true,
            &[
                "<?xml version=\"1.0\"?><!DOCTYPE a [<!ENTITY x SYSTEM \"file:///etc/passwd\">]><a>&x;</a>",
                "<!DOCTYPE a [<!ENTITY % x SYSTEM 'http://x.test/a.dtd'> %x;]>",
                "<!DOCTYPE a SYSTEM \"http://x.test/a.dtd\">",
                "<!DOCTYPE a [<!ENTITY a 'aa'><!ENTITY b '&a;&a;'>]>",
                "<foo xmlns:xi=\"http://www.w3.org/2001/XInclude\"><xi:include parse=\"text\" href=\"file:///x\"/></foo>",
            ],
        );
        check(
            &Xxe,
            false,
            &[
                "<!DOCTYPE html><p>x</p>",
                "<!DOCTYPE html PUBLIC \"-//W3C//DTD XHTML 1.0 Strict//EN\" \"http://www.w3.org/TR/xhtml1/DTD/xhtml1-strict.dtd\">",
                "<a>entity system</a>",
            ],
        );
        let body = Request {
            path: b"/",
            body: b"<!DOCTYPE a [<!ENTITY x SYSTEM 'file:///x'>]><a>&x;</a>",
            ..Request::default()
        };
        assert!(request(&Xxe, &body));
    }

    #[test]
    fn ldap() {
        check(
            &Ldap,
            true,
            &[
                "*)(uid=*))(|(uid=*",
                "*)(&",
                "admin)(&)",
                "x)(|(password=*)",
                "*)(objectClass=*",
                "(&(uid=admin)(x=1))",
            ],
        );
        check(
            &Ldap,
            false,
            &[
                "f(a)(b)",
                "(1)(2)",
                "5 * (3 + 2)",
                "(a) (b=c)",
                "**bold** (x)",
            ],
        );
    }

    #[test]
    fn xpath() {
        check(
            &XPath,
            true,
            &[
                "' or count(/*)=1 or 'a'='b",
                "x'] | //user/*[contains(*,'",
                "' and count(/comment())=1 and '1'='1",
                "//user[position()=1]/child::node()[position()=2]",
                "string-length(name(/*[1]))=4",
                "/*/user/text()",
            ],
        );
        check(
            &XPath,
            false,
            &[
                "parent::__construct()",
                "li::after { }",
                "count (all) names",
                "/a/b/c",
                "a | b",
                "position: left",
            ],
        );
    }

    #[test]
    fn header_injection() {
        assert!(in_query(&Crlf, "x\r\nSet-Cookie: a=b"));
        assert!(in_query(&Crlf, "x\nLocation: http://x.test"));
        assert!(in_query(&Crlf, "x\r\n\r\nHTTP/1.1 200 OK"));
        assert!(!in_query(&Crlf, "line one\r\nline two: text"));
        let path = Request {
            path: b"/a%0d%0ab",
            ..Request::default()
        };
        assert!(request(&Crlf, &path));
        let letter = Request {
            path: b"/",
            body: b"text=Dear all,%0d%0aLocation: Jakarta%0d%0aHost: Alex",
            ..Request::default()
        };
        assert!(!request(&Crlf, &letter));
    }

    #[test]
    fn broken_bodies() {
        let send = |body| {
            request(
                &MalformedBody,
                &Request {
                    path: b"/",
                    headers: &[("content-type", b"application/json")],
                    body,
                    ..Request::default()
                },
            )
        };
        assert!(send(b"{\"a\":"));
        assert!(!send(b"{\"a\":1}"));
    }
}
