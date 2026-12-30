// SPDX-License-Identifier: AGPL-3.0-only

use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

/// Either the last `hours`, or everything between `since` and `until`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize, IntoParams)]
#[serde(default)]
#[into_params(parameter_in = Query)]
pub struct StatisticsQuery {
    #[param(required = false)]
    pub app: Option<String>,
    /// 24 when nothing is chosen.
    #[param(required = false)]
    pub hours: Option<u32>,
    #[param(required = false)]
    pub since: Option<i64>,
    #[param(required = false)]
    pub until: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Statistics {
    pub since: i64,
    pub until: i64,
    /// Milliseconds between the points of the series.
    pub step: i64,
    pub totals: Totals,
    /// The same length of time before that. Absent when not all of it was counted.
    pub previous: Option<Totals>,
    pub series: Vec<Point>,
    pub apps: Vec<AppTotals>,
    /// By the category of the rules: a detector, `custom`, `limit`, `access` or `removed`.
    pub categories: Vec<Ranked>,
    pub countries: Vec<Ranked>,
    pub clients: Vec<TopClient>,
    pub paths: Vec<TopPath>,
    pub rules: Vec<TopRule>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Totals {
    pub requests: u64,
    pub blocked: u64,
    /// Something was found, but they were let through.
    pub flagged: u64,
    /// Answers with 4xx, without blocked requests.
    pub client_errors: u64,
    /// Answers with 5xx, without blocked requests.
    pub server_errors: u64,
    /// What the inspection added. Absent when there were no requests.
    pub inspection: Option<Latency>,
    /// From the request to the end of the answer, with the upstream and the network.
    pub total: Option<Latency>,
}

/// Milliseconds that this many percent of the requests did not exceed.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Latency {
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
}

/// Numbers from `time` until the next point.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Point {
    pub time: i64,
    pub requests: u64,
    pub blocked: u64,
    pub flagged: u64,
    pub client_errors: u64,
    pub server_errors: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AppTotals {
    pub app: String,
    pub requests: u64,
    pub blocked: u64,
    pub flagged: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Ranked {
    pub name: String,
    pub events: u64,
    pub blocked: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TopClient {
    pub ip: String,
    pub country: Option<String>,
    pub asn: Option<u32>,
    pub events: u64,
    pub blocked: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TopPath {
    pub app: String,
    /// Ends with `*` when the rest differs between requests.
    pub path: String,
    pub events: u64,
    pub blocked: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TopRule {
    pub id: String,
    /// Absent for built-in checks, and when the rule does not exist anymore.
    pub name: Option<String>,
    pub events: u64,
    pub blocked: u64,
    /// Groups of events that people reported as mistakes, at any time.
    pub mistakes: u64,
}

/// Who visited and what they opened, exact to an hour.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Audience {
    pub since: i64,
    /// Whether a database for countries is installed. Without one, no request has a country.
    pub country_database: bool,
    /// Different IP addresses. An estimate, exact to about 3 percent.
    pub addresses: u64,
    /// Different combinations of address and browser. An estimate, like `addresses`.
    pub visitors: u64,
    /// Different addresses that a rule was triggered by.
    pub attackers: u64,
    /// All of them. The name is empty for addresses that are not in the database.
    pub countries: Vec<Counted>,
    /// Status codes of the answers.
    pub statuses: Vec<Counted>,
    pub browsers: Vec<Counted>,
    /// Operating systems.
    pub systems: Vec<Counted>,
    /// Other sites that led here.
    pub referrers: Vec<Counted>,
    /// Answered with success. Without images, scripts and styles.
    pub pages: Vec<PopularPage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Counted {
    pub name: String,
    pub requests: u64,
    pub blocked: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PopularPage {
    pub app: String,
    /// Ends with `*` when the rest differs between requests.
    pub path: String,
    pub requests: u64,
}

/// What happened in one second.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Pulse {
    pub time: i64,
    pub requests: u64,
    pub blocked: u64,
    pub flagged: u64,
}
