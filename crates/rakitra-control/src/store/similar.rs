// SPDX-License-Identifier: AGPL-3.0-only
//! What else happened around an event (EZ-13).

use sqlx::Row;

use super::{GroupKey, Result, Store, some_of, unsigned};

/// Places that are listed of what one rule found.
const PLACES: i64 = 10;

/// Rules that are listed of one visitor.
const RULES: i64 = 10;

/// Events with the same application, method, page, rule and place.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Similar {
    pub events: u64,
    pub visitors: u64,
    pub days: u64,
    pub first: Option<i64>,
    pub last: Option<i64>,
    /// Visitors among them that also triggered another rule in this application.
    pub others: u64,
    /// Recorded requests of these visitors in this application without an event.
    pub ordinary: u64,
    /// `attack` or `mistake`.
    pub verdict: Option<String>,
}

/// What a rule found in one place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Found {
    pub key: GroupKey,
    pub events: u64,
    /// Events that were not stopped.
    pub passed: u64,
    pub visitors: u64,
    pub last: i64,
    /// The newest event.
    pub example: String,
    /// `attack` or `mistake`.
    pub verdict: Option<String>,
}

/// What one visitor did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Visits {
    pub events: u64,
    pub blocked: u64,
    /// Recorded requests without an event.
    pub ordinary: u64,
    /// Rules and their number of events.
    pub rules: Vec<(String, u64)>,
}

impl Store {
    /// Where a rule found something in one application. What most visitors sent comes first.
    pub(crate) async fn found(&self, app: &str, rule: &str, since: i64) -> Result<Vec<Found>> {
        let rows = sqlx::query(
            "SELECT events.method, events.place, hits.location,
                    COUNT(DISTINCT events.id) AS events,
                    COUNT(DISTINCT CASE WHEN events.blocked = 0 THEN events.id END) AS passed,
                    COUNT(DISTINCT events.client) AS visitors,
                    MAX(events.time) AS last, MAX(events.id) AS newest,
                    (SELECT verdict FROM judgements AS j
                     WHERE j.app = $1 AND j.method = events.method AND j.place = events.place
                       AND j.rule = $2 AND j.location = hits.location) AS verdict
             FROM events JOIN hits ON hits.event = events.id
             WHERE events.app = $1 AND hits.rule = $2 AND events.time >= $3
             GROUP BY events.method, events.place, hits.location
             ORDER BY visitors DESC, events DESC, newest DESC LIMIT $4",
        )
        .bind(app)
        .bind(rule)
        .bind(since)
        .bind(PLACES)
        .fetch_all(&self.pool)
        .await?;
        let mut found = Vec::with_capacity(rows.len());
        for row in rows {
            let newest: i64 = row.try_get("newest")?;
            found.push(Found {
                key: GroupKey {
                    app: app.into(),
                    method: row.try_get("method")?,
                    place: row.try_get("place")?,
                    rule: rule.into(),
                    location: row.try_get("location")?,
                },
                events: unsigned(row.try_get("events")?),
                passed: unsigned(row.try_get("passed")?),
                visitors: unsigned(row.try_get("visitors")?),
                last: row.try_get("last")?,
                example: sqlx::query_scalar("SELECT code FROM events WHERE id = $1")
                    .bind(newest)
                    .fetch_one(&self.pool)
                    .await?,
                verdict: row.try_get("verdict")?,
            });
        }
        Ok(found)
    }

    pub(crate) async fn similar(&self, key: &GroupKey, since: i64) -> Result<Similar> {
        let row = sqlx::query(
            "WITH alike AS (
                SELECT DISTINCT events.id, events.client, events.time
                FROM events JOIN hits ON hits.event = events.id
                WHERE events.app = $1 AND events.method = $2 AND events.place = $3
                  AND hits.rule = $4 AND hits.location = $5 AND events.time >= $6
             )
             SELECT COUNT(*) AS events, COUNT(DISTINCT client) AS visitors,
                    COUNT(DISTINCT time / 86400000) AS days,
                    MIN(time) AS first, MAX(time) AS last,
                    (SELECT COUNT(DISTINCT events.client)
                     FROM events JOIN hits ON hits.event = events.id
                     WHERE events.app = $1 AND events.time >= $6 AND hits.rule <> $4
                       AND events.client IN (SELECT client FROM alike)) AS others,
                    (SELECT COUNT(*) FROM requests
                     WHERE requests.app = $1 AND requests.time >= $6 AND requests.event IS NULL
                       AND requests.client IN (SELECT client FROM alike)) AS ordinary
             FROM alike",
        )
        .bind(&key.app)
        .bind(&key.method)
        .bind(&key.place)
        .bind(&key.rule)
        .bind(&key.location)
        .bind(since)
        .fetch_one(&self.pool)
        .await?;
        let verdict = sqlx::query_scalar(
            "SELECT verdict FROM judgements
             WHERE app = $1 AND method = $2 AND place = $3 AND rule = $4 AND location = $5",
        )
        .bind(&key.app)
        .bind(&key.method)
        .bind(&key.place)
        .bind(&key.rule)
        .bind(&key.location)
        .fetch_optional(&self.pool)
        .await?;
        Ok(Similar {
            events: unsigned(row.try_get("events")?),
            visitors: unsigned(row.try_get("visitors")?),
            days: unsigned(row.try_get("days")?),
            first: row.try_get("first")?,
            last: row.try_get("last")?,
            others: unsigned(row.try_get("others")?),
            ordinary: unsigned(row.try_get("ordinary")?),
            verdict,
        })
    }

    /// In these applications, or in all of them when the list is empty.
    pub(crate) async fn visitor(
        &self,
        client: &str,
        apps: &[String],
        since: i64,
    ) -> Result<Visits> {
        let row = sqlx::query(
            "SELECT COUNT(*) AS events, COUNT(CASE WHEN blocked = 1 THEN 1 END) AS blocked
             FROM events WHERE client = $1 AND time >= $2
               AND ($3 IS NULL OR app IN (SELECT value FROM json_each($3)))",
        )
        .bind(client)
        .bind(since)
        .bind(some_of(apps))
        .fetch_one(&self.pool)
        .await?;
        let ordinary = sqlx::query_scalar(
            "SELECT COUNT(*) FROM requests WHERE client = $1 AND time >= $2 AND event IS NULL
               AND ($3 IS NULL OR app IN (SELECT value FROM json_each($3)))",
        )
        .bind(client)
        .bind(since)
        .bind(some_of(apps))
        .fetch_one(&self.pool)
        .await?;
        let rules: Vec<(String, i64)> = sqlx::query_as(
            "SELECT hits.rule, COUNT(DISTINCT events.id) AS count
             FROM events JOIN hits ON hits.event = events.id
             WHERE events.client = $1 AND events.time >= $2
               AND ($3 IS NULL OR events.app IN (SELECT value FROM json_each($3)))
             GROUP BY hits.rule ORDER BY count DESC, hits.rule LIMIT $4",
        )
        .bind(client)
        .bind(since)
        .bind(some_of(apps))
        .bind(RULES)
        .fetch_all(&self.pool)
        .await?;
        let rules = rules
            .into_iter()
            .map(|(rule, count)| (rule, unsigned(count)));
        Ok(Visits {
            events: unsigned(row.try_get("events")?),
            blocked: unsigned(row.try_get("blocked")?),
            ordinary: unsigned(ordinary),
            rules: rules.collect(),
        })
    }
}
