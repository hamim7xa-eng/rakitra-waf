// SPDX-License-Identifier: AGPL-3.0-only
//! Settings for running on several servers, and for the optional parts that came with it.

use std::collections::HashSet;
use std::net::SocketAddr;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::config::{Config, ModeName, RuleAction};

/// Standard mode (OP-13): one server holds the configuration, others apply it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ClusterConfig {
    pub role: ClusterRole,
    /// The certificate authority of the cluster, made by `rakitra-waf cluster init`.
    #[schema(value_type = String)]
    pub ca_file: PathBuf,
    #[schema(value_type = String)]
    pub certificate_file: PathBuf,
    #[schema(value_type = String)]
    pub key_file: PathBuf,
    /// Control plane: where nodes connect to.
    #[schema(value_type = Option<String>)]
    pub listen: Option<SocketAddr>,
    /// Control plane: the names of the nodes that may connect.
    #[serde(default)]
    pub nodes: Vec<String>,
    /// Node: the control plane, as `https://name:7443`.
    pub controller: Option<String>,
    /// Node: how often it asks for changes.
    #[serde(default = "five")]
    pub interval_seconds: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ClusterRole {
    /// Manages and distributes the configuration. Does not serve traffic itself.
    Controller,
    /// Serves traffic with the configuration of the control plane.
    Node,
}

/// Rate limits that all nodes count together (OP-14), in Redis or Valkey. While it cannot be
/// reached, each node counts for itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SharedConfig {
    /// A file with `redis://:password@host:6379`.
    #[schema(value_type = String)]
    pub redis_file: PathBuf,
}

/// A rule of its own in WebAssembly (DT-17).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PluginConfig {
    pub name: String,
    #[schema(value_type = String)]
    pub file: PathBuf,
    #[serde(default)]
    pub mode: ModeName,
    #[serde(default)]
    pub action: RuleAction,
    #[serde(default = "five")]
    pub score: u32,
    /// All applications when empty.
    #[serde(default)]
    pub apps: Vec<String>,
    /// Given to the plugin with each request.
    #[serde(default)]
    #[schema(value_type = Object)]
    pub settings: serde_json::Value,
    #[serde(default = "sixteen")]
    pub memory_mb: u32,
    /// Million instructions for one request.
    #[serde(default = "ten")]
    pub fuel_millions: u32,
}

/// Suggestions for rules by a language model (EZ-13). Off unless switched on. Nothing that a model
/// proposes takes effect before it was tried on recorded requests and a person approved it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields, default)]
pub struct AiConfig {
    pub enabled: bool,
    pub provider: AiProvider,
    /// `claude-opus-5-6` when absent, for Claude. Required for a local model.
    pub model: Option<String>,
    /// Claude: a file with the API key.
    #[schema(value_type = Option<String>)]
    pub api_key_file: Option<PathBuf>,
    /// A local model: the address of its chat completions, such as
    /// `http://127.0.0.1:11434/v1/chat/completions`.
    pub endpoint: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AiProvider {
    /// A model on your own server. Nothing leaves it.
    #[default]
    Local,
    /// The Claude API of Anthropic. Masked request data is sent to it.
    Claude,
}

/// Numbers about connections from the Linux kernel (OP-19).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields, default)]
pub struct EbpfConfig {
    pub enabled: bool,
    /// The compiled eBPF program.
    #[schema(value_type = Option<String>)]
    pub program: Option<PathBuf>,
}

/// Applications from Ingress and Gateway API objects of Kubernetes (OP-18).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields, default)]
pub struct KubernetesConfig {
    /// Ingresses with this `ingressClassName`, and routes of gateways with this class.
    pub class: String,
    /// Only this namespace. All of them when absent.
    pub namespace: Option<String>,
    pub gateway_api: bool,
    pub interval_seconds: u32,
    pub cluster_domain: String,
}

impl Default for KubernetesConfig {
    fn default() -> Self {
        Self {
            class: "rakitra".into(),
            namespace: None,
            gateway_api: false,
            interval_seconds: 10,
            cluster_domain: "cluster.local".into(),
        }
    }
}

fn five() -> u32 {
    5
}

fn ten() -> u32 {
    10
}

fn sixteen() -> u32 {
    16
}

impl Config {
    /// Whether the configuration comes from somewhere else, so that it cannot be changed here.
    pub fn follows(&self) -> Option<&'static str> {
        if self
            .cluster
            .as_ref()
            .is_some_and(|cluster| cluster.role == ClusterRole::Node)
        {
            return Some("control plane");
        }
        self.kubernetes.as_ref().map(|_| "Kubernetes objects")
    }
}

pub(crate) fn validate(config: &Config, problems: &mut Vec<String>) {
    let name = |value: &str| {
        !value.is_empty()
            && value.len() <= 56
            && value
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    if let Some(cluster) = &config.cluster {
        if !(1..=300).contains(&cluster.interval_seconds) {
            problems.push("cluster.interval_seconds must be 1 to 300".into());
        }
        match cluster.role {
            ClusterRole::Controller => {
                if cluster.listen.is_none() {
                    problems.push("cluster: a controller needs listen".into());
                }
                if let Some(bad) = cluster.nodes.iter().find(|node| !name(node)) {
                    problems.push(format!("cluster.nodes \"{bad}\": use a-z, 0-9, and -"));
                }
            }
            ClusterRole::Node => {
                if !cluster
                    .controller
                    .as_ref()
                    .is_some_and(|url| url.starts_with("https://"))
                {
                    problems
                        .push("cluster: a node needs a controller starting with https://".into());
                }
                if config.kubernetes.is_some() {
                    problems.push("a cluster node and kubernetes cannot be used together".into());
                }
            }
        }
    }
    let mut seen = HashSet::new();
    for plugin in &config.plugins {
        let at = format!("plugins \"{}\"", plugin.name);
        if !name(&plugin.name) || !seen.insert(&plugin.name) {
            problems.push(format!("{at}: name must be unique and use a-z, 0-9, and -"));
        }
        if !(1..=256).contains(&plugin.memory_mb) || !(1..=1000).contains(&plugin.fuel_millions) {
            problems.push(format!(
                "{at}: memory_mb is 1 to 256 and fuel_millions 1 to 1000"
            ));
        }
        for app in &plugin.apps {
            if !config.apps.iter().any(|known| known.name == *app) {
                problems.push(format!("{at}: application \"{app}\" does not exist"));
            }
        }
    }
    let ai = &config.ai;
    if ai.enabled {
        match ai.provider {
            AiProvider::Claude if ai.api_key_file.is_none() => {
                problems.push("ai: provider claude needs api_key_file".into());
            }
            AiProvider::Local => {
                let local = ai.endpoint.as_ref().is_some_and(|url| {
                    url.starts_with("https://") || url.starts_with("http://127.0.0.1")
                });
                if !local || ai.model.is_none() {
                    problems.push(
                        "ai: provider local needs a model and an endpoint (https or 127.0.0.1)"
                            .into(),
                    );
                }
            }
            AiProvider::Claude => {}
        }
    }
    if config.ebpf.enabled && config.ebpf.program.is_none() {
        problems.push("ebpf: set program to the eBPF file".into());
    }
    if let Some(kubernetes) = &config.kubernetes
        && !(2..=300).contains(&kubernetes.interval_seconds)
    {
        problems.push("kubernetes.interval_seconds must be 2 to 300".into());
    }
}
