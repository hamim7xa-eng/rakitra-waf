// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::hash_map::RandomState;
use std::collections::{HashMap, VecDeque};
use std::hash::BuildHasher;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Keys that are tracked at once. Attackers choose the usernames, so memory must have a bound.
const MOST: usize = 100_000;
/// Longest username that is read from a body.
const LONGEST_NAME: usize = 256;

/// At most `attempts` failed logins in every `window`, then nothing for `lock`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lockout {
    pub attempts: u32,
    pub window: Duration,
    pub lock: Duration,
}

/// Counts failed logins (AB-02). Attempts that wait for their answer count as well, so that
/// guesses sent at the same time get no further than guesses sent one by one. Keys are only kept
/// as hashes, so usernames are not held in memory (SC-04).
#[derive(Debug, Default)]
pub struct LoginGuard {
    hasher: RandomState,
    records: Mutex<HashMap<u64, Record>>,
}

/// Someone who is locked out, for display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Locked {
    pub id: u64,
    /// What the caller of [`LoginGuard::begin`] said about the key.
    pub label: String,
    pub seconds_left: u64,
}

#[derive(Debug)]
struct Record {
    label: String,
    lockout: Lockout,
    failures: VecDeque<Instant>,
    waiting: u32,
    locked_until: Option<Instant>,
}

impl Record {
    fn forget(&mut self, at: Instant) {
        if self.locked_until.is_some_and(|until| until <= at) {
            self.locked_until = None;
        }
        let window = self.lockout.window;
        while self
            .failures
            .front()
            .is_some_and(|failed| at.saturating_duration_since(*failed) >= window)
        {
            self.failures.pop_front();
        }
    }

    fn is_idle(&self) -> bool {
        self.failures.is_empty() && self.waiting == 0 && self.locked_until.is_none()
    }
}

/// A login that is on its way to the application. Dropping it counts as neither success nor
/// failure.
#[derive(Debug)]
pub struct Attempt {
    guard: Arc<LoginGuard>,
    /// Absent when the guard is full.
    key: Option<u64>,
}

impl Attempt {
    pub fn failed(self) {
        self.failed_at(Instant::now());
    }

    fn failed_at(&self, at: Instant) {
        self.update(|record| {
            record.forget(at);
            record.failures.push_back(at);
            if record.failures.len() >= record.lockout.attempts as usize {
                record.locked_until = Some(at + record.lockout.lock);
                record.failures.clear();
            }
        });
    }

    /// Forgets the failures before. Only use this when the key names one account, or anyone with
    /// an account of their own could start over.
    pub fn succeeded(self) {
        self.update(|record| record.failures.clear());
    }

    fn update(&self, change: impl FnOnce(&mut Record)) {
        let Some(key) = self.key else { return };
        let mut records = self.guard.lock();
        if let Some(record) = records.get_mut(&key) {
            change(record);
        }
    }
}

impl Drop for Attempt {
    fn drop(&mut self) {
        let Some(key) = self.key else { return };
        let mut records = self.guard.lock();
        if let Some(record) = records.get_mut(&key) {
            record.waiting = record.waiting.saturating_sub(1);
            if record.is_idle() {
                records.remove(&key);
            }
        }
    }
}

impl LoginGuard {
    /// Admits an attempt, or returns how long to wait.
    /// `label` is shown to operators, so it must not hold a whole username.
    pub fn begin(
        self: &Arc<Self>,
        key: &str,
        label: &str,
        lockout: Lockout,
    ) -> Result<Attempt, Duration> {
        self.begin_at(key, label, lockout, Instant::now())
    }

    pub fn locked(&self) -> Vec<Locked> {
        let at = Instant::now();
        let records = self.lock();
        records
            .iter()
            .filter_map(|(id, record)| {
                let left = record.locked_until?.checked_duration_since(at)?;
                Some(Locked {
                    id: *id,
                    label: record.label.clone(),
                    seconds_left: left.as_secs(),
                })
            })
            .collect()
    }

    /// Returns whether there was such a lock.
    pub fn unlock(&self, id: u64) -> bool {
        let mut records = self.lock();
        records
            .get_mut(&id)
            .is_some_and(|record| record.locked_until.take().is_some())
    }

    fn begin_at(
        self: &Arc<Self>,
        key: &str,
        label: &str,
        lockout: Lockout,
        at: Instant,
    ) -> Result<Attempt, Duration> {
        let key = self
            .hasher
            .hash_one((key, lockout.attempts, lockout.window, lockout.lock));
        let admitted = |key| {
            Ok(Attempt {
                guard: self.clone(),
                key,
            })
        };
        let mut records = self.lock();
        if records.len() >= MOST && !records.contains_key(&key) {
            records.retain(|_, record| {
                record.forget(at);
                !record.is_idle()
            });
            // Refusing everyone who is new would let an attacker lock visitors out.
            if records.len() >= MOST {
                return admitted(None);
            }
        }
        let record = records.entry(key).or_insert_with(|| Record {
            label: label.into(),
            lockout,
            failures: VecDeque::new(),
            waiting: 0,
            locked_until: None,
        });
        record.forget(at);
        if let Some(until) = record.locked_until {
            return Err(until.saturating_duration_since(at));
        }
        if record.failures.len() + record.waiting as usize >= lockout.attempts as usize {
            return Err(Duration::from_secs(1));
        }
        record.waiting += 1;
        drop(records);
        admitted(Some(key))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<u64, Record>> {
        self.records.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The username in the body of a login form or JSON login. `None` when it cannot be told for
/// certain, so that the address alone is counted.
pub fn username(content_type: &str, body: &[u8], field: &str) -> Option<String> {
    let kind = content_type.split(';').next()?.trim().to_ascii_lowercase();
    let name = if kind == "application/x-www-form-urlencoded" {
        form_field(body, field)?
    } else if kind == "application/json" || kind.ends_with("+json") {
        let value: serde_json::Value = serde_json::from_slice(body).ok()?;
        value.get(field)?.as_str()?.to_owned()
    } else {
        return None;
    };
    let name = name.trim().to_lowercase();
    (!name.is_empty() && name.len() <= LONGEST_NAME).then_some(name)
}

/// A field of a form. `None` when it is missing, not text, or sent twice, because the
/// application could read either one.
pub fn form_field(body: &[u8], field: &str) -> Option<String> {
    let mut values = body.split(|byte| *byte == b'&').filter_map(|pair| {
        let mut parts = pair.splitn(2, |byte| *byte == b'=');
        let key = decode(parts.next()?);
        (key == field.as_bytes()).then(|| decode(parts.next().unwrap_or_default()))
    });
    match (values.next(), values.next()) {
        (Some(value), None) => String::from_utf8(value).ok(),
        _ => None,
    }
}

/// Undoes the encoding of a form.
fn decode(text: &[u8]) -> Vec<u8> {
    let digit = |byte: u8| char::from(byte).to_digit(16);
    let mut decoded = Vec::with_capacity(text.len());
    let mut index = 0;
    while let Some(&byte) = text.get(index) {
        let escaped = (byte == b'%')
            .then(|| {
                let high = digit(*text.get(index + 1)?)?;
                let low = digit(*text.get(index + 2)?)?;
                u8::try_from(high * 16 + low).ok()
            })
            .flatten();
        match escaped {
            Some(value) => {
                decoded.push(value);
                index += 3;
            }
            None => {
                decoded.push(if byte == b'+' { b' ' } else { byte });
                index += 1;
            }
        }
    }
    decoded
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCKOUT: Lockout = Lockout {
        attempts: 2,
        window: Duration::from_secs(60),
        lock: Duration::from_secs(100),
    };

    #[test]
    fn locks_after_failures_and_opens_again() {
        let guard = Arc::new(LoginGuard::default());
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        for _ in 0..2 {
            guard
                .begin_at("a", "a", LOCKOUT, at(0))
                .unwrap()
                .failed_at(at(0));
        }
        assert_eq!(
            guard.begin_at("a", "a", LOCKOUT, at(40)).unwrap_err(),
            Duration::from_secs(60)
        );
        assert!(guard.begin_at("b", "b", LOCKOUT, at(40)).is_ok());
        assert!(guard.begin_at("a", "a", LOCKOUT, at(100)).is_ok());
    }

    #[test]
    fn counts_attempts_that_wait_for_their_answer() {
        let guard = Arc::new(LoginGuard::default());
        let first = guard.begin("a", "a", LOCKOUT).unwrap();
        let second = guard.begin("a", "a", LOCKOUT).unwrap();
        assert!(guard.begin("a", "a", LOCKOUT).is_err());
        drop(first);
        second.succeeded();
        assert!(guard.begin("a", "a", LOCKOUT).is_ok());
    }

    #[test]
    fn reads_the_username() {
        let form = "application/x-www-form-urlencoded";
        let found = username(form, b"user=%41na+&password=x", "user");
        assert_eq!(found.as_deref(), Some("ana"));
        assert_eq!(username(form, b"user=a&user=b", "user"), None);
        let json = "application/json; charset=utf-8";
        let found = username(json, br#"{"email":"A@b.test"}"#, "email");
        assert_eq!(found.as_deref(), Some("a@b.test"));
        assert_eq!(username("text/plain", b"user=a", "user"), None);
    }
}
