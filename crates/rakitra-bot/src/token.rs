// SPDX-License-Identifier: AGPL-3.0-only

use std::time::{SystemTime, UNIX_EPOCH};

use openssl::hash::MessageDigest;
use openssl::memcmp;
use openssl::pkey::{PKey, Private};
use openssl::sign::Signer;

/// Signs what visitors keep, so that nothing has to be stored for them.
pub struct Tokens {
    key: PKey<Private>,
}

impl std::fmt::Debug for Tokens {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Tokens")
    }
}

/// Seconds since 1970.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

/// Text that cannot be guessed.
pub fn random() -> Result<String, getrandom::Error> {
    let mut raw = [0; 16];
    getrandom::fill(&mut raw)?;
    Ok(hex(&raw))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(text.get(at..at + 2)?, 16).ok())
        .collect()
}

impl Tokens {
    /// With a key of its own. Tokens end when the service restarts.
    pub fn new() -> Result<Self, String> {
        let mut secret = [0; 32];
        getrandom::fill(&mut secret).map_err(|error| error.to_string())?;
        let key = PKey::hmac(&secret).map_err(|error| error.to_string())?;
        Ok(Self { key })
    }

    fn mac(&self, text: &str) -> Option<Vec<u8>> {
        let mut signer = Signer::new(MessageDigest::sha256(), &self.key).ok()?;
        signer.sign_oneshot_to_vec(text.as_bytes()).ok()
    }

    /// A token that says `payload` until `until`. It only counts for the same `purpose` and
    /// `binding`, which are not part of it.
    pub fn sign(&self, purpose: &str, binding: &str, until: u64, payload: &str) -> Option<String> {
        let payload = hex(payload.as_bytes());
        let mac = self.mac(&format!("{purpose}\n{binding}\n{until}\n{payload}"))?;
        Some(format!("{until}.{payload}.{}", hex(&mac)))
    }

    /// The payload and end of a token that is genuine and not over.
    pub fn read(
        &self,
        purpose: &str,
        binding: &str,
        token: &str,
        at: u64,
    ) -> Option<(String, u64)> {
        let mut parts = token.split('.');
        let (until, payload, mac) = (parts.next()?, parts.next()?, parts.next()?);
        if parts.next().is_some() {
            return None;
        }
        let end: u64 = until.parse().ok()?;
        let expected = self.mac(&format!("{purpose}\n{binding}\n{until}\n{payload}"))?;
        let given = unhex(mac)?;
        if given.len() != expected.len() || !memcmp::eq(&given, &expected) || end <= at {
            return None;
        }
        Some((String::from_utf8(unhex(payload)?).ok()?, end))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_reads_what_it_signed() {
        let tokens = Tokens::new().unwrap();
        let token = tokens
            .sign("pass", "shop 203.0.113.7", 100, "data")
            .unwrap();
        let read = |purpose, binding, token: &str, at| tokens.read(purpose, binding, token, at);
        assert_eq!(
            read("pass", "shop 203.0.113.7", &token, 99),
            Some(("data".into(), 100))
        );
        // Over, for another purpose, of another address, or changed.
        assert_eq!(read("pass", "shop 203.0.113.7", &token, 100), None);
        assert_eq!(read("gate", "shop 203.0.113.7", &token, 99), None);
        assert_eq!(read("pass", "shop 203.0.113.8", &token, 99), None);
        let later = token.replacen("100", "900", 1);
        assert_eq!(read("pass", "shop 203.0.113.7", &later, 99), None);
        let other = Tokens::new().unwrap();
        assert_eq!(other.read("pass", "shop 203.0.113.7", &token, 99), None);
    }
}
