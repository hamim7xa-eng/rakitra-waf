// SPDX-License-Identifier: AGPL-3.0-only
//! How long data is kept, what is recorded and what is masked (W35).

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct DataSettings {
    pub event_days: u32,
    /// Whether requests are recorded for replay.
    pub recording: bool,
    pub recording_days: u32,
    /// Share of ordinary requests that are recorded.
    pub sample_percent: u32,
    pub audit_days: u32,
    /// The oldest recordings and events are deleted once the database is larger than this.
    pub max_mb: u32,
    /// Names whose values are masked in addition to the built-in ones.
    pub mask: Vec<String>,
}

/// The settings, and what is stored now.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct DataOverview {
    pub settings: DataSettings,
    pub bytes: u64,
    pub events: u64,
    pub recordings: u64,
    pub audit_entries: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DataChange {
    pub settings: DataSettings,
    pub dry_run: bool,
    pub accept_loosening: bool,
}
