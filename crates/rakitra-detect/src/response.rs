// SPDX-License-Identifier: AGPL-3.0-only
//! What an application should not tell its visitors (DT-11).

use std::collections::HashSet;
use std::sync::LazyLock;

use rakitra_engine::{Response, ResponseDetector};
use regex::bytes::{Regex, RegexSet};

use crate::patterns;

/// Different card numbers in one response before it counts as a leak. A page with the visitor's
/// own card, or a random number that happens to be valid, is not one.
const CARDS: usize = 3;

/// Keys, credentials and lists of payment cards.
pub struct DataLeak;

static SECRETS: LazyLock<RegexSet> = LazyLock::new(|| {
    patterns(&[
        r"-----begin (?:[a-z]+ )*private key(?: block)?-----",
        r"\baws_secret_access_key\b\s*[=:]\s*['\x22]?[a-z0-9/+]{40}",
        r"\b(?:mysql|postgres(?:ql)?|mongodb(?:\+srv)?|redis|amqps?)://[^\s:/@'\x22<]+:[^\s@'\x22<]+@",
        r"^root:[^:\n]*:0:0:",
        r"\nroot:[^:\n]*:0:0:",
        r"<title>phpinfo\(\)</title>",
    ])
});

#[allow(clippy::expect_used)]
static CARD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:4\d{3}|5[1-5]\d{2}|2[2-7]\d{2}|3[47]\d{2}|35\d{2}|6011|65\d{2})[ -]?\d{4,6}[ -]?\d{4,5}(?:[ -]?\d{4})?\b")
        .expect("built-in pattern is valid")
});

impl ResponseDetector for DataLeak {
    fn inspect(&self, response: &Response<'_>) -> Result<Option<&'static str>, String> {
        if SECRETS.is_match(response.body) {
            return Ok(Some("secret"));
        }
        let mut cards = HashSet::new();
        for found in CARD.find_iter(response.body) {
            let digits: Vec<u8> = found
                .as_bytes()
                .iter()
                .filter(|byte| byte.is_ascii_digit())
                .map(|byte| byte - b'0')
                .collect();
            if (15..=16).contains(&digits.len()) && is_luhn(&digits) {
                cards.insert(digits);
                if cards.len() >= CARDS {
                    return Ok(Some("card"));
                }
            }
        }
        Ok(None)
    }
}

fn is_luhn(digits: &[u8]) -> bool {
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(index, digit)| {
            let digit = u32::from(*digit);
            match (index % 2, digit) {
                (0, digit) => digit,
                (_, digit) if digit > 4 => digit * 2 - 9,
                (_, digit) => digit * 2,
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

/// Stack traces and database errors.
pub struct ErrorLeak;

static ERRORS: LazyLock<RegexSet> = LazyLock::new(|| {
    patterns(&[
        r"\bat [\w.$<>]+\([\w$]+\.(?:java|kt|scala|groovy):\d+\)",
        r"\btraceback \(most recent call last\)",
        r"\bfile \x22[^\x22\n]+\.py\x22, line \d+, in ",
        r"(?:<b>)?(?:fatal error|parse error|warning|notice|uncaught \w+)(?:</b>)?:[^\n]+ in (?:<b>)?[^\s<]+\.php(?:</b>)?(?: on line |:)(?:<b>)?\d+",
        r"\bat [\w.`<>\[\], ]+\([^)\n]*\) in [^\n]+\.(?:cs|vb):line \d+",
        r"server error in '[^'\n]*' application",
        r"\bat (?:[\w.<>\[\] ]+ \()?(?:/|[a-z]:\\|file:///|node:)[^\n():]+(?:\.[cm]?[jt]s)?:\d+:\d+\)?",
        r"\bgoroutine \d+ \[running\]:",
        r"\bthread '[^'\n]+' (?:\(\d+\) )?panicked at ",
        r"you have an error in your sql syntax",
        r"\bora-\d{5}: ",
        r"\bsqlstate\[\w{5}\]",
        r"\bpg::\w+error\b|\bpsqlexception\b|\bpg_query\(\)",
        r"unclosed quotation mark after the character string|\bmicrosoft ole db provider for ",
        r"\bsqlite(?:3::|\.)?\w*(?:exception|error)\b: ",
        r"\bmysql_fetch_\w+\(\)|\bmysqli?_\w+\(\) expects ",
    ])
});

impl ResponseDetector for ErrorLeak {
    fn inspect(&self, response: &Response<'_>) -> Result<Option<&'static str>, String> {
        Ok(ERRORS.is_match(response.body).then_some("error"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(detector: &dyn ResponseDetector, body: &str) -> Option<&'static str> {
        let response = Response {
            status: 200,
            body: body.as_bytes(),
        };
        detector.inspect(&response).unwrap()
    }

    #[test]
    fn detects_secrets() {
        for body in [
            "-----BEGIN RSA PRIVATE KEY-----\nMII",
            "DATABASE_URL=postgres://app:hunter2@db/app",
            "root:x:0:0:root:/root:/bin/bash",
        ] {
            assert_eq!(found(&DataLeak, body), Some("secret"), "{body}");
        }
        for body in [
            "-----BEGIN CERTIFICATE-----",
            "postgres://localhost/app",
            "root: x",
        ] {
            assert_eq!(found(&DataLeak, body), None, "{body}");
        }
    }

    #[test]
    fn detects_lists_of_cards() {
        // Published test numbers.
        let list = "4111 1111 1111 1111, 5555-5555-5555-4444, 378282246310005";
        assert_eq!(found(&DataLeak, list), Some("card"));
        assert_eq!(found(&DataLeak, "4111 1111 1111 1111"), None);
        let repeated = "4111111111111111 4111111111111111 4111111111111111";
        assert_eq!(found(&DataLeak, repeated), None);
        let invalid = "4111111111111112, 5555555555554445, 378282246310006";
        assert_eq!(found(&DataLeak, invalid), None);
    }

    #[test]
    fn detects_errors() {
        for body in [
            "java.lang.NullPointerException\n\tat com.shop.Cart.add(Cart.java:42)",
            "Traceback (most recent call last):\n  File \"/app/x.py\", line 3, in <module>",
            "<b>Warning</b>: include(x): failed in <b>/var/www/a.php</b> on line <b>3</b>",
            "TypeError: x\n    at Object.<anonymous> (/srv/app/index.js:10:5)",
            "You have an error in your SQL syntax; check the manual",
            "SQLSTATE[42S02]: Base table not found",
            "ORA-00933: SQL command not properly ended",
            "Server Error in '/' Application.",
            "goroutine 1 [running]:",
        ] {
            assert_eq!(found(&ErrorLeak, body), Some("error"), "{body}");
        }
        for body in [
            "Warning: the shop closes at 17:00",
            "Meet at the station (gate 3)",
            "Page not found",
        ] {
            assert_eq!(found(&ErrorLeak, body), None, "{body}");
        }
    }
}
