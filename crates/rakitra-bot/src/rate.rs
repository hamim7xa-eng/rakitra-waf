// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::HashMap;
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::net::{IpAddr, Ipv6Addr};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Keys that are counted at once. Attackers choose some keys, so memory must have a bound.
const MOST: usize = 100_000;

/// At most `requests` in every `window`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quota {
    pub requests: u32,
    pub window: Duration,
}

/// Counts requests with a sliding window: the window before counts for the part of it that is
/// still in view. Keys are only kept as hashes, so tokens are not held in memory (SC-04).
#[derive(Debug, Default)]
pub struct RateLimiter {
    hasher: RandomState,
    windows: Mutex<HashMap<u64, Window>>,
}

#[derive(Debug, Clone, Copy)]
struct Window {
    start: Instant,
    length: Duration,
    now: u32,
    before: u32,
}

impl Window {
    fn move_to(&mut self, at: Instant) {
        let passed = at.saturating_duration_since(self.start);
        if passed < self.length {
            return;
        }
        let steps = passed.as_nanos() / self.length.as_nanos().max(1);
        self.before = if steps == 1 { self.now } else { 0 };
        self.now = 0;
        self.start = match u32::try_from(steps) {
            Ok(steps) => self.start + self.length * steps,
            Err(_) => at,
        };
    }

    fn count(&self, at: Instant) -> f64 {
        let passed = at.saturating_duration_since(self.start).as_secs_f64();
        let rest = 1.0 - (passed / self.length.as_secs_f64()).min(1.0);
        f64::from(self.now) + f64::from(self.before) * rest
    }
}

impl RateLimiter {
    /// The key of an address. One IPv6 user commonly has a whole `/64`.
    pub fn address(ip: IpAddr) -> String {
        match ip.to_canonical() {
            IpAddr::V4(ip) => ip.to_string(),
            IpAddr::V6(ip) => {
                let network = u128::from(ip) & !u128::from(u64::MAX);
                format!("{}/64", Ipv6Addr::from(network))
            }
        }
    }

    /// Counts a request, or returns how long to wait when the quota is used up. Refused requests
    /// are not counted, so a client that keeps trying gets through again later.
    pub fn hit(&self, key: &str, quota: Quota) -> Result<(), Duration> {
        self.hit_at(key, quota, Instant::now())
    }

    fn hit_at(&self, key: &str, quota: Quota, at: Instant) -> Result<(), Duration> {
        let key = self.hasher.hash_one((key, quota.requests, quota.window));
        let mut windows = self.windows.lock().unwrap_or_else(PoisonError::into_inner);
        if windows.len() >= MOST && !windows.contains_key(&key) {
            windows
                .retain(|_, window| at.saturating_duration_since(window.start) < window.length * 2);
            // Refusing everyone who is new would let an attacker lock visitors out.
            if windows.len() >= MOST {
                return Ok(());
            }
        }
        let window = windows.entry(key).or_insert(Window {
            start: at,
            length: quota.window,
            now: 0,
            before: 0,
        });
        window.move_to(at);
        if window.count(at) + 1.0 > f64::from(quota.requests) {
            let passed = at.saturating_duration_since(window.start);
            return Err(window.length.saturating_sub(passed));
        }
        window.now += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUOTA: Quota = Quota {
        requests: 3,
        window: Duration::from_secs(10),
    };

    #[test]
    fn refuses_what_is_over_the_quota_and_recovers() {
        let limiter = RateLimiter::default();
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        for _ in 0..3 {
            assert!(limiter.hit_at("a", QUOTA, at(0)).is_ok());
        }
        assert_eq!(
            limiter.hit_at("a", QUOTA, at(4)),
            Err(Duration::from_secs(6))
        );
        assert!(limiter.hit_at("b", QUOTA, at(4)).is_ok());
        // Half of the window before is still in view.
        assert!(limiter.hit_at("a", QUOTA, at(15)).is_ok());
        assert!(limiter.hit_at("a", QUOTA, at(15)).is_err());
        assert!(limiter.hit_at("a", QUOTA, at(40)).is_ok());
    }

    #[test]
    fn counts_a_whole_ipv6_network_as_one() {
        let address = |text: &str| RateLimiter::address(text.parse().unwrap());
        assert_eq!(address("2001:db8::1"), address("2001:db8::ffff:2"));
        assert_eq!(address("::ffff:203.0.113.7"), "203.0.113.7");
    }
}
