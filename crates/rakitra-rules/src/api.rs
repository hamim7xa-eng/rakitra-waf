// SPDX-License-Identifier: AGPL-3.0-only
//! Settings of protocols and API schemas, of rule sets and of feeds (milestone M6).

use std::collections::HashSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::config::{Config, ModeName};

/// What an application's API allows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ApiConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graphql: Option<GraphQlConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grpc: Option<GrpcConfig>,
    /// Inspects the messages clients send over WebSocket.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub websocket: Option<WebSocketConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<SchemaConfig>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct GraphQlConfig {
    /// A path, or the start of one when it ends with `*`.
    #[serde(default = "graphql_path")]
    pub path: String,
    #[serde(default = "ten")]
    pub max_depth: u32,
    /// Fields, counted as often as `first`, `last` or `limit` ask for them.
    #[serde(default = "thousand")]
    pub max_complexity: u64,
    /// Operations in one request.
    #[serde(default = "ten")]
    pub max_batch: u32,
    /// Whether clients may ask for the schema.
    #[serde(default = "yes")]
    pub introspection: bool,
    #[serde(default = "detect")]
    pub mode: ModeName,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct GrpcConfig {
    /// A `FileDescriptorSet`. Calls of methods it does not define match the rule `grpc`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>)]
    pub descriptor: Option<PathBuf>,
    #[serde(default = "detect")]
    pub mode: ModeName,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct WebSocketConfig {
    #[serde(default = "message_bytes")]
    pub max_message_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SchemaConfig {
    /// Learns paths, parameters and JSON bodies from answered requests.
    #[serde(default)]
    pub learn: bool,
    /// An OpenAPI 3 document that requests are checked against.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>)]
    pub file: Option<PathBuf>,
    #[serde(default = "detect")]
    pub mode: ModeName,
}

/// Rules in SecLang: OWASP CRS or an export from ModSecurity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RuleSetConfig {
    pub id: String,
    /// A directory of OWASP CRS, a directory of `.conf` files, or one file.
    #[schema(value_type = String)]
    pub path: PathBuf,
    #[serde(default = "detect")]
    pub mode: ModeName,
    /// Paranoia level of CRS, 1 to 4.
    #[serde(default = "one")]
    pub paranoia: u8,
    /// Anomaly score at which CRS refuses a request.
    #[serde(default = "five")]
    pub threshold: u32,
    /// Applications the set is for. All of them when empty.
    #[serde(default)]
    pub apps: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct FeedsConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patches: Option<PatchFeedConfig>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub threat: Vec<ThreatFeedConfig>,
}

/// Where signed virtual patch packages come from (DT-14).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PatchFeedConfig {
    pub url: String,
    /// The PEM file of the key packages are signed with.
    #[schema(value_type = String)]
    pub public_key: PathBuf,
}

/// A list of addresses that attack others (DT-15).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ThreatFeedConfig {
    pub name: String,
    /// Returns one address or network per line; `#` starts a comment.
    pub url: String,
    #[serde(default = "detect")]
    pub mode: ModeName,
    #[serde(default = "day_hours")]
    pub interval_hours: u32,
}

fn graphql_path() -> String {
    "/graphql".into()
}
fn detect() -> ModeName {
    ModeName::Detect
}
fn yes() -> bool {
    true
}
fn one() -> u8 {
    1
}
fn five() -> u32 {
    5
}
fn ten() -> u32 {
    10
}
fn thousand() -> u64 {
    1000
}
fn message_bytes() -> usize {
    64 * 1024
}
fn day_hours() -> u32 {
    24
}

/// Rule ids that protocol checks use.
pub(crate) const RESERVED: [&str; 3] = ["graphql", "grpc", "openapi"];

/// Ids of rules that are not in `rules`, but that endpoints may name.
pub(crate) fn other_rules(config: &Config) -> HashSet<String> {
    let sets = config.rule_sets.iter().map(|set| set.id.clone());
    let feeds = config
        .feeds
        .threat
        .iter()
        .map(|f| format!("threat-{}", f.name));
    let plugins = config
        .plugins
        .iter()
        .map(|plugin| format!("plugin-{}", plugin.name));
    sets.chain(feeds)
        .chain(plugins)
        .chain(RESERVED.map(str::to_owned))
        .collect()
}

pub(crate) fn validate(config: &Config, problems: &mut Vec<String>) {
    let identifier = |value: &str| {
        !value.is_empty()
            && value.len() <= 56
            && value
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    let mut ids: HashSet<&str> = config.rules.iter().map(|rule| rule.id.as_str()).collect();
    for id in RESERVED {
        if ids.contains(id) {
            problems.push(format!("rule id \"{id}\" is used by the system"));
        }
        ids.insert(id);
    }
    for set in &config.rule_sets {
        let at = format!("rule_sets \"{}\"", set.id);
        if !identifier(&set.id) || !ids.insert(&set.id) {
            problems.push(format!("{at}: id must be unique and use a-z, 0-9, and -"));
        }
        if !(1..=4).contains(&set.paranoia) || set.threshold == 0 {
            problems.push(format!(
                "{at}: paranoia is 1 to 4 and threshold is at least 1"
            ));
        }
        for app in &set.apps {
            if !config.apps.iter().any(|known| known.name == *app) {
                problems.push(format!("{at}: application \"{app}\" does not exist"));
            }
        }
    }
    let address = |url: &str| url.starts_with("https://") || url.starts_with("http://127.0.0.1");
    let mut names = HashSet::new();
    for feed in &config.feeds.threat {
        let at = format!("feeds.threat \"{}\"", feed.name);
        if !identifier(&feed.name) || !names.insert(&feed.name) {
            problems.push(format!("{at}: name must be unique and use a-z, 0-9, and -"));
        }
        if !address(&feed.url) || feed.interval_hours == 0 {
            problems.push(format!(
                "{at}: url must be https and interval_hours at least 1"
            ));
        }
    }
    if config
        .feeds
        .patches
        .as_ref()
        .is_some_and(|feed| !address(&feed.url))
    {
        problems.push("feeds.patches: url must be https".into());
    }
    for app in &config.apps {
        let Some(api) = &app.api else { continue };
        let name = &app.name;
        if let Some(graphql) = &api.graphql {
            if !graphql.path.starts_with('/') {
                problems.push(format!(
                    "application \"{name}\": api.graphql.path starts with /"
                ));
            }
            if graphql.max_depth == 0 || graphql.max_complexity == 0 || graphql.max_batch == 0 {
                problems.push(format!(
                    "application \"{name}\": api.graphql limits are at least 1"
                ));
            }
        }
        if let Some(websocket) = &api.websocket
            && !(1..=app.limits.body_bytes).contains(&websocket.max_message_bytes)
        {
            problems.push(format!(
                "application \"{name}\": api.websocket.max_message_bytes is between 1 and \
                 limits.body_bytes"
            ));
        }
    }
}

/// Where `new` checks less than `old`.
pub(crate) fn loosened(old: &Config, new: &Config, found: &mut Vec<String>) {
    let enforced = |mode: ModeName| mode == ModeName::Block;
    for set in old.rule_sets.iter().filter(|set| enforced(set.mode)) {
        let kept = new.rule_sets.iter().any(|now| {
            now.id == set.id
                && enforced(now.mode)
                && now.path == set.path
                && now.paranoia >= set.paranoia
                && now.threshold <= set.threshold
                && (now.apps.is_empty()
                    || (!set.apps.is_empty() && set.apps.iter().all(|a| now.apps.contains(a))))
        });
        if !kept {
            found.push(format!("rule set {} was loosened", set.id));
        }
    }
    for feed in old.feeds.threat.iter().filter(|feed| enforced(feed.mode)) {
        if !new.feeds.threat.iter().any(|now| now == feed) {
            found.push(format!("threat feed {} was changed or removed", feed.name));
        }
    }
    for app in &new.apps {
        let Some(before) = old.apps.iter().find(|item| item.name == app.name) else {
            continue;
        };
        let Some(old) = &before.api else { continue };
        let now = app.api.clone().unwrap_or_default();
        let name = &app.name;
        if let Some(then) = old.graphql.as_ref().filter(|item| enforced(item.mode)) {
            let kept = now.graphql.as_ref().is_some_and(|now| {
                enforced(now.mode)
                    && now.path == then.path
                    && now.max_depth <= then.max_depth
                    && now.max_complexity <= then.max_complexity
                    && now.max_batch <= then.max_batch
                    && (then.introspection || !now.introspection)
            });
            if !kept {
                found.push(format!("application {name}: GraphQL limits were loosened"));
            }
        }
        if old.grpc.as_ref().is_some_and(|item| enforced(item.mode)) && now.grpc != old.grpc {
            found.push(format!("application {name}: gRPC inspection was changed"));
        }
        if old.websocket.is_some() && now.websocket.is_none() {
            found.push(format!(
                "application {name}: WebSocket messages are no longer inspected"
            ));
        }
        let checked = |api: &ApiConfig| {
            api.schema
                .as_ref()
                .filter(|item| enforced(item.mode))
                .and_then(|item| item.file.clone())
        };
        if checked(old).is_some() && checked(&now) != checked(old) {
            found.push(format!(
                "application {name}: API schema validation was changed"
            ));
        }
    }
}
