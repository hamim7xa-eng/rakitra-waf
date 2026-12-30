// SPDX-License-Identifier: AGPL-3.0-only
//! Conversations with the AI chat (EZ-15). Every question here is about one person, so that nobody
//! can get to a conversation of someone else.

use sqlx::Row;
use sqlx::any::AnyRow;

use super::{DAY, Result, Store, list, now, unsigned};

/// A conversation, and what someone must be allowed to see to read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StoredChat {
    pub id: String,
    pub person: String,
    pub started: i64,
    pub last: i64,
    pub title: String,
    /// Names of scopes.
    pub scopes: Vec<String>,
    /// All applications when empty.
    pub apps: Vec<String>,
    /// JSON.
    pub names: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StoredMessage {
    pub number: i64,
    pub time: i64,
    pub state: String,
    pub content: String,
}

/// Whether one more message of today is allowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Counted {
    Yes,
    PersonFull,
    ServerFull,
}

fn read(row: &AnyRow) -> Result<StoredChat> {
    let names = |column| -> Result<Vec<String>> {
        let text: String = row.try_get(column)?;
        serde_json::from_str(&text).map_err(|error| sqlx::Error::Decode(error.into()).into())
    };
    Ok(StoredChat {
        id: row.try_get("id")?,
        person: row.try_get("person")?,
        started: row.try_get("started")?,
        last: row.try_get("last")?,
        title: row.try_get("title")?,
        scopes: names("scopes")?,
        apps: names("apps")?,
        names: row.try_get("names")?,
    })
}

const UPDATE: &str = "UPDATE chats SET last = $3, scopes = $4, apps = $5, names = $6
     WHERE id = $1 AND person = $2";

impl Store {
    /// To make a conversation old or long.
    #[cfg(test)]
    pub(crate) async fn run_for_tests(&self, change: &str) {
        sqlx::raw_sql(sqlx::AssertSqlSafe(change.to_owned()))
            .execute(&self.pool)
            .await
            .unwrap();
    }

    /// Adds a message, and the conversation when it is the first one.
    pub(crate) async fn add_chat_message(
        &self,
        chat: &StoredChat,
        message: &StoredMessage,
    ) -> Result<()> {
        let mut change = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO chats (id, person, started, last, title, scopes, apps, names)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8) ON CONFLICT (id) DO NOTHING",
        )
        .bind(&chat.id)
        .bind(&chat.person)
        .bind(chat.started)
        .bind(chat.last)
        .bind(&chat.title)
        .bind(list(&chat.scopes))
        .bind(list(&chat.apps))
        .bind(&chat.names)
        .execute(&mut *change)
        .await?;
        sqlx::query(UPDATE)
            .bind(&chat.id)
            .bind(&chat.person)
            .bind(chat.last)
            .bind(list(&chat.scopes))
            .bind(list(&chat.apps))
            .bind(&chat.names)
            .execute(&mut *change)
            .await?;
        sqlx::query(
            "INSERT INTO chat_messages (chat, number, time, state, content)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(&chat.id)
        .bind(message.number)
        .bind(message.time)
        .bind(&message.state)
        .bind(&message.content)
        .execute(&mut *change)
        .await?;
        change.commit().await?;
        Ok(())
    }

    /// Stores how a message ended. Returns `false` when it had ended already, or was deleted.
    pub(crate) async fn end_chat_message(
        &self,
        chat: &StoredChat,
        message: &StoredMessage,
    ) -> Result<bool> {
        let mut change = self.pool.begin().await?;
        let ended = sqlx::query(
            "UPDATE chat_messages SET state = $3, content = $4
             WHERE chat = $1 AND number = $2 AND state = 'thinking'",
        )
        .bind(&chat.id)
        .bind(message.number)
        .bind(&message.state)
        .bind(&message.content)
        .execute(&mut *change)
        .await?
        .rows_affected();
        if ended == 0 {
            return Ok(false);
        }
        sqlx::query(UPDATE)
            .bind(&chat.id)
            .bind(&chat.person)
            .bind(chat.last)
            .bind(list(&chat.scopes))
            .bind(list(&chat.apps))
            .bind(&chat.names)
            .execute(&mut *change)
            .await?;
        change.commit().await?;
        Ok(true)
    }

    pub(crate) async fn chat(&self, person: &str, id: &str) -> Result<Option<StoredChat>> {
        let row = sqlx::query("SELECT * FROM chats WHERE id = $1 AND person = $2")
            .bind(id)
            .bind(person)
            .fetch_optional(&self.pool)
            .await?;
        row.as_ref().map(read).transpose()
    }

    /// The newest first, with the number of their messages.
    pub(crate) async fn chats(&self, person: &str) -> Result<Vec<(StoredChat, u64)>> {
        let rows = sqlx::query(
            "SELECT chats.*,
                    (SELECT COUNT(*) FROM chat_messages WHERE chat = chats.id) AS messages
             FROM chats WHERE person = $1 ORDER BY last DESC, id LIMIT 200",
        )
        .bind(person)
        .fetch_all(&self.pool)
        .await?;
        let read = |row: &AnyRow| Ok((read(row)?, unsigned(row.try_get("messages")?)));
        rows.iter().map(read).collect()
    }

    /// The oldest first.
    pub(crate) async fn chat_messages(&self, chat: &str) -> Result<Vec<StoredMessage>> {
        let rows = sqlx::query(
            "SELECT number, time, state, content FROM chat_messages WHERE chat = $1
             ORDER BY number",
        )
        .bind(chat)
        .fetch_all(&self.pool)
        .await?;
        let read = |row: &AnyRow| {
            Ok(StoredMessage {
                number: row.try_get("number")?,
                time: row.try_get("time")?,
                state: row.try_get("state")?,
                content: row.try_get("content")?,
            })
        };
        rows.iter().map(read).collect()
    }

    pub(crate) async fn delete_chat(&self, person: &str, id: &str) -> Result<bool> {
        let deleted = sqlx::query("DELETE FROM chats WHERE id = $1 AND person = $2")
            .bind(id)
            .bind(person)
            .execute(&self.pool)
            .await?;
        Ok(deleted.rows_affected() > 0)
    }

    /// Counts a message of today, unless there were too many already. Deleting a conversation does
    /// not give any back.
    pub(crate) async fn count_chat(
        &self,
        person: &str,
        most_of_person: u32,
        most: u32,
    ) -> Result<Counted> {
        let mut change = self.pool.begin().await?;
        for (name, limit, full) in [
            (person, most_of_person, Counted::PersonFull),
            ("", most, Counted::ServerFull),
        ] {
            let counted: Option<i64> = sqlx::query_scalar(
                "INSERT INTO chat_days (day, person, sent) VALUES ($1, $2, 1)
                 ON CONFLICT (day, person) DO UPDATE SET sent = chat_days.sent + 1
                    WHERE chat_days.sent < $3
                 RETURNING sent",
            )
            .bind(now() / DAY)
            .bind(name)
            .bind(i64::from(limit))
            .fetch_optional(&mut *change)
            .await?;
            if counted.is_none() {
                change.rollback().await?;
                return Ok(full);
            }
        }
        change.commit().await?;
        Ok(Counted::Yes)
    }

    /// Messages of today, of this person and of everyone.
    pub(crate) async fn chat_messages_today(&self, person: &str) -> Result<(u64, u64)> {
        let mut found = [0, 0];
        for (count, name) in found.iter_mut().zip([person, ""]) {
            let sent: Option<i64> =
                sqlx::query_scalar("SELECT sent FROM chat_days WHERE day = $1 AND person = $2")
                    .bind(now() / DAY)
                    .bind(name)
                    .fetch_optional(&self.pool)
                    .await?;
            *count = unsigned(sent.unwrap_or(0));
        }
        Ok((found[0], found[1]))
    }

    pub(crate) async fn clean_chats(&self, before: i64) -> Result<()> {
        sqlx::query("DELETE FROM chats WHERE last < $1")
            .bind(before)
            .execute(&self.pool)
            .await?;
        sqlx::query("DELETE FROM chat_days WHERE day < $1")
            .bind(now() / DAY - 1)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Deletes the oldest tenth, when the database is too large. Returns how many.
    pub(super) async fn shrink_chats(&self) -> Result<u64> {
        let deleted = sqlx::query(
            "DELETE FROM chats WHERE id IN (SELECT id FROM chats ORDER BY last
             LIMIT (SELECT COUNT(*) / 10 + 1 FROM chats))",
        )
        .execute(&self.pool)
        .await?;
        Ok(deleted.rows_affected())
    }
}
