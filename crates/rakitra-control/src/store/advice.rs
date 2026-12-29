// SPDX-License-Identifier: AGPL-3.0-only
//! Answers of the AI Advisor (EZ-13).

use sqlx::Row;
use sqlx::any::AnyRow;

use super::{DAY, Result, Store, list, now, unsigned};

/// An answer, and who may read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StoredAdvice {
    pub id: String,
    /// The number of the event in the database.
    pub event: Option<i64>,
    /// A rule or an application, see `advisor/ready.rs`. When this and `event` are `None`, it is
    /// about what to do first.
    pub about: Option<String>,
    pub time: i64,
    pub person: String,
    pub provider: String,
    pub model: String,
    pub question: String,
    /// Names of scopes.
    pub scopes: Vec<String>,
    /// All applications when empty.
    pub apps: Vec<String>,
    pub content: String,
    pub helped: Option<bool>,
}

macro_rules! select {
    ($rest:literal) => {
        concat!(
            "SELECT id, event, about, time, person, provider, model, question, scopes, apps, content,
                    helped FROM advice ",
            $rest
        )
    };
}

fn read(row: &AnyRow) -> Result<StoredAdvice> {
    let names = |column| -> Result<Vec<String>> {
        let text: String = row.try_get(column)?;
        serde_json::from_str(&text).map_err(|error| sqlx::Error::Decode(error.into()).into())
    };
    let helped: Option<i64> = row.try_get("helped")?;
    Ok(StoredAdvice {
        id: row.try_get("id")?,
        event: row.try_get("event")?,
        about: row.try_get("about")?,
        time: row.try_get("time")?,
        person: row.try_get("person")?,
        provider: row.try_get("provider")?,
        model: row.try_get("model")?,
        question: row.try_get("question")?,
        scopes: names("scopes")?,
        apps: names("apps")?,
        content: row.try_get("content")?,
        helped: helped.map(|helped| helped != 0),
    })
}

impl Store {
    pub(crate) async fn add_advice(&self, advice: &StoredAdvice) -> Result<()> {
        sqlx::query(
            "INSERT INTO advice (id, event, time, person, provider, model, question, scopes, apps,
                                 content, about)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        )
        .bind(&advice.id)
        .bind(advice.event)
        .bind(advice.time)
        .bind(&advice.person)
        .bind(&advice.provider)
        .bind(&advice.model)
        .bind(&advice.question)
        .bind(list(&advice.scopes))
        .bind(list(&advice.apps))
        .bind(&advice.content)
        .bind(&advice.about)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub(crate) async fn advice(&self, id: &str) -> Result<Option<StoredAdvice>> {
        let row = sqlx::query(select!("WHERE id = $1"))
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        row.as_ref().map(read).transpose()
    }

    /// The newest first.
    pub(crate) async fn advice_about(&self, event: i64) -> Result<Vec<StoredAdvice>> {
        let rows = sqlx::query(select!("WHERE event = $1 ORDER BY time DESC, id LIMIT 20"))
            .bind(event)
            .fetch_all(&self.pool)
            .await?;
        rows.iter().map(read).collect()
    }

    /// Answers that are not about an event, the newest first.
    pub(crate) async fn advice_on(
        &self,
        about: Option<&str>,
        since: i64,
    ) -> Result<Vec<StoredAdvice>> {
        let rows = sqlx::query(select!(
            "WHERE event IS NULL AND COALESCE(about, '') = $1 AND time >= $2
             ORDER BY time DESC, id LIMIT 50"
        ))
        .bind(about.unwrap_or_default())
        .bind(since)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(read).collect()
    }

    pub(crate) async fn rate_advice(&self, id: &str, helped: bool) -> Result<()> {
        sqlx::query("UPDATE advice SET helped = $2 WHERE id = $1")
            .bind(id)
            .bind(i64::from(helped))
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Counts a question of today, unless there were `limit` already.
    pub(crate) async fn count_question(&self, limit: u32) -> Result<bool> {
        let counted: Option<i64> = sqlx::query_scalar(
            "INSERT INTO advice_days (day, asked) VALUES ($1, 1)
             ON CONFLICT (day) DO UPDATE SET asked = advice_days.asked + 1
                WHERE advice_days.asked < $2
             RETURNING asked",
        )
        .bind(now() / DAY)
        .bind(i64::from(limit))
        .fetch_optional(&self.pool)
        .await?;
        Ok(counted.is_some())
    }

    /// Questions of today.
    pub(crate) async fn questions(&self) -> Result<u64> {
        let asked: Option<i64> = sqlx::query_scalar("SELECT asked FROM advice_days WHERE day = $1")
            .bind(now() / DAY)
            .fetch_optional(&self.pool)
            .await?;
        Ok(unsigned(asked.unwrap_or(0)))
    }

    /// Answers about an event go with it. This is for the others, and for what is older than any
    /// event may be.
    pub(super) async fn clean_advice(&self, before: i64) -> Result<()> {
        sqlx::query("DELETE FROM advice WHERE time < $1")
            .bind(before)
            .execute(&self.pool)
            .await?;
        sqlx::query("DELETE FROM advice_days WHERE day < $1")
            .bind(now() / DAY - 1)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
