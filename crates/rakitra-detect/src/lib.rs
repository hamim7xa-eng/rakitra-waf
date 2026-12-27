// SPDX-License-Identifier: AGPL-3.0-only
//! Attack detectors. Every one of them takes time linear in the size of the input.

mod command;
mod injection;
mod response;
mod sql;
mod ssrf;
mod traversal;
mod upload;
mod webshell;
mod xss;

pub use command::CommandInjection;
pub use injection::{Crlf, Ldap, MalformedBody, XPath, Xxe};
pub use response::{DataLeak, ErrorLeak};
pub use sql::{SqlInjection, looks_like_sql_injection};
pub use ssrf::Ssrf;
pub use traversal::PathTraversal;
pub use upload::{Upload, UploadPolicy};
pub use webshell::Webshell;
pub use xss::{CrossSiteScripting, looks_like_scripting};

use rakitra_engine::Source;
use regex::bytes::RegexSet;

/// Every value that is text, wherever it is in the request.
const TEXT: &[Source] = &[
    Source::Path,
    Source::Query,
    Source::Header,
    Source::Cookie,
    Source::Body,
    Source::FileName,
];

/// Compiles built-in patterns, which ignore case and do not require valid UTF-8.
#[allow(clippy::expect_used)]
fn patterns(list: &[&str]) -> RegexSet {
    // All of them are constants that the tests of this crate compile.
    regex::bytes::RegexSetBuilder::new(list)
        .case_insensitive(true)
        .unicode(false)
        .size_limit(64 * 1024 * 1024)
        .build()
        .expect("built-in pattern is valid")
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use rakitra_engine::{Detector, Inspection, Limits, Request};

    use super::*;

    /// Input that makes careless matching look back or ahead over everything, over and over.
    #[test]
    fn time_is_linear() {
        let detectors: [(&str, &dyn Detector); 9] = [
            ("sql", &SqlInjection),
            ("xss", &CrossSiteScripting),
            ("command", &CommandInjection),
            ("traversal", &PathTraversal),
            ("ssrf", &Ssrf),
            ("xxe", &Xxe),
            ("ldap", &Ldap),
            ("xpath", &XPath),
            ("webshell", &Webshell),
        ];
        let seeds = [
            "<",
            "</title><",
            "<style ",
            "<a ",
            "<a b=",
            "'",
            "' or ",
            "(",
            "/*",
            "or a(",
            "select a,",
            "{{",
            "${",
            "<?",
            "<%",
            "$ ",
            "\"",
            "on=",
            "onload=",
            "&#",
            "\\u",
            "../a",
            "[]",
            ")(",
        ];
        for seed in seeds {
            let time = |size: usize, detector: &dyn Detector| {
                let body = seed.repeat(size / seed.len());
                let request = Request {
                    path: b"/",
                    headers: &[("content-type", b"text/x")],
                    body: body.as_bytes(),
                    ..Request::default()
                };
                let limits = Limits {
                    time: Duration::from_secs(60),
                    parameters: usize::MAX,
                    ..Limits::default()
                };
                let input = Inspection::new(&request, &limits);
                let start = std::time::Instant::now();
                let _ = detector.inspect(&input).unwrap();
                start.elapsed()
            };
            for (name, detector) in detectors {
                let small = time(20_000, detector);
                let large = time(200_000, detector);
                // Ten times the input may take ten times as long, not a hundred times.
                assert!(
                    large < small * 40 + Duration::from_millis(50),
                    "{name} on {seed:?}: {small:?}, then {large:?}"
                );
            }
        }
    }
}

#[cfg(test)]
mod testing {
    use rakitra_engine::{Detector, Inspection, Limits, Request};

    /// Whether `value` is reported when it arrives as a query parameter (without encoding
    /// characters that separate parameters).
    pub fn in_query(detector: &dyn Detector, value: &str) -> bool {
        let mut query = "q=".to_owned();
        for byte in value.bytes() {
            query.push_str(&format!("%{byte:02x}"));
        }
        request(
            detector,
            &Request {
                method: "GET",
                path: b"/search",
                query: Some(query.as_bytes()),
                ..Request::default()
            },
        )
    }

    pub fn request(detector: &dyn Detector, request: &Request<'_>) -> bool {
        let limits = Limits {
            time: std::time::Duration::from_secs(60),
            ..Limits::default()
        };
        detector
            .inspect(&Inspection::new(request, &limits))
            .unwrap()
            .is_some()
    }

    /// Reports every value that is not judged as `expected`, instead of only the first.
    pub fn check(detector: &dyn Detector, expected: bool, values: &[&str]) {
        let wrong: Vec<_> = values
            .iter()
            .filter(|value| in_query(detector, value) != expected)
            .collect();
        assert!(wrong.is_empty(), "should be {expected}: {wrong:#?}");
    }
}
