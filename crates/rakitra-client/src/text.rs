// SPDX-License-Identifier: AGPL-3.0-only
//! How the CLI and the TUI write text, times and numbers.

use std::io::{self, Write};
use std::sync::OnceLock;

use jiff::civil::{Date, DateTime};
use jiff::fmt::temporal::{DateTimeParser, DateTimePrinter};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};

use crate::{Hit, Replay};

const DAY: i64 = 24 * 60 * 60 * 1000;

/// Where the person is who reads. The server and its data always use UTC.
static ZONE: OnceLock<TimeZone> = OnceLock::new();

/// Sets the time zone, such as `Asia/Jakarta` or `+07:00`. Without this it is the one of this
/// computer. Has to be called before anything is shown.
pub fn use_zone(name: &str) -> Result<(), String> {
    let zone = DateTimeParser::new().parse_time_zone(name.trim());
    let zone = zone.map_err(|_| {
        format!("\"{name}\" is not a time zone, write it like Asia/Jakarta or +07:00")
    })?;
    // Only fails when it was set before.
    let _ = ZONE.set(zone);
    Ok(())
}

fn zone() -> &'static TimeZone {
    ZONE.get_or_init(TimeZone::system)
}

/// The name of the time zone, for the server.
pub fn zone_name() -> String {
    let name = DateTimePrinter::new().time_zone_to_string(zone());
    name.unwrap_or_else(|_| offset(&at(now(), zone())))
}

/// How far the clock here is from UTC now: `UTC`, or `+07:00`.
pub fn zone_offset() -> String {
    offset(&at(now(), zone()))
}

fn now() -> i64 {
    Timestamp::now().as_millisecond()
}

fn at(time: i64, zone: &TimeZone) -> ZonedDateTime {
    let time = Timestamp::from_millisecond(time).unwrap_or(Timestamp::UNIX_EPOCH);
    time.to_zoned_datetime(zone.clone())
}

fn offset(time: &ZonedDateTime) -> String {
    if time.offset().is_zero() {
        return "UTC".into();
    }
    time.strftime("%:z").to_string()
}

/// Visitors choose some of the text. It must not control the terminal, or hide its meaning by
/// changing the direction of writing.
pub fn printable(text: &[u8]) -> String {
    String::from_utf8_lossy(text)
        .chars()
        .map(|c| match c {
            '\n' | '\t' => c,
            '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => {
                char::REPLACEMENT_CHARACTER
            }
            c if c.is_control() => char::REPLACEMENT_CHARACTER,
            c => c,
        })
        .collect()
}

/// Visitors choose these values, and must not be able to make up lines.
pub fn one_line(text: &str) -> String {
    text.replace('\n', "\\n").replace('\t', "\\t")
}

/// `2026-12-27 09:14 +07:00`, for the time zone of the person.
pub fn date(time: i64) -> String {
    date_in(time, zone())
}

fn date_in(time: i64, zone: &TimeZone) -> String {
    let time = at(time, zone);
    format!("{} {}", time.strftime("%Y-%m-%d %H:%M"), offset(&time))
}

/// `09:14:09`
pub fn clock(time: i64) -> String {
    at(time, zone()).strftime("%H:%M:%S").to_string()
}

/// `27/12 09:14`
pub fn moment(time: i64) -> String {
    at(time, zone()).strftime("%d/%m %H:%M").to_string()
}

pub fn same_day(one: i64, other: i64) -> bool {
    at(one, zone()).date() == at(other, zone()).date()
}

/// The first moment of a day such as `2027-01-31`, and of the day after it.
pub fn day_bounds(day: &str) -> Option<(i64, i64)> {
    day_bounds_in(day, zone())
}

fn day_bounds_in(day: &str, zone: &TimeZone) -> Option<(i64, i64)> {
    let start = |day: Date| {
        let first = day.to_zoned_datetime(zone.clone()).ok()?;
        Some(first.timestamp().as_millisecond())
    };
    let day: Date = day.parse().ok()?;
    Some((start(day)?, start(day.tomorrow().ok()?)?))
}

/// When limits for each day start again. The server counts days in UTC.
pub fn next_day() -> String {
    let now = now();
    date(now - now.rem_euclid(DAY) + DAY)
}

/// Text of the server has times such as `2026-12-27 02:14 UTC`. This writes them for the person.
pub fn localize(text: &str) -> String {
    localize_in(text, zone())
}

fn localize_in(text: &str, zone: &TimeZone) -> String {
    const END: &str = " UTC";
    const LENGTH: usize = "2026-12-27 02:14".len();
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(end) = rest.find(END) {
        let after = end + END.len();
        let start = end.checked_sub(LENGTH);
        let found = start.and_then(|start| {
            let time = DateTime::strptime("%Y-%m-%d %H:%M", rest.get(start..end)?).ok()?;
            let time = time.to_zoned_datetime(TimeZone::UTC).ok()?;
            Some((start, time.timestamp().as_millisecond()))
        });
        match found {
            Some((start, time)) => {
                out.push_str(&rest[..start]);
                out.push_str(&date_in(time, zone));
            }
            None => out.push_str(&rest[..after]),
        }
        rest = &rest[after..];
    }
    out.push_str(rest);
    out
}

/// `12h` or `7d`.
pub fn hours(text: &str) -> Result<u32, String> {
    let days = text.strip_suffix('d').map(|number| (number, 24));
    let parsed = days.or_else(|| text.strip_suffix('h').map(|number| (number, 1)));
    parsed
        .and_then(|(number, factor)| number.parse::<u32>().ok()?.checked_mul(factor))
        .filter(|hours| *hours > 0)
        .ok_or_else(|| "write hours or days, e.g. 12h or 7d".into())
}

pub fn milliseconds(value: f64) -> String {
    let digits = match value {
        ..1.0 => 3,
        ..10.0 => 1,
        _ => 0,
    };
    format!("{value:.digits$} ms")
}

/// Compared with the period before.
pub fn change(now: u64, before: Option<u64>) -> String {
    let Some(before) = before.filter(|before| *before > 0) else {
        return String::new();
    };
    let percent = (i128::from(now) - i128::from(before)) * 100 / i128::from(before);
    match percent {
        0 => "no change".into(),
        1.. => format!("▲{percent}%"),
        _ => format!("▼{}%", -percent),
    }
}

/// A chart in one line. Shows averages when there are more values than columns.
pub fn spark(values: &[u64], columns: usize) -> String {
    const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let count = values.len().min(columns.max(1));
    let averages: Vec<u128> = (0..count)
        .map(|column| {
            let place = |column: usize| column * values.len() / count;
            let part = &values[place(column)..place(column + 1)];
            part.iter().map(|value| u128::from(*value)).sum::<u128>() * 100 / part.len() as u128
        })
        .collect();
    let most = averages.iter().copied().max().unwrap_or(0).max(1);
    averages
        .iter()
        .map(|average| BARS[usize::try_from(average * 7 / most).unwrap_or(7)])
        .collect()
}

/// `sqli-1 (query:id), xss-2 (header:referer)`
pub fn hits(hits: &[Hit]) -> String {
    let list: Vec<_> = hits
        .iter()
        .map(|hit| format!("{} ({})", hit.rule, one_line(&hit.location)))
        .collect();
    list.join(", ")
}

/// What a replay found, the same way everywhere.
pub fn describe_replay(out: &mut dyn Write, result: &Replay) -> io::Result<()> {
    if result.available == 0 {
        return writeln!(
            out,
            "  No recordings in this period yet, so the result cannot be known."
        );
    }
    writeln!(
        out,
        "  Checked        {} of {} recordings",
        result.examined, result.available
    )?;
    if !result.complete {
        writeln!(
            out,
            "                 not all of them, this result is partial"
        )?;
    }
    writeln!(out, "  Now blocked    {}", result.newly_blocked)?;
    writeln!(out, "  Now allowed    {}", result.newly_allowed)?;
    if result.allowed_attacks > 0 {
        writeln!(
            out,
            "                 {} of them marked as attacks",
            result.allowed_attacks
        )?;
    }
    writeln!(out, "  Now flagged    {}", result.newly_flagged)?;
    writeln!(out, "  No longer hit  {}", result.cleared)?;
    writeln!(out, "  Unchanged      {}", result.same)?;
    if result.errors > 0 {
        writeln!(out, "  Failed         {}", result.errors)?;
    }
    if result.without_body > 0 {
        writeln!(
            out,
            "  {} recordings have no body, results on real traffic may differ",
            result.without_body
        )?;
    }
    for rule in &result.rules {
        writeln!(out, "  {}  {} → {}", rule.rule, rule.before, rule.after)?;
    }
    for sample in &result.samples {
        let change = match sample.change.as_str() {
            "blocked" => "✕ now blocked",
            _ => "✓ now allowed",
        };
        writeln!(
            out,
            "  {change}  {}  {} {}  {}",
            sample.app,
            sample.method,
            one_line(&sample.path),
            hits(&sample.rules)
        )?;
    }
    Ok(())
}

/// Where the person is, when they use SSH.
pub fn own_address() -> Option<String> {
    let connection = std::env::var("SSH_CONNECTION").ok()?;
    connection.split_whitespace().next().map(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visitors_cannot_control_the_terminal() {
        let text = "a\u{1b}[2J\r\u{202e}b\n";
        assert_eq!(
            printable(text.as_bytes()),
            "a\u{fffd}[2J\u{fffd}\u{fffd}b\n"
        );
    }

    #[test]
    fn writes_times_for_the_person() {
        // 2026-12-27 02:14:09 UTC
        let time = 1_798_337_649_000;
        let jakarta = TimeZone::get("Asia/Jakarta").unwrap();
        let berlin = TimeZone::get("Europe/Berlin").unwrap();
        assert_eq!(date_in(time, &TimeZone::UTC), "2026-12-27 02:14 UTC");
        assert_eq!(date_in(time, &jakarta), "2026-12-27 09:14 +07:00");
        assert_eq!(
            localize_in(
                "UTC. Ends 2026-12-27 02:14 UTC, not é2026-13-27 02:14 UTC",
                &jakarta
            ),
            "UTC. Ends 2026-12-27 09:14 +07:00, not é2026-13-27 02:14 UTC"
        );
        // The day on which the clock goes forward has 23 hours.
        let (start, end) = day_bounds_in("2027-03-28", &berlin).unwrap();
        assert_eq!(end - start, DAY / 24 * 23);
        assert_eq!(date_in(start, &berlin), "2027-03-28 00:00 +01:00");
        assert!(day_bounds_in("2027-02-30", &berlin).is_none());
    }

    #[test]
    fn reads_periods() {
        assert_eq!(hours("12h"), Ok(12));
        assert_eq!(hours("7d"), Ok(168));
        for text in ["", "7", "0d", "-1h", "1w", "4294967295d"] {
            assert!(hours(text).is_err(), "{text}");
        }
    }

    #[test]
    fn compares_with_the_period_before() {
        assert_eq!(change(112, Some(100)), "▲12%");
        assert_eq!(change(50, Some(100)), "▼50%");
        assert_eq!(change(100, Some(100)), "no change");
        assert_eq!(change(5, Some(0)), "");
        assert_eq!(change(5, None), "");
    }

    #[test]
    fn draws_small_charts() {
        assert_eq!(spark(&[0, 7, 14], 48), "▁▄█");
        assert_eq!(spark(&[0; 3], 48), "▁▁▁");
        assert_eq!(spark(&[], 48), "");
        // One column has two values, which does not make it higher.
        assert_eq!(spark(&[5; 3], 2), "██");
        assert_eq!(spark(&[u64::from(u32::MAX); 1000], 48).chars().count(), 48);
    }
}
