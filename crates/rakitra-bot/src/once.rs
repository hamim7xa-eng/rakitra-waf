// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

/// Values that are remembered at once. They were all issued by this server.
const MOST: usize = 500_000;

/// Remembers which tokens were used, until they would be over anyway.
#[derive(Debug, Default)]
pub struct Once {
    used: Mutex<HashMap<String, u64>>,
}

impl Once {
    /// Whether this is the first use. When too much is remembered nothing counts as first, so
    /// that filling the memory is no way to use a token again.
    pub fn first(&self, value: &str, until: u64, at: u64) -> bool {
        let mut used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        if used.len() >= MOST {
            used.retain(|_, until| *until > at);
        }
        if used.len() >= MOST || used.contains_key(value) {
            return false;
        }
        used.insert(value.to_owned(), until);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_counts_once() {
        let once = Once::default();
        assert!(once.first("a", 10, 1));
        assert!(!once.first("a", 10, 2));
        assert!(once.first("b", 10, 2));
    }
}
