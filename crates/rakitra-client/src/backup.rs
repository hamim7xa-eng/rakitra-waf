// SPDX-License-Identifier: AGPL-3.0-only
//! Backups and restoring them (W38).

use rakitra_rules::BackupSchedule;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct BackupFile {
    pub name: String,
    pub time: i64,
    pub bytes: u64,
    /// Made by the schedule. Only these are deleted by it.
    pub automatic: bool,
}

/// A restore that is applied at the next start of the service.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PendingRestore {
    pub name: String,
    /// When the backup was made.
    pub time: i64,
    /// Version of the program that made it.
    pub version: String,
    pub apps: usize,
    /// Files outside the data folder that are in the backup and are not on this server.
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Backups {
    pub schedule: BackupSchedule,
    /// Automatic backups that are kept.
    pub keep: u32,
    pub passphrase_set: bool,
    pub directory: String,
    /// The newest first.
    pub files: Vec<BackupFile>,
    pub pending: Option<PendingRestore>,
    /// Why the last backup did not work.
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BackupSettingsChange {
    pub schedule: BackupSchedule,
    pub keep: u32,
    /// Absent to keep the present one. Backups that exist keep theirs.
    pub passphrase: Option<String>,
    pub dry_run: bool,
    pub accept_loosening: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RestoreRequest {
    pub passphrase: String,
}
