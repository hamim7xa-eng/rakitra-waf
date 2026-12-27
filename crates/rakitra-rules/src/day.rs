// SPDX-License-Identifier: AGPL-3.0-only

use std::fmt;
use std::str::FromStr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A date, written as `2027-01-31`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day {
    year: u16,
    month: u8,
    day: u8,
}

impl Day {
    /// The first moment after this day, in UTC.
    pub fn end(self) -> SystemTime {
        // Days since 1970, with years that start in March, so that the leap day is the last one.
        let (month, day) = (u64::from(self.month), u64::from(self.day));
        let year = u64::from(self.year) - u64::from(month < 3);
        let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
        let days = year * 365 + year / 4 - year / 100 + year / 400 + day_of_year - 719_468;
        UNIX_EPOCH + Duration::from_secs((days + 1) * 24 * 60 * 60)
    }

    pub fn is_over(self) -> bool {
        self.end() <= SystemTime::now()
    }
}

impl FromStr for Day {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let read = || {
            let digits = |range: std::ops::Range<usize>| {
                let part = text.get(range)?;
                let valid = part.bytes().all(|byte| byte.is_ascii_digit());
                valid.then(|| part.parse::<u16>().ok()).flatten()
            };
            let dashes = text.len() == 10 && text.get(4..5)? == "-" && text.get(7..8)? == "-";
            let (year, month, day) = (digits(0..4)?, digits(5..7)?, digits(8..10)?);
            let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
            let length = match month {
                2 => 28 + u16::from(leap),
                4 | 6 | 9 | 11 => 30,
                _ => 31,
            };
            let valid =
                dashes && year >= 1970 && (1..=12).contains(&month) && (1..=length).contains(&day);
            valid.then_some(Self {
                year,
                month: u8::try_from(month).ok()?,
                day: u8::try_from(day).ok()?,
            })
        };
        read().ok_or_else(|| format!("\"{text}\" is not a date, write it like 2027-01-31"))
    }
}

impl fmt::Display for Day {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl Serialize for Day {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Day {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ends_after_the_day() {
        let seconds = |text: &str| {
            let end = text.parse::<Day>().unwrap().end();
            end.duration_since(UNIX_EPOCH).unwrap().as_secs() / (24 * 60 * 60)
        };
        assert_eq!(seconds("1970-01-01"), 1);
        assert_eq!(seconds("2000-02-29"), 11_017);
        assert_eq!(seconds("2026-12-27"), 20_815);
        assert!("1970-01-01".parse::<Day>().unwrap().is_over());
        assert!(!"9999-12-31".parse::<Day>().unwrap().is_over());
    }

    #[test]
    fn refuses_what_is_not_a_date() {
        for text in [
            "",
            "2027-1-31",
            "2027-02-29",
            "2027-13-01",
            "31-01-2027",
            "2027-01-3é",
            "+027-01-01",
        ] {
            assert!(text.parse::<Day>().is_err(), "{text}");
        }
        assert_eq!(
            "2028-02-29".parse::<Day>().unwrap().to_string(),
            "2028-02-29"
        );
    }
}
