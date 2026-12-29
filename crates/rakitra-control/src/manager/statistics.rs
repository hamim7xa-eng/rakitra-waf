// SPDX-License-Identifier: AGPL-3.0-only
//! Numbers over time for the dashboard and the statistics (OP-04, OP-11).

use std::collections::{BTreeMap, HashMap};
use std::sync::PoisonError;
use std::time::Instant;

use rakitra_client::{
    AppTotals, Audience, Latency, Point, Pulse, Statistics, StatisticsQuery, Totals,
};
use rakitra_rules::Config;
use serde_json::{Map, Value};

use super::{Manager, Outcome, Refusal};
use crate::store::{
    Category, DAY, HOUR, MINUTE, MINUTES_KEPT, PULSES, Slice, Store, Tally, Tops, now,
};

const MAX_HOURS: u32 = 90 * 24;
/// Category of rules that people wrote.
const CUSTOM: &str = "custom";
const REMOVED: &str = "removed";

/// Lists that took long are shown again for this many times as long, so that open pages cannot keep
/// the server busy when there are millions of events.
const REUSE: u32 = 20;
const REMEMBERED: usize = 32;

/// Lists that were computed before, and until when they are good enough.
pub(super) type Recent = HashMap<StatisticsQuery, (Instant, Tops)>;

struct Remembered<'a> {
    /// What was asked, with all applications it is about.
    query: StatisticsQuery,
    slice: &'a Slice,
    categories: String,
}

impl Manager {
    async fn tops(&self, store: &Store, wanted: Remembered<'_>) -> Outcome<Tops> {
        let recent = || self.tops.lock().unwrap_or_else(PoisonError::into_inner);
        recent().retain(|_, (until, _)| *until > Instant::now());
        if let Some((_, tops)) = recent().get(&wanted.query) {
            return Ok(tops.clone());
        }
        let started = Instant::now();
        let tops = store.tops(wanted.slice, &wanted.categories).await?;
        let until = Instant::now() + started.elapsed() * REUSE;
        let mut recent = recent();
        if recent.len() < REMEMBERED {
            recent.insert(wanted.query, (until, tops.clone()));
        }
        Ok(tops)
    }

    /// `apps` are the only ones the caller may see. All when it is empty.
    pub async fn statistics(
        &self,
        query: &StatisticsQuery,
        apps: &[String],
    ) -> Outcome<Statistics> {
        let time = now();
        let (since, until) = period(query, time)?;
        let step = step(until - since);
        let base = if step < HOUR && since - (until - since) > time - MINUTES_KEPT {
            MINUTE
        } else {
            HOUR
        };
        let step = step.max(base);
        let since = since - since.rem_euclid(step);
        let slice = Slice {
            apps: listed(query, apps),
            since,
            until,
        };
        let (categories, names) = {
            let config = &self.active.lock().await.config;
            let names: HashMap<_, _> = config
                .rules
                .iter()
                .map(|rule| (rule.id.clone(), rule.name.clone()))
                .collect();
            (categories(config), names)
        };

        let _turn = self
            .statistics
            .acquire()
            .await
            .map_err(|error| Refusal::Unavailable(error.to_string()))?;
        let store = self.store()?;
        let tallies = store.tallies(base, &slice).await?;
        let tops = Remembered {
            query: StatisticsQuery {
                app: slice.apps.clone(),
                ..query.clone()
            },
            slice: &slice,
            categories: Value::Object(categories).to_string(),
        };
        let mut tops = self.tops(store, tops).await?;
        for rule in &mut tops.rules {
            rule.name = names.get(&rule.id).cloned();
        }
        let before = Slice {
            since: since - (until - since),
            until: since,
            ..slice
        };
        let counted = store.counted_since(base).await?;
        let previous = if counted.is_some_and(|start| start <= before.since) {
            let mut sum = Tally::default();
            for (_, _, tally) in store.tallies(base, &before).await? {
                sum.merge(&tally);
            }
            Some(totals(&sum))
        } else {
            None
        };

        let mut sum = Tally::default();
        let mut by_app: BTreeMap<String, AppTotals> = BTreeMap::new();
        let mut series: Vec<Point> = (0..)
            .map(|n| since + n * step)
            .take_while(|time| *time < until)
            .map(|time| Point {
                time,
                ..Point::default()
            })
            .collect();
        for (time, app, tally) in tallies {
            let place = usize::try_from((time - since) / step).ok();
            if let Some(point) = place.and_then(|place| series.get_mut(place)) {
                point.requests += tally.requests;
                point.blocked += tally.blocked;
                point.flagged += tally.flagged;
                point.client_errors += tally.client_errors;
                point.server_errors += tally.server_errors;
            }
            let entry = by_app.entry(app).or_insert_with_key(|app| AppTotals {
                app: app.clone(),
                requests: 0,
                blocked: 0,
                flagged: 0,
            });
            entry.requests += tally.requests;
            entry.blocked += tally.blocked;
            entry.flagged += tally.flagged;
            sum.merge(&tally);
        }
        let mut apps: Vec<_> = by_app.into_values().collect();
        apps.sort_by_key(|app| std::cmp::Reverse(app.requests));
        Ok(Statistics {
            since,
            until,
            step,
            totals: totals(&sum),
            previous,
            series,
            apps,
            categories: tops.categories,
            countries: tops.countries,
            clients: tops.clients,
            paths: tops.paths,
            rules: tops.rules,
        })
    }

    /// Who visited. `apps` as in [`Manager::statistics`].
    pub async fn audience(&self, query: &StatisticsQuery, apps: &[String]) -> Outcome<Audience> {
        let (since, until) = period(query, now())?;
        let slice = Slice {
            apps: listed(query, apps),
            since: since - since.rem_euclid(HOUR),
            until,
        };
        let country_database = self.active.lock().await.config.geoip.country.is_some();
        let _turn = self
            .statistics
            .acquire()
            .await
            .map_err(|error| Refusal::Unavailable(error.to_string()))?;
        Ok(Audience {
            country_database,
            ..self.store()?.audience(&slice).await?
        })
    }

    /// Seconds after `after`, or the last minute. The running second is not over, so it is left
    /// out.
    pub fn pulses(&self, after: Option<i64>, chosen: impl Fn(&str) -> bool) -> Vec<Pulse> {
        let second = now() / 1000;
        let first = second - PULSES;
        let from = after.map_or(first, |time| (time / 1000 + 1).max(first));
        self.recorder.pulses(from, second, chosen)
    }

    /// The rules of a category, to search their events.
    pub(super) async fn rules_of(&self, category: &str) -> Outcome<Category> {
        let all = categories(&self.active.lock().await.config);
        let others = category == REMOVED;
        let rules: Value = all
            .into_iter()
            .filter(|(_, name)| others || name == category)
            .map(|(rule, _)| rule)
            .collect();
        Ok(Category {
            rules: rules.to_string(),
            others,
        })
    }
}

/// The applications a query is about, as a JSON list. All when absent.
fn listed(query: &StatisticsQuery, apps: &[String]) -> Option<String> {
    let chosen = query.app.as_ref().map_or(apps, std::slice::from_ref);
    (!chosen.is_empty()).then(|| Value::from(chosen.to_vec()).to_string())
}

/// The category of each rule.
fn categories(config: &Config) -> Map<String, Value> {
    let built_in = [
        ("limit", "limit"),
        ("access-allow", "access"),
        ("access-deny", "access"),
        ("access-country", "access"),
        ("access-asn", "access"),
        ("bot:behavior", "bot"),
        ("bot:replay", "bot"),
    ];
    let rules = config.rules.iter().map(|rule| {
        let detector = rule
            .detector
            .and_then(|name| serde_json::to_value(name).ok());
        (rule.id.clone(), detector.unwrap_or_else(|| CUSTOM.into()))
    });
    let built_in = built_in.map(|(rule, name)| (rule.into(), name.into()));
    let limits = config.apps.iter().flat_map(|app| &app.rate_limits);
    let limits = limits.map(|limit| (format!("rate:{}", limit.name), "rate".into()));
    let logins = config.apps.iter().flat_map(|app| &app.login_protection);
    let logins = logins.map(|login| (format!("login:{}", login.name), "login".into()));
    built_in
        .into_iter()
        .chain(limits)
        .chain(logins)
        .chain(rules)
        .collect()
}

fn period(query: &StatisticsQuery, time: i64) -> Outcome<(i64, i64)> {
    let refuse = |text: String| Err(Refusal::Invalid(text));
    let days = MAX_HOURS / 24;
    match (query.hours, query.since, query.until) {
        (hours, None, None) => {
            let hours = hours.unwrap_or(24);
            if !(1..=MAX_HOURS).contains(&hours) {
                return refuse(format!("hours: 1 to {MAX_HOURS} ({days} days)"));
            }
            Ok((time - i64::from(hours) * HOUR, time))
        }
        (None, Some(since), until) => {
            let until = until.unwrap_or(time).min(time);
            if since < time - i64::from(MAX_HOURS) * HOUR {
                return refuse(format!("statistics are only kept for the last {days} days"));
            }
            if since >= until {
                return refuse(
                    "the start of the range must be before its end and in the past".into(),
                );
            }
            Ok((since, until))
        }
        _ => refuse("give hours, or since and until".into()),
    }
}

/// Distance of the points, so that there are enough for a line, and not more than can be seen.
fn step(length: i64) -> i64 {
    let steps = [
        (HOUR, MINUTE),
        (6 * HOUR, 5 * MINUTE),
        (DAY, 15 * MINUTE),
        (7 * DAY, HOUR),
        (31 * DAY, 6 * HOUR),
    ];
    let found = steps.iter().find(|(longest, _)| length <= *longest);
    found.map_or(DAY, |(_, step)| *step)
}

fn totals(tally: &Tally) -> Totals {
    let latency = |histogram: &crate::store::Histogram| {
        Some(Latency {
            p50: histogram.percentile(50)?,
            p95: histogram.percentile(95)?,
            p99: histogram.percentile(99)?,
        })
    };
    Totals {
        requests: tally.requests,
        blocked: tally.blocked,
        flagged: tally.flagged,
        client_errors: tally.client_errors,
        server_errors: tally.server_errors,
        inspection: latency(&tally.inspection),
        total: latency(&tally.total),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn periods_are_checked() {
        let time = 1000 * DAY;
        let ask = |hours, since, until| {
            period(
                &StatisticsQuery {
                    hours,
                    since,
                    until,
                    ..StatisticsQuery::default()
                },
                time,
            )
        };
        assert_eq!(ask(None, None, None), Ok((time - DAY, time)));
        assert_eq!(ask(None, Some(time - DAY), None), Ok((time - DAY, time)));
        let earlier = (time - DAY, time - HOUR);
        assert_eq!(ask(None, Some(earlier.0), Some(earlier.1)), Ok(earlier));
        for (hours, since, until) in [
            (Some(0), None, None),
            (Some(MAX_HOURS + 1), None, None),
            (Some(1), Some(time - DAY), None),
            (None, None, Some(time)),
            (None, Some(time + 1), None),
            (None, Some(time - HOUR), Some(time - DAY)),
            (None, Some(i64::MIN), Some(i64::MAX)),
        ] {
            assert!(
                ask(hours, since, until).is_err(),
                "{hours:?} {since:?} {until:?}"
            );
        }
    }

    #[test]
    fn a_line_never_has_too_many_points() {
        for hours in 1..=i64::from(MAX_HOURS) {
            let length = hours * HOUR;
            assert!((24..=170).contains(&(length / step(length))), "{hours}");
        }
    }
}
