// SPDX-License-Identifier: AGPL-3.0-only
//! What other programs learn: metrics, notifications and syslog (OP-09, OP-10, OP-12).
//!
//! Secrets are in files of their own. The configuration has a history that more people can read.

use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::upstream::is_domain;

/// Metrics for Prometheus, at `/metrics`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct MetricsConfig {
    pub listen: SocketAddr,
    /// File with the token that a request must have. Required outside of this computer.
    pub token_file: Option<PathBuf>,
}

impl Default for MetricsConfig {
    fn default() -> Self {
        Self {
            listen: SocketAddr::from(([127, 0, 0, 1], 9100)),
            token_file: None,
        }
    }
}

/// Where messages go, and what they are about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct NotificationsConfig {
    pub telegram: Option<TelegramConfig>,
    pub discord: Option<AddressConfig>,
    pub webhook: Option<AddressConfig>,
    /// Many more blocked requests than usual.
    pub block_spikes: bool,
    /// An upstream that stopped answering, and when it is back.
    pub upstreams: bool,
    /// Certificates that end soon or could not be issued.
    pub certificates: bool,
    pub every_block: bool,
    /// Messages about the same thing are at least this far apart.
    pub pause_minutes: u32,
}

impl Default for NotificationsConfig {
    fn default() -> Self {
        Self {
            telegram: None,
            discord: None,
            webhook: None,
            block_spikes: true,
            upstreams: true,
            certificates: true,
            every_block: false,
            pause_minutes: 15,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TelegramConfig {
    /// Number of a chat, or `@name` of a channel.
    pub chat_id: String,
    /// File with the token of the bot.
    pub token_file: PathBuf,
    /// Differs for people with a Bot API server of their own.
    #[serde(default = "telegram_api")]
    pub api: String,
}

pub fn telegram_api() -> String {
    "https://api.telegram.org".into()
}

/// The address contains a secret, so it is in a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddressConfig {
    pub url_file: PathBuf,
}

/// Events and the audit log for a SIEM, as RFC 5424.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyslogConfig {
    /// `host:port`
    pub address: String,
    #[serde(default)]
    pub protocol: SyslogProtocol,
    #[serde(default)]
    pub format: SyslogFormat,
    /// PEM file with the authority that signed the certificate of the server.
    #[serde(default)]
    pub ca: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SyslogProtocol {
    #[default]
    Tls,
    Tcp,
    Udp,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SyslogFormat {
    #[default]
    Json,
    /// Common Event Format.
    Cef,
}

impl SyslogConfig {
    /// Host, without the brackets of an IPv6 address, and port.
    pub fn target(&self) -> Option<(&str, u16)> {
        let (host, port) = self.address.rsplit_once(':')?;
        let port = port.parse().ok().filter(|port| *port != 0)?;
        let inside = host
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'));
        let valid = match inside {
            Some(host) => host.parse::<IpAddr>().is_ok_and(|ip| ip.is_ipv6()),
            None => is_domain(host) || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_ipv4()),
        };
        valid.then_some((inside.unwrap_or(host), port))
    }
}

/// The parts of the configuration that this is about.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Integrations {
    pub metrics: Option<MetricsConfig>,
    pub notifications: NotificationsConfig,
    pub syslog: Option<SyslogConfig>,
}

impl Integrations {
    pub(crate) fn problems(&self, problems: &mut Vec<String>) {
        if let Some(metrics) = &self.metrics
            && !metrics.listen.ip().is_loopback()
            && metrics.token_file.is_none()
        {
            problems.push(format!(
                "other computers can reach metrics.listen {}, so set metrics.token_file",
                metrics.listen
            ));
        }
        let notifications = &self.notifications;
        if !(1..=1440).contains(&notifications.pause_minutes) {
            problems.push("notifications.pause_minutes must be 1 to 1440".into());
        }
        if let Some(telegram) = &notifications.telegram {
            let chat = &telegram.chat_id;
            let digits = chat.strip_prefix('-').unwrap_or(chat);
            let is_number = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());
            let is_name = chat.strip_prefix('@').is_some_and(|name| {
                !name.is_empty()
                    && name
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            });
            if !is_number && !is_name {
                problems.push(format!(
                    "notifications.telegram.chat_id \"{chat}\" must be a number or @channel_name"
                ));
            }
            if !telegram.api.starts_with("https://") && !telegram.api.starts_with("http://") {
                problems.push("notifications.telegram.api must start with https://".into());
            }
        }
        if let Some(syslog) = &self.syslog {
            if syslog.target().is_none() {
                problems.push(format!(
                    "syslog.address \"{}\" must look like host:port, for example siem.example.com:6514",
                    syslog.address
                ));
            }
            if syslog.ca.is_some() && syslog.protocol != SyslogProtocol::Tls {
                problems.push("syslog.ca is only for protocol tls".into());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Config, loosened};

    fn parse(more: &str) -> Result<Config, String> {
        let yaml = format!("version: 1\nproxy: {{listen: ['127.0.0.1:80']}}\n{more}");
        Config::parse(&yaml).map_err(|error| error.to_string())
    }

    #[test]
    fn everything_is_off_until_it_is_asked_for() {
        let config = parse("").unwrap().integrations();
        assert!(config.metrics.is_none() && config.syslog.is_none());
        assert!(config.notifications.telegram.is_none() && !config.notifications.every_block);
    }

    #[test]
    fn explains_what_is_wrong() {
        for (yaml, problem) in [
            (
                "metrics: {listen: '0.0.0.0:9100'}",
                "set metrics.token_file",
            ),
            ("metrics: {listen: '127.0.0.1:80'}", "used twice"),
            ("notifications: {pause_minutes: 0}", "1 to 1440"),
            (
                "notifications: {telegram: {chat_id: ana, token_file: /t}}",
                "chat_id \"ana\"",
            ),
            ("syslog: {address: siem.test}", "must look like host:port"),
            (
                "syslog: {address: 'siem.test:0'}",
                "must look like host:port",
            ),
            (
                "syslog: {address: 'siem.test:514', protocol: udp, ca: /ca.pem}",
                "only for protocol tls",
            ),
        ] {
            let error = parse(yaml).unwrap_err();
            assert!(error.contains(problem), "{yaml}: {error}");
        }
        for address in ["siem.test:6514", "192.0.2.1:514", "[2001:db8::1]:6514"] {
            let config = parse(&format!("syslog: {{address: '{address}'}}")).unwrap();
            assert!(config.syslog.unwrap().target().is_some());
        }
    }

    #[test]
    fn metrics_for_other_computers_need_consent() {
        let near = parse("metrics: {}").unwrap();
        let far = parse("metrics: {listen: '0.0.0.0:9100', token_file: /t}").unwrap();
        assert_eq!(loosened(&near, &far).len(), 1);
        assert!(loosened(&far, &near).is_empty());
        assert!(loosened(&far, &far).is_empty());
    }
}
