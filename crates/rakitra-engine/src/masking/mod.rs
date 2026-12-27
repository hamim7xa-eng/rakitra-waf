// SPDX-License-Identifier: AGPL-3.0-only

mod record;

pub use record::{MASKED, Recorded};

use crate::decode::percent_decode;

/// Parts of names whose values are secret. Compared without case and punctuation, so that
/// `api_key`, `API-Key` and `userApiKey` all match `apikey`.
const SECRET_NAMES: [&str; 24] = [
    "apikey",
    "accesskey",
    "assertion",
    "auth",
    "bearer",
    "cardnumber",
    "cookie",
    "credential",
    "csrf",
    "cvv",
    "jwt",
    "katasandi",
    "otp",
    "passphrase",
    "passwd",
    "password",
    "pwd",
    "samlresponse",
    "sandi",
    "secret",
    "session",
    "signature",
    "ticket",
    "token",
];
/// Names that are secret as a whole, but too common as a part of other names.
const SECRET_EXACT: [&str; 9] = [
    "code", "key", "nonce", "pass", "pin", "sid", "sig", "state", "pw",
];
const MASK: &str = "***";
/// Values this long that look random are masked whatever their name is.
const TOKEN_LENGTH: usize = 20;

/// Removes secrets before anything is logged or stored (SC-04).
#[derive(Debug, Clone, Default)]
pub struct Masker {
    extra: Vec<String>,
}

impl Masker {
    /// `extra` holds names to mask in addition to the built-in ones.
    pub fn new(extra: &[String]) -> Self {
        Self {
            extra: extra
                .iter()
                .map(|name| normalize(name.as_bytes()))
                .collect(),
        }
    }

    pub fn is_secret_name(&self, name: &[u8]) -> bool {
        let decoded = percent_decode(name, 3);
        let name = normalize(&decoded.value);
        decoded.exhausted
            || SECRET_EXACT.contains(&name.as_str())
            || SECRET_NAMES.iter().any(|secret| name.contains(secret))
            || self
                .extra
                .iter()
                .any(|secret| !secret.is_empty() && name.contains(secret))
    }

    /// A query string that is safe to log: secret values are replaced, the rest is escaped.
    pub fn query(&self, query: &[u8]) -> String {
        let mut output = String::with_capacity(query.len());
        for (index, pair) in query.split(|byte| matches!(byte, b'&' | b';')).enumerate() {
            if index > 0 {
                output.push('&');
            }
            let (name, value) = match pair.iter().position(|byte| *byte == b'=') {
                Some(position) => (&pair[..position], Some(&pair[position + 1..])),
                None => (pair, None),
            };
            if looks_like_token(name) {
                output.push_str(MASK);
            } else {
                output.push_str(&name.escape_ascii().to_string());
            }
            if let Some(value) = value {
                output.push('=');
                if self.is_secret_name(name) || looks_like_token(value) {
                    output.push_str(MASK);
                } else {
                    output.push_str(&value.escape_ascii().to_string());
                }
            }
        }
        output
    }
}

fn normalize(name: &[u8]) -> String {
    name.iter()
        .filter(|byte| byte.is_ascii_alphanumeric())
        .map(|byte| char::from(byte.to_ascii_lowercase()))
        .collect()
}

/// Any part between separators that is long and mixes letters with digits.
fn looks_like_token(value: &[u8]) -> bool {
    let decoded = percent_decode(value, 3);
    decoded.exhausted
        || decoded
            .value
            .split(|byte| {
                !byte.is_ascii_alphanumeric() && !matches!(byte, b'-' | b'_' | b'+' | b'=')
            })
            .any(|part| {
                part.len() >= TOKEN_LENGTH
                    && part.iter().any(u8::is_ascii_digit)
                    && part.iter().any(u8::is_ascii_alphabetic)
            })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_secret_names() {
        let masker = Masker::new(&["NIK".into()]);
        for query in [
            "password=a",
            "user%5Bpassword%5D=a",
            "pass%77ord=a",
            "API-Key=a",
            "userApiKey=a",
            "access_token=a",
            "sid=a",
            "session_id=a",
            "code=a",
            "nik=a",
            "no_nik=a",
            "kata_sandi=a",
            "a%2525255b=a",
        ] {
            assert!(masker.query(query.as_bytes()).ends_with("=***"), "{query}");
        }
    }

    #[test]
    fn masks_values_that_look_like_tokens() {
        let masker = Masker::default();
        assert_eq!(masker.query(b"x=eyJhbGciOiJIUzI1NiJ9.e30.abc"), "x=***");
        assert_eq!(masker.query(b"9f86d081884c7d659a2feaa0c55ad015"), "***");
    }

    #[test]
    fn keeps_what_is_useful() {
        let query = "file=../../etc/passwd&q=running+shoes&page=2&postcode=40123";
        assert_eq!(Masker::default().query(query.as_bytes()), query);
        assert_eq!(Masker::default().query(b"a=\n\""), r#"a=\n\""#);
    }
}
