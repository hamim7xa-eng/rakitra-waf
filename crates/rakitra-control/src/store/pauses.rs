// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::Row;

use super::{Result, Store};

/// Protection that is off, and comes back by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pause {
    pub app: String,
    /// The mode it gets back.
    pub mode: String,
    pub until: i64,
}

impl Store {
    pub(crate) async fn pauses(&self) -> Result<Vec<Pause>> {
        let rows = sqlx::query("SELECT app, mode, until FROM pauses")
            .fetch_all(&self.pool)
            .await?;
        rows.iter()
            .map(|row| {
                Ok(Pause {
                    app: row.try_get("app")?,
                    mode: row.try_get("mode")?,
                    until: row.try_get("until")?,
                })
            })
            .collect()
    }

    pub(crate) async fn set_pause(&self, app: &str, pause: Option<&Pause>) -> Result<()> {
        let query = match pause {
            Some(pause) => sqlx::query(
                "INSERT INTO pauses (app, mode, until) VALUES ($1, $2, $3)
                 ON CONFLICT (app) DO UPDATE SET mode = excluded.mode, until = excluded.until",
            )
            .bind(app)
            .bind(&pause.mode)
            .bind(pause.until),
            None => sqlx::query("DELETE FROM pauses WHERE app = $1").bind(app),
        };
        query.execute(&self.pool).await?;
        Ok(())
    }
}
