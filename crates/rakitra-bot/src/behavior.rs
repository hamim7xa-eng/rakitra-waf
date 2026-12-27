// SPDX-License-Identifier: AGPL-3.0-only
//! Addresses that are held back for a while because of how they behaved (AB-05).

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::{Quota, RateLimiter};

/// Addresses that are held back at once.
const MOST: usize = 100_000;

#[derive(Debug, Default)]
pub struct Behavior {
    counts: RateLimiter,
    held: Mutex<HashMap<String, Instant>>,
}

impl Behavior {
    /// Counts an answer of one kind. Once there were more than the quota allows, the key is held
    /// for `hold`, and this returns `true`.
    pub fn count(&self, key: &str, kind: &str, quota: Quota, hold: Duration) -> bool {
        if self.counts.hit(&format!("{kind} {key}"), quota).is_ok() {
            return false;
        }
        let at = Instant::now();
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if held.len() >= MOST {
            held.retain(|_, until| *until > at);
        }
        if held.len() < MOST {
            held.insert(key.to_owned(), at + hold);
        }
        true
    }

    /// How long the key is still held.
    pub fn held(&self, key: &str) -> Option<Duration> {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        held.get(key)?.checked_duration_since(Instant::now())
    }

    /// Ends the hold, for a visitor that passed a challenge.
    pub fn release(&self, key: &str) {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        held.remove(key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holds_what_is_over_the_quota() {
        let behavior = Behavior::default();
        let quota = Quota {
            requests: 2,
            window: Duration::from_secs(60),
        };
        let hold = Duration::from_secs(60);
        assert!(!behavior.count("a", "404", quota, hold));
        assert!(!behavior.count("a", "404", quota, hold));
        assert!(behavior.held("a").is_none());
        assert!(behavior.count("a", "404", quota, hold));
        assert!(behavior.held("a").is_some());
        assert!(behavior.held("b").is_none());
        behavior.release("a");
        assert!(behavior.held("a").is_none());
    }
}
