// SPDX-License-Identifier: AGPL-3.0-only
//! Events of one visitor that belong together, as an attack chain (EZ-14).

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// The stages of an attack in their order, with the name that people see. `other` has no place in
/// that order.
pub const STAGES: [(&str, &str); 6] = [
    ("probe", "Looking around"),
    ("sign_in", "Trying to sign in"),
    ("exploit", "Attacking"),
    ("plant", "Planting a program"),
    ("leak", "Leaking data"),
    ("other", "Other"),
];

/// The most serious first, with the name that people see.
pub const LEVELS: [(&str, &str); 4] = [
    ("critical", "Critical"),
    ("high", "High"),
    ("medium", "Medium"),
    ("low", "Low"),
];

fn name_in(list: &[(&'static str, &'static str)], id: &str) -> Option<&'static str> {
    list.iter()
        .find(|(known, _)| *known == id)
        .map(|(_, name)| *name)
}

/// `Attacking` for `exploit`.
pub fn stage_name(id: &str) -> &'static str {
    name_in(&STAGES, id).unwrap_or("Other")
}

/// `High` for `high`.
pub fn level_name(id: &str) -> &'static str {
    name_in(&LEVELS, id).unwrap_or("Low")
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct IncidentQuery {
    pub app: Option<String>,
    /// IP address of the visitor.
    pub client: Option<String>,
    /// Only this level and what is more serious: `critical`, `high`, `medium`, or `low`.
    pub level: Option<String>,
    /// 7 days when absent.
    pub since_hours: Option<u32>,
    pub limit: Option<u32>,
}

/// Suspicious requests of one visitor with short pauses between them. Only what the caller may see
/// is counted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Incident {
    #[schema(example = "INC-7F3A-91C2-04BD")]
    pub id: String,
    /// IP address, or the `/64` network of an IPv6 address.
    pub client: String,
    pub country: Option<String>,
    pub asn: Option<u32>,
    pub first: i64,
    pub last: i64,
    /// `critical`, `high`, `medium`, or `low`.
    pub level: String,
    pub events: u64,
    /// Events that were only recorded. That does not mean that the attack worked.
    pub not_blocked: u64,
    /// In the order of [`STAGES`]. Only those that were seen.
    pub stages: Vec<IncidentStage>,
    pub apps: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct IncidentStage {
    /// `probe`, `sign_in`, `exploit`, `plant`, `leak`, or `other`.
    pub stage: String,
    pub first: i64,
    pub last: i64,
    pub events: u64,
    pub not_blocked: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct IncidentDetail {
    pub incident: Incident,
    /// The oldest first.
    pub steps: Vec<IncidentStep>,
    /// Events that are not in `steps`, because there are too many or they were deleted already.
    pub left_out: u64,
}

/// Events after each other that found the same thing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct IncidentStep {
    pub stage: String,
    pub first: i64,
    pub last: i64,
    pub app: String,
    /// What was found, in words.
    pub title: String,
    /// Absent when the inspection failed.
    pub rule: Option<String>,
    /// `blocked` or `flagged`.
    pub action: String,
    pub events: u64,
    /// Method and path of the first one.
    pub method: String,
    pub path: String,
    /// How many different pages were asked for.
    pub pages: u64,
    /// Id of the first event.
    pub event: String,
}
