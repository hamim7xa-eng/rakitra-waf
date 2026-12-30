// SPDX-License-Identifier: AGPL-3.0-only
//! Attack chains (EZ-14). Events are put into incidents after they were stored, so that nothing
//! waits for it.

use std::collections::{BTreeMap, HashMap};
use std::net::IpAddr;

use rakitra_bot::RateLimiter;
use sqlx::any::AnyRow;
use sqlx::{Any, Row, Transaction};

use super::{HOUR, MIGRATING, MINUTE, Result, Store, signed, small, some_of, unsigned};

const GROUPING: i64 = MIGRATING + 2;
/// Events that are looked at in one go.
const BATCH: i64 = 2000;
/// An incident ends after this much silence.
const PAUSE: i64 = 30 * MINUTE;
/// Someone who never stops gets a new one after this.
const LONGEST: i64 = 24 * HOUR;

#[derive(Debug, Default)]
pub(crate) struct IncidentFilter {
    pub id: Option<String>,
    /// All applications when empty.
    pub apps: Vec<String>,
    pub client: Option<String>,
    /// 0 to 3.
    pub level: i64,
    pub since: i64,
    pub limit: u32,
}

#[derive(Debug, Clone)]
pub(crate) struct StoredIncident {
    pub id: String,
    pub client: String,
    pub country: Option<String>,
    pub asn: Option<u32>,
    /// 0 to 3, where 3 is the most serious.
    pub level: i64,
    pub stages: Vec<StoredStage>,
}

/// What happened in one stage and one application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StoredStage {
    pub app: String,
    pub stage: i64,
    pub first: i64,
    pub last: i64,
    pub events: u64,
    pub passed: u64,
}

/// An event with what a timeline needs of it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Moment {
    pub code: String,
    pub time: i64,
    pub app: String,
    pub blocked: bool,
    pub method: String,
    pub path: String,
    pub place: String,
    pub stage: i64,
    pub rules: Vec<String>,
}

/// An event that belongs to no incident yet.
struct Fresh {
    id: i64,
    time: i64,
    app: String,
    client: Option<String>,
    country: Option<String>,
    asn: Option<i64>,
    blocked: bool,
    rules: Vec<String>,
}

/// An incident that may still grow.
struct Open {
    id: String,
    first: i64,
    last: i64,
    country: Option<String>,
    asn: Option<i64>,
}

impl Open {
    fn takes(&self, time: i64) -> bool {
        // Several servers do not store their events in order.
        time <= self.last + PAUSE
            && time >= self.first - PAUSE
            && self.last.max(time) - self.first.min(time) <= LONGEST
    }
}

/// One IPv6 user commonly has a whole `/64`.
pub(crate) fn visitor(client: &str) -> String {
    let address = client.parse::<IpAddr>();
    address.map_or_else(|_| client.to_owned(), RateLimiter::address)
}

fn new_id() -> Result<String> {
    let mut raw = [0; 6];
    getrandom::fill(&mut raw).map_err(|error| sqlx::Error::Protocol(error.to_string()))?;
    let [a, b, c, d, e, f] = raw;
    Ok(format!("INC-{a:02X}{b:02X}-{c:02X}{d:02X}-{e:02X}{f:02X}"))
}

async fn fresh(change: &mut Transaction<'_, Any>) -> Result<Vec<Fresh>> {
    let rows = sqlx::query(
        "SELECT id, time, app, client, country, asn, blocked FROM events
         WHERE stage IS NULL ORDER BY id LIMIT $1",
    )
    .bind(BATCH)
    .fetch_all(&mut **change)
    .await?;
    let mut events = Vec::with_capacity(rows.len());
    for row in &rows {
        events.push(Fresh {
            id: row.try_get("id")?,
            time: row.try_get("time")?,
            app: row.try_get("app")?,
            client: row.try_get("client")?,
            country: row.try_get("country")?,
            asn: row.try_get("asn")?,
            blocked: row.try_get::<i64, _>("blocked")? != 0,
            rules: Vec::new(),
        });
    }
    let (Some(first), Some(last)) = (events.first(), events.last()) else {
        return Ok(events);
    };
    let hits: Vec<(i64, String)> =
        sqlx::query_as("SELECT event, rule FROM hits WHERE event >= $1 AND event <= $2")
            .bind(first.id)
            .bind(last.id)
            .fetch_all(&mut **change)
            .await?;
    for (id, rule) in hits {
        // Sorted by id.
        if let Ok(index) = events.binary_search_by_key(&id, |event| event.id) {
            events[index].rules.push(rule);
        }
    }
    Ok(events)
}

async fn newest_of(change: &mut Transaction<'_, Any>, client: &str) -> Result<Option<Open>> {
    let row = sqlx::query(
        "SELECT id, first, last, country, asn FROM incidents WHERE client = $1
         ORDER BY last DESC LIMIT 1",
    )
    .bind(client)
    .fetch_optional(&mut **change)
    .await?;
    let Some(row) = row else { return Ok(None) };
    Ok(Some(Open {
        id: row.try_get("id")?,
        first: row.try_get("first")?,
        last: row.try_get("last")?,
        country: row.try_get("country")?,
        asn: row.try_get("asn")?,
    }))
}

/// Writes what is known of an incident. It is new when nothing was stored under its id.
async fn save(change: &mut Transaction<'_, Any>, client: &str, open: &Open) -> Result<()> {
    sqlx::query(
        "INSERT INTO incidents (id, client, country, asn, first, last)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (id) DO UPDATE SET first = excluded.first, last = excluded.last,
            country = excluded.country, asn = excluded.asn",
    )
    .bind(&open.id)
    .bind(client)
    .bind(&open.country)
    .bind(open.asn)
    .bind(open.first)
    .bind(open.last)
    .execute(&mut **change)
    .await?;
    Ok(())
}

impl Store {
    /// Whether there are events that belong to no incident yet.
    pub(crate) async fn has_fresh_events(&self) -> Result<bool> {
        let found: Option<i64> =
            sqlx::query_scalar("SELECT id FROM events WHERE stage IS NULL ORDER BY id LIMIT 1")
                .fetch_optional(&self.pool)
                .await?;
        Ok(found.is_some())
    }

    /// Puts the oldest new events into incidents. `stage_of` tells the stage of an event from its
    /// rules. Returns whether there may be more.
    pub(crate) async fn group_events(&self, stage_of: impl Fn(&[String]) -> i64) -> Result<bool> {
        let mut change = self.pool.begin().await?;
        if self.is_postgres() {
            // One server at a time, or they would each make an incident of the same visitor.
            let mine: bool = sqlx::query_scalar("SELECT pg_try_advisory_xact_lock($1)")
                .bind(GROUPING)
                .fetch_one(&mut *change)
                .await?;
            if !mine {
                return Ok(false);
            }
        } else {
            // SQLite refuses to write after reading when someone else wrote in between, so this
            // starts with a write. It changes nothing.
            sqlx::query("UPDATE incidents SET last = last WHERE id = ''")
                .execute(&mut *change)
                .await?;
        }
        let events = fresh(&mut change).await?;
        let more = i64::try_from(events.len()).is_ok_and(|count| count == BATCH);
        let mut open: HashMap<String, Open> = HashMap::new();
        let mut counts: BTreeMap<(String, String, i64), StoredStage> = BTreeMap::new();
        for event in events {
            let stage = stage_of(&event.rules);
            let mut incident = None;
            if let Some(client) = event.client.as_deref().map(visitor) {
                let known = match open.remove(&client) {
                    Some(known) => Some(known),
                    None => newest_of(&mut change, &client).await?,
                };
                let mut current = match known {
                    Some(known) if known.takes(event.time) => known,
                    ended => {
                        // Its last events of this batch are not stored yet.
                        if let Some(ended) = ended {
                            save(&mut change, &client, &ended).await?;
                        }
                        Open {
                            id: new_id()?,
                            first: event.time,
                            last: event.time,
                            country: None,
                            asn: None,
                        }
                    }
                };
                current.first = current.first.min(event.time);
                current.last = current.last.max(event.time);
                current.country = event.country.or(current.country);
                current.asn = event.asn.or(current.asn);
                let key = (current.id.clone(), event.app.clone(), stage);
                let count = counts.entry(key).or_insert_with(|| StoredStage {
                    app: event.app,
                    stage,
                    first: event.time,
                    last: event.time,
                    events: 0,
                    passed: 0,
                });
                count.first = count.first.min(event.time);
                count.last = count.last.max(event.time);
                count.events += 1;
                count.passed += u64::from(!event.blocked);
                incident = Some(current.id.clone());
                open.insert(client, current);
            }
            sqlx::query("UPDATE events SET stage = $1, incident = $2 WHERE id = $3")
                .bind(stage)
                .bind(incident)
                .bind(event.id)
                .execute(&mut *change)
                .await?;
        }
        for (client, open) in &open {
            save(&mut change, client, open).await?;
        }
        for ((incident, ..), count) in counts {
            sqlx::query(
                "INSERT INTO incident_stages (incident, app, stage, first, last, events, passed)
                 VALUES ($1, $2, $3, $4, $5, $6, $7)
                 ON CONFLICT (incident, app, stage) DO UPDATE SET
                    first = CASE WHEN excluded.first < incident_stages.first
                                 THEN excluded.first ELSE incident_stages.first END,
                    last = CASE WHEN excluded.last > incident_stages.last
                                THEN excluded.last ELSE incident_stages.last END,
                    events = incident_stages.events + excluded.events,
                    passed = incident_stages.passed + excluded.passed",
            )
            .bind(incident)
            .bind(count.app)
            .bind(count.stage)
            .bind(count.first)
            .bind(count.last)
            .bind(signed(count.events))
            .bind(signed(count.passed))
            .execute(&mut *change)
            .await?;
        }
        change.commit().await?;
        Ok(more)
    }

    /// The most serious first, and then the newest. Applications that are not in the filter do not
    /// count, also not for how serious it is.
    pub(crate) async fn incidents(&self, filter: &IncidentFilter) -> Result<Vec<StoredIncident>> {
        let rows = sqlx::query(
            "SELECT * FROM (
                SELECT s.incident AS id, MAX(i.client) AS client, MAX(i.country) AS country,
                       MAX(i.asn) AS asn, MAX(s.last) AS last,
                       CAST(CASE
                           WHEN SUM(CASE WHEN s.stage >= 4 THEN s.passed ELSE 0 END) > 0 THEN 3
                           WHEN SUM(CASE WHEN s.stage >= 2 THEN s.passed ELSE 0 END) > 0 THEN 2
                           WHEN MAX(s.stage) >= 3 THEN 1
                           WHEN COUNT(DISTINCT CASE WHEN s.stage > 0 THEN s.stage END) > 1 THEN 1
                           ELSE 0
                       END AS BIGINT) AS severity
                FROM incident_stages AS s JOIN incidents AS i ON i.id = s.incident
                WHERE i.last >= $1 AND ($2 IS NULL OR i.id = $2)
                  AND ($3 IS NULL OR i.client = $3)
                  AND ($4 IS NULL OR s.app IN (SELECT value FROM json_each($4)))
                GROUP BY s.incident
             ) AS found
             WHERE last >= $1 AND severity >= $5
             ORDER BY severity DESC, last DESC, id LIMIT $6",
        )
        .bind(filter.since)
        .bind(&filter.id)
        .bind(filter.client.as_deref().map(visitor))
        .bind(some_of(&filter.apps))
        .bind(filter.level)
        .bind(i64::from(filter.limit))
        .fetch_all(&self.pool)
        .await?;
        let mut found = Vec::with_capacity(rows.len());
        for row in &rows {
            let id: String = row.try_get("id")?;
            found.push(StoredIncident {
                stages: self.stages_of(&id, &filter.apps).await?,
                id,
                client: row.try_get("client")?,
                country: row.try_get("country")?,
                asn: small(row.try_get("asn")?),
                level: row.try_get("severity")?,
            });
        }
        Ok(found)
    }

    async fn stages_of(&self, id: &str, apps: &[String]) -> Result<Vec<StoredStage>> {
        let read = |row: &AnyRow| -> Result<StoredStage> {
            Ok(StoredStage {
                app: row.try_get("app")?,
                stage: row.try_get("stage")?,
                first: row.try_get("first")?,
                last: row.try_get("last")?,
                events: unsigned(row.try_get("events")?),
                passed: unsigned(row.try_get("passed")?),
            })
        };
        let rows = sqlx::query(
            "SELECT * FROM incident_stages WHERE incident = $1
               AND ($2 IS NULL OR app IN (SELECT value FROM json_each($2)))
             ORDER BY stage, app",
        )
        .bind(id)
        .bind(some_of(apps))
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(read).collect()
    }

    /// The first events of an incident, the oldest first.
    pub(crate) async fn moments(
        &self,
        id: &str,
        apps: &[String],
        limit: u32,
    ) -> Result<Vec<Moment>> {
        let rows = sqlx::query(
            "SELECT id, code, time, app, blocked, method, path, place, stage FROM events
             WHERE incident = $1 AND ($2 IS NULL OR app IN (SELECT value FROM json_each($2)))
             ORDER BY time, id LIMIT $3",
        )
        .bind(id)
        .bind(some_of(apps))
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await?;
        let hits: Vec<(i64, String)> = sqlx::query_as(
            "SELECT hits.event, hits.rule FROM hits JOIN events ON events.id = hits.event
             WHERE events.incident = $1",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await?;
        let mut rules: HashMap<i64, Vec<String>> = HashMap::new();
        for (event, rule) in hits {
            rules.entry(event).or_default().push(rule);
        }
        let mut moments = Vec::with_capacity(rows.len());
        for row in &rows {
            moments.push(Moment {
                code: row.try_get("code")?,
                time: row.try_get("time")?,
                app: row.try_get("app")?,
                blocked: row.try_get::<i64, _>("blocked")? != 0,
                method: row.try_get("method")?,
                path: row.try_get("path")?,
                place: row.try_get("place")?,
                stage: row.try_get::<Option<i64>, _>("stage")?.unwrap_or(0),
                rules: rules.remove(&row.try_get("id")?).unwrap_or_default(),
            });
        }
        Ok(moments)
    }

    /// An incident goes when its last event is too old, or was deleted to make room.
    pub(super) async fn clean_incidents(&self, before: i64) -> Result<()> {
        sqlx::query(
            "DELETE FROM incidents
             WHERE last < $1 OR last < COALESCE((SELECT MIN(time) FROM events), 0)",
        )
        .bind(before)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
