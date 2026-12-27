// SPDX-License-Identifier: AGPL-3.0-only

use std::time::{Duration, UNIX_EPOCH};

use rakitra_engine::Origin;
use rakitra_rules::{AppAccess, parse_network};
use sqlx::Row;
use sqlx::any::AnyRow;

use super::{DAY, Result, Store, list, now, unsigned};

/// An entry of an access list that somebody added while the server was running.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq)]
pub(crate) struct StoredAccess {
    pub id: i64,
    pub app: Option<String>,
    /// `ip`, `country` or `asn`.
    pub kind: String,
    /// `deny`, `allow` or `only`.
    pub list: String,
    pub value: String,
    pub owner: String,
    pub reason: String,
    pub created: i64,
    pub expires: Option<i64>,
    pub used: u64,
    pub last_used: Option<i64>,
}

impl StoredAccess {
    /// `None` when it cannot be read. The entry then has no effect.
    pub fn compile(&self) -> Option<AppAccess> {
        let network = || parse_network(&self.value);
        let origin = match (self.kind.as_str(), self.list.as_str()) {
            ("ip", "allow") => Origin::Allow(network()?),
            ("ip", "deny") => Origin::Deny(network()?),
            ("country", "deny") => Origin::DenyCountry(self.value.clone()),
            ("country", "only") => Origin::OnlyCountry(self.value.clone()),
            ("asn", "deny") => Origin::DenyAsn(self.value.parse().ok()?),
            _ => return None,
        };
        let expires = match self.expires {
            Some(time) => Some(UNIX_EPOCH + Duration::from_millis(u64::try_from(time).ok()?)),
            None => None,
        };
        Some(AppAccess {
            app: self.app.clone(),
            entry: rakitra_engine::AccessEntry {
                id: self.id,
                origin,
                expires,
            },
        })
    }
}

impl Store {
    /// The entries that apply now, the newest first.
    pub(crate) async fn access(&self) -> Result<Vec<StoredAccess>> {
        let rows = sqlx::query(
            "SELECT * FROM access_entries
             WHERE revoked IS NULL AND (expires IS NULL OR expires > $1) ORDER BY id DESC",
        )
        .bind(now())
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(entry).collect()
    }

    /// Adds all of them or none, and returns their ids.
    pub(crate) async fn add_access(&self, new: &[StoredAccess]) -> Result<Vec<i64>> {
        let mut change = self.pool.begin().await?;
        let mut ids = Vec::with_capacity(new.len());
        for item in new {
            let added = sqlx::query_scalar(
                "INSERT INTO access_entries
                    (app, kind, list, value, owner, reason, created, expires)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id",
            )
            .bind(&item.app)
            .bind(&item.kind)
            .bind(&item.list)
            .bind(&item.value)
            .bind(&item.owner)
            .bind(&item.reason)
            .bind(item.created)
            .bind(item.expires)
            .fetch_one(&mut *change)
            .await?;
            ids.push(added);
        }
        change.commit().await?;
        Ok(ids)
    }

    /// Ends entries now, or makes them count again.
    pub(crate) async fn end_access(&self, ids: &[i64], ended: bool) -> Result<()> {
        sqlx::query(
            "UPDATE access_entries SET revoked = $1 WHERE CAST(id AS TEXT) IN (SELECT CAST(value AS TEXT) FROM json_each($2))",
        )
        .bind(ended.then(now))
        .bind(list(&ids))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// What happened to entries stays in the audit log.
    pub(super) async fn clean_access(&self) -> Result<()> {
        sqlx::query("DELETE FROM access_entries WHERE COALESCE(revoked, expires) < $1")
            .bind(now() - 30 * DAY)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

fn entry(row: &AnyRow) -> Result<StoredAccess> {
    Ok(StoredAccess {
        id: row.try_get("id")?,
        app: row.try_get("app")?,
        kind: row.try_get("kind")?,
        list: row.try_get("list")?,
        value: row.try_get("value")?,
        owner: row.try_get("owner")?,
        reason: row.try_get("reason")?,
        created: row.try_get("created")?,
        expires: row.try_get("expires")?,
        used: unsigned(row.try_get("used")?),
        last_used: row.try_get("last_used")?,
    })
}
