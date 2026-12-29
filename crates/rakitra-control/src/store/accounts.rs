// SPDX-License-Identifier: AGPL-3.0-only
//! Accounts, sessions, tokens and the audit log.

use sqlx::Row;
use sqlx::any::AnyRow;

use super::{DAY, Result, Store, list, now, parse, small};

/// SHA-256 of a secret that has enough randomness of its own.
pub(crate) type Hash = [u8; 32];

pub(crate) const SESSION: i64 = DAY / 2;
pub(crate) const SESSION_IDLE: i64 = DAY / 24;
/// Reading something should not write to the database every time.
const SEEN: i64 = 60 * 1000;

#[derive(Debug, Clone)]
pub(crate) struct User {
    pub id: i64,
    pub email: String,
    pub name: String,
    pub role: String,
    /// All applications when empty.
    pub apps: Vec<String>,
    pub password: Option<String>,
    pub secret: Option<Vec<u8>>,
    pub disabled: bool,
    pub created: i64,
    pub last_login: Option<i64>,
    pub recovery_codes: u32,
    pub sessions: u32,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Invitation {
    pub id: i64,
    pub user: Option<i64>,
    pub email: Option<String>,
    pub name: Option<String>,
    pub role: String,
    pub apps: Vec<String>,
    pub expires: i64,
    pub password: Option<String>,
    pub secret: Option<Vec<u8>>,
}

/// What someone chose while they accepted an invitation.
pub(crate) struct Account<'a> {
    pub email: &'a str,
    pub name: &'a str,
    pub role: &'a str,
    pub apps: &'a [String],
    pub password: &'a str,
    pub secret: &'a [u8],
    pub last_code: i64,
    pub recovery_codes: &'a [Hash],
}

#[derive(Debug, Clone)]
pub(crate) struct Token {
    pub id: i64,
    pub name: String,
    pub scopes: Vec<String>,
    pub apps: Vec<String>,
    pub creator: String,
    pub created: i64,
    pub expires: i64,
    pub revoked: Option<i64>,
    pub last_used: Option<i64>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Audit {
    pub id: i64,
    pub time: i64,
    pub actor: String,
    pub interface: String,
    pub action: String,
    pub object: String,
    pub address: String,
    pub result: String,
    pub detail: String,
}

#[derive(Debug, Default)]
pub(crate) struct AuditFilter {
    pub actor: Option<String>,
    pub action: Option<String>,
    pub since: i64,
    pub before: Option<i64>,
    pub limit: u32,
}

impl Store {
    // Users

    pub(crate) async fn users(&self) -> Result<Vec<User>> {
        let rows = sqlx::query(
            "SELECT users.*,
                (SELECT COUNT(*) FROM recovery_codes WHERE \"user\" = users.id) AS codes,
                (SELECT COUNT(*) FROM sessions WHERE \"user\" = users.id AND created > $1 AND seen > $2) AS open
             FROM users ORDER BY email",
        )
        .bind(now() - SESSION)
        .bind(now() - SESSION_IDLE)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(user).collect()
    }

    pub(crate) async fn has_users(&self) -> Result<bool> {
        let any: i64 =
            sqlx::query_scalar("SELECT CASE WHEN EXISTS (SELECT 1 FROM users) THEN 1 ELSE 0 END")
                .fetch_one(&self.pool)
                .await?;
        Ok(any != 0)
    }

    pub(crate) async fn set_role(&self, id: i64, role: &str, apps: &[String]) -> Result<()> {
        sqlx::query("UPDATE users SET role = $1, apps = $2 WHERE id = $3")
            .bind(role)
            .bind(list(apps))
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Also ends the sessions.
    pub(crate) async fn set_disabled(&self, id: i64, disabled: bool) -> Result<()> {
        let mut change = self.pool.begin().await?;
        sqlx::query("UPDATE users SET disabled = $1 WHERE id = $2")
            .bind(i64::from(disabled))
            .bind(id)
            .execute(&mut *change)
            .await?;
        sqlx::query("DELETE FROM sessions WHERE \"user\" = $1")
            .bind(id)
            .execute(&mut *change)
            .await?;
        change.commit().await?;
        Ok(())
    }

    /// Ends all sessions but `keep`.
    pub(crate) async fn set_password(&self, id: i64, password: &str, keep: &Hash) -> Result<()> {
        let mut change = self.pool.begin().await?;
        sqlx::query("UPDATE users SET password = $1 WHERE id = $2")
            .bind(password)
            .bind(id)
            .execute(&mut *change)
            .await?;
        sqlx::query("DELETE FROM sessions WHERE \"user\" = $1 AND hash <> $2")
            .bind(id)
            .bind(&keep[..])
            .execute(&mut *change)
            .await?;
        change.commit().await?;
        Ok(())
    }

    /// Accepts the code of a period once. `false` when it, or a later one, was used before.
    pub(crate) async fn use_code(&self, id: i64, period: i64) -> Result<bool> {
        let changed =
            sqlx::query("UPDATE users SET last_code = $1 WHERE id = $2 AND last_code < $1")
                .bind(period)
                .bind(id)
                .execute(&self.pool)
                .await?;
        Ok(changed.rows_affected() == 1)
    }

    pub(crate) async fn use_recovery_code(&self, id: i64, hash: &Hash) -> Result<bool> {
        let deleted = sqlx::query("DELETE FROM recovery_codes WHERE \"user\" = $1 AND hash = $2")
            .bind(id)
            .bind(&hash[..])
            .execute(&self.pool)
            .await?;
        Ok(deleted.rows_affected() == 1)
    }

    // Invitations

    /// Adds an invitation. Earlier ones for the same person stop working. When it is for an
    /// existing user, their password, authenticator and sessions do too.
    pub(crate) async fn invite(&self, new: &Invitation, hash: &Hash) -> Result<()> {
        let mut change = self.pool.begin().await?;
        // Before there are users, there is only one: for the first administrator.
        sqlx::query(
            "DELETE FROM invitations
             WHERE email IS NOT DISTINCT FROM $1 OR expires <= $2 OR NOT EXISTS (SELECT 1 FROM users)",
        )
        .bind(&new.email)
        .bind(now())
        .execute(&mut *change)
        .await?;
        if let Some(user) = new.user {
            for query in [
                "UPDATE users SET password = NULL, secret = NULL WHERE id = $1",
                "DELETE FROM recovery_codes WHERE \"user\" = $1",
                "DELETE FROM sessions WHERE \"user\" = $1",
            ] {
                sqlx::query(query).bind(user).execute(&mut *change).await?;
            }
        }
        sqlx::query(
            "INSERT INTO invitations (hash, \"user\", email, name, role, expires, apps)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(&hash[..])
        .bind(new.user)
        .bind(&new.email)
        .bind(&new.name)
        .bind(&new.role)
        .bind(new.expires)
        .bind(list(&new.apps))
        .execute(&mut *change)
        .await?;
        change.commit().await?;
        Ok(())
    }

    pub(crate) async fn invitation(&self, hash: &Hash) -> Result<Option<Invitation>> {
        let row = sqlx::query("SELECT * FROM invitations WHERE hash = $1 AND expires > $2")
            .bind(&hash[..])
            .bind(now())
            .fetch_optional(&self.pool)
            .await?;
        row.as_ref()
            .map(|row| {
                Ok(Invitation {
                    id: row.try_get("id")?,
                    user: row.try_get("user")?,
                    email: row.try_get("email")?,
                    name: row.try_get("name")?,
                    role: row.try_get("role")?,
                    apps: parse(row, "apps")?,
                    expires: row.try_get("expires")?,
                    password: row.try_get("password")?,
                    secret: row.try_get("secret")?,
                })
            })
            .transpose()
    }

    /// Remembers what was chosen, until a code proves that the authenticator works.
    pub(crate) async fn enroll(
        &self,
        id: i64,
        email: &str,
        name: &str,
        password: &str,
        secret: &[u8],
    ) -> Result<()> {
        sqlx::query(
            "UPDATE invitations SET email = $1, name = $2, password = $3, secret = $4 WHERE id = $5",
        )
        .bind(email)
        .bind(name)
        .bind(password)
        .bind(secret)
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Uses an invitation. `None` when it was used in the meantime.
    pub(crate) async fn accept(
        &self,
        invitation: &Invitation,
        account: &Account<'_>,
    ) -> Result<Option<i64>> {
        let mut change = self.pool.begin().await?;
        let used = sqlx::query("DELETE FROM invitations WHERE id = $1")
            .bind(invitation.id)
            .execute(&mut *change)
            .await?;
        if used.rows_affected() == 0 {
            return Ok(None);
        }
        // Someone who is new gets the next number, someone who reset keeps theirs.
        let statement = if invitation.user.is_some() {
            sqlx::query_scalar(
                "UPDATE users SET name = $3, password = $5, secret = $6, last_code = $7
                 WHERE id = $1 AND $2 <> '' AND $4 <> '' AND $8 > 0 AND $9 <> '' RETURNING id",
            )
            .bind(invitation.user)
        } else {
            sqlx::query_scalar(
                "INSERT INTO users (email, name, role, password, secret, last_code, created, apps)
                 SELECT $2, $3, $4, $5, $6, $7, $8, $9 WHERE $1 IS NULL RETURNING id",
            )
            .bind(invitation.user)
        };
        let id: i64 = statement
            .bind(account.email)
            .bind(account.name)
            .bind(account.role)
            .bind(account.password)
            .bind(account.secret)
            .bind(account.last_code)
            .bind(now())
            .bind(list(account.apps))
            .fetch_one(&mut *change)
            .await?;
        for code in account.recovery_codes {
            sqlx::query("INSERT INTO recovery_codes (\"user\", hash) VALUES ($1, $2)")
                .bind(id)
                .bind(&code[..])
                .execute(&mut *change)
                .await?;
        }
        change.commit().await?;
        Ok(Some(id))
    }

    // Sessions

    pub(crate) async fn add_session(&self, user: i64, hash: &Hash) -> Result<()> {
        let time = now();
        let mut change = self.pool.begin().await?;
        sqlx::query("INSERT INTO sessions (hash, \"user\", created, seen) VALUES ($1, $2, $3, $4)")
            .bind(&hash[..])
            .bind(user)
            .bind(time)
            .bind(time)
            .execute(&mut *change)
            .await?;
        sqlx::query("UPDATE users SET last_login = $1 WHERE id = $2")
            .bind(time)
            .bind(user)
            .execute(&mut *change)
            .await?;
        change.commit().await?;
        Ok(())
    }

    /// The user of a session that has not ended.
    pub(crate) async fn session(&self, hash: &Hash) -> Result<Option<User>> {
        let time = now();
        let row = sqlx::query(
            "SELECT users.*, sessions.seen, 0 AS open,
                (SELECT COUNT(*) FROM recovery_codes WHERE \"user\" = users.id) AS codes
             FROM sessions JOIN users ON users.id = sessions.\"user\"
             WHERE hash = $1 AND disabled = 0 AND sessions.created > $2 AND seen > $3",
        )
        .bind(&hash[..])
        .bind(time - SESSION)
        .bind(time - SESSION_IDLE)
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else { return Ok(None) };
        if row.try_get::<i64, _>("seen")? < time - SEEN {
            sqlx::query("UPDATE sessions SET seen = $1 WHERE hash = $2")
                .bind(time)
                .bind(&hash[..])
                .execute(&self.pool)
                .await?;
        }
        user(&row).map(Some)
    }

    pub(crate) async fn end_session(&self, hash: &Hash) -> Result<()> {
        sqlx::query("DELETE FROM sessions WHERE hash = $1")
            .bind(&hash[..])
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // Tokens

    pub(crate) async fn add_token(&self, new: &Token, hash: &Hash) -> Result<i64> {
        let added = sqlx::query_scalar(
            "INSERT INTO tokens (hash, name, scopes, apps, creator, created, expires)
             VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
        )
        .bind(&hash[..])
        .bind(&new.name)
        .bind(list(&new.scopes))
        .bind(list(&new.apps))
        .bind(&new.creator)
        .bind(new.created)
        .bind(new.expires)
        .fetch_one(&self.pool)
        .await?;
        Ok(added)
    }

    pub(crate) async fn tokens(&self) -> Result<Vec<Token>> {
        let rows = sqlx::query("SELECT * FROM tokens ORDER BY id DESC")
            .fetch_all(&self.pool)
            .await?;
        rows.iter().map(token).collect()
    }

    /// A token that still works.
    pub(crate) async fn token(&self, hash: &Hash) -> Result<Option<Token>> {
        let time = now();
        let row = sqlx::query(
            "SELECT * FROM tokens WHERE hash = $1 AND revoked IS NULL AND expires > $2",
        )
        .bind(&hash[..])
        .bind(time)
        .fetch_optional(&self.pool)
        .await?;
        let Some(found) = row.as_ref().map(token).transpose()? else {
            return Ok(None);
        };
        if found.last_used.is_none_or(|used| used < time - SEEN) {
            sqlx::query("UPDATE tokens SET last_used = $1 WHERE id = $2")
                .bind(time)
                .bind(found.id)
                .execute(&self.pool)
                .await?;
        }
        Ok(Some(found))
    }

    /// `false` when there is no such token, or it does not work anymore.
    pub(crate) async fn revoke_token(&self, id: i64) -> Result<bool> {
        let changed = sqlx::query(
            "UPDATE tokens SET revoked = $1 WHERE id = $2 AND revoked IS NULL AND expires > $1",
        )
        .bind(now())
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(changed.rows_affected() == 1)
    }

    // Audit log

    pub(crate) async fn add_audit(&self, entry: &Audit) -> Result<()> {
        sqlx::query(
            "INSERT INTO audit (time, actor, interface, action, object, address, result, detail)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(entry.time)
        .bind(&entry.actor)
        .bind(&entry.interface)
        .bind(&entry.action)
        .bind(&entry.object)
        .bind(&entry.address)
        .bind(&entry.result)
        .bind(&entry.detail)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// The newest entries first.
    pub(crate) async fn audit(&self, filter: &AuditFilter) -> Result<Vec<Audit>> {
        let rows = sqlx::query(
            "SELECT * FROM audit
             WHERE time >= $1 AND id < $2
               AND ($3 IS NULL OR actor = $3)
               AND ($4 IS NULL OR substr(action, 1, length($4)) = $4)
             ORDER BY id DESC LIMIT $5",
        )
        .bind(filter.since)
        .bind(filter.before.unwrap_or(i64::MAX))
        .bind(&filter.actor)
        .bind(&filter.action)
        .bind(i64::from(filter.limit))
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|row| {
                Ok(Audit {
                    id: row.try_get("id")?,
                    time: row.try_get("time")?,
                    actor: row.try_get("actor")?,
                    interface: row.try_get("interface")?,
                    action: row.try_get("action")?,
                    object: row.try_get("object")?,
                    address: row.try_get("address")?,
                    result: row.try_get("result")?,
                    detail: row.try_get("detail")?,
                })
            })
            .collect()
    }

    /// Deletes what ended, and audit entries that are older than `audit_days`.
    pub(crate) async fn clean_accounts(&self, audit_days: u32) -> Result<()> {
        let time = now();
        sqlx::query("DELETE FROM sessions WHERE created <= $1 OR seen <= $2")
            .bind(time - SESSION)
            .bind(time - SESSION_IDLE)
            .execute(&self.pool)
            .await?;
        sqlx::query("DELETE FROM invitations WHERE expires <= $1")
            .bind(time)
            .execute(&self.pool)
            .await?;
        sqlx::query("DELETE FROM audit WHERE time < $1")
            .bind(time - i64::from(audit_days) * DAY)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

fn user(row: &AnyRow) -> Result<User> {
    Ok(User {
        id: row.try_get("id")?,
        email: row.try_get("email")?,
        name: row.try_get("name")?,
        role: row.try_get("role")?,
        apps: parse(row, "apps")?,
        password: row.try_get("password")?,
        secret: row.try_get("secret")?,
        disabled: row.try_get::<i64, _>("disabled")? != 0,
        created: row.try_get("created")?,
        last_login: row.try_get("last_login")?,
        recovery_codes: small(Some(row.try_get("codes")?)).unwrap_or(0),
        sessions: small(Some(row.try_get("open")?)).unwrap_or(0),
    })
}

fn token(row: &AnyRow) -> Result<Token> {
    Ok(Token {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        scopes: parse(row, "scopes")?,
        apps: parse(row, "apps")?,
        creator: row.try_get("creator")?,
        created: row.try_get("created")?,
        expires: row.try_get("expires")?,
        revoked: row.try_get("revoked")?,
        last_used: row.try_get("last_used")?,
    })
}
