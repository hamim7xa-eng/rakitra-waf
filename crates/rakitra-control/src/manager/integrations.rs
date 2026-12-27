// SPDX-License-Identifier: AGPL-3.0-only
//! Settings for metrics, notifications and syslog (W31, W34). Secrets go to files of their own,
//! and are never sent back or logged.

use std::path::PathBuf;

use rakitra_client::{
    Alert, Channel, Done, IntegrationTest, Integrations, Metrics, MetricsChange, MetricsPlan,
    Notifications, NotificationsChange, Plan, Syslog, SyslogChange, Telegram,
};
use rakitra_rules::{
    self as rules, AddressConfig, Config, MetricsConfig, SyslogConfig, SyslogProtocol,
    TelegramConfig, edit_integrations, telegram_api,
};

use super::certificates::Saved;
use super::{Manager, Outcome, Refusal, Target, running};
use crate::accounts::new_secret;
use crate::{outgoing, secrets};

/// Files that cannot be used. The rest of the configuration does not depend on them.
pub(super) async fn warnings(config: &Config) -> Vec<String> {
    let parts = config.integrations();
    let notifications = &parts.notifications;
    let telegram = notifications.telegram.as_ref();
    let files = [
        parts.metrics.as_ref().and_then(|m| m.token_file.as_ref()),
        telegram.map(|telegram| &telegram.token_file),
        notifications.discord.as_ref().map(|to| &to.url_file),
        notifications.webhook.as_ref().map(|to| &to.url_file),
    ];
    let mut warnings = Vec::new();
    for file in files.into_iter().flatten() {
        warnings.extend(secrets::read(file).await.err());
    }
    warnings
}

/// A secret that still has to be written, and where.
type New = Vec<(PathBuf, String)>;

/// Who changes something, and how.
struct Step<'a> {
    note: &'a str,
    actor: &'a str,
    dry_run: bool,
    accept_loosening: bool,
}

impl Manager {
    pub(crate) async fn integrations(&self) -> Integrations {
        let parts = self.active.lock().await.config.integrations();
        let alerts = &self.recorder.alerts;
        let channel = async |config: Option<&AddressConfig>, name| {
            let config = config?;
            let url = secrets::read(&config.url_file).await;
            Some(Channel {
                server: url.ok().and_then(|url| outgoing::origin(&url)),
                status: alerts.status(name),
            })
        };
        let from = &parts.notifications;
        Integrations {
            metrics: parts.metrics.map(|config| {
                let (listening, error) = self.metrics.state();
                Metrics {
                    listen: config.listen.to_string(),
                    token: config.token_file.is_some(),
                    listening,
                    error,
                }
            }),
            notifications: Notifications {
                telegram: from.telegram.as_ref().map(|config| Telegram {
                    chat_id: config.chat_id.clone(),
                    status: alerts.status("telegram"),
                }),
                discord: channel(from.discord.as_ref(), "discord").await,
                webhook: channel(from.webhook.as_ref(), "webhook").await,
                block_spikes: from.block_spikes,
                upstreams: from.upstreams,
                certificates: from.certificates,
                every_block: from.every_block,
                pause_minutes: from.pause_minutes,
            },
            syslog: parts.syslog.map(|config| Syslog {
                address: config.address,
                protocol: config.protocol,
                format: config.format,
                ca: config.ca.map(|path| path.display().to_string()),
                status: self.recorder.syslog.status(),
            }),
        }
    }

    pub(crate) fn alerts(&self) -> Vec<Alert> {
        self.recorder.alerts.recent()
    }

    pub(crate) async fn set_metrics(
        &self,
        change: &MetricsChange,
        actor: &str,
    ) -> Outcome<MetricsPlan> {
        let mut token = None;
        let step = Step {
            note: if change.enabled {
                "changed metrics settings"
            } else {
                "turned metrics off"
            },
            actor,
            dry_run: change.dry_run,
            accept_loosening: change.accept_loosening,
        };
        let edit = async |parts: &mut rules::Integrations, new: &mut New| {
            if !change.enabled {
                parts.metrics = None;
                return Ok(Vec::new());
            }
            let listen = change.listen.trim();
            let listen = listen.parse().map_err(|_| {
                Refusal::Invalid(format!(
                    "address \"{listen}\" must be written as IP:port, e.g. 127.0.0.1:9100"
                ))
            })?;
            let old = parts.metrics.take();
            if old.as_ref().is_none_or(|old| old.listen != listen) {
                rakitra_proxy::check_address(listen).map_err(|error| {
                    Refusal::Invalid(format!("{listen} cannot be used: {error}"))
                })?;
            }
            let token_file = match change.token.as_str() {
                "keep" => old.and_then(|old| old.token_file),
                "none" => None,
                "new" => {
                    let (secret, _) = new_secret("rwm_")?;
                    let path = self.secret_path("metrics")?;
                    new.push((path.clone(), secret.clone()));
                    token = Some(secret);
                    Some(path)
                }
                other => {
                    return Err(Refusal::Invalid(format!(
                        "token \"{other}\": use keep, new, or none"
                    )));
                }
            };
            parts.metrics = Some(MetricsConfig { listen, token_file });
            Ok(Vec::new())
        };
        let plan = self.set_integrations(step, edit).await?;
        // Nobody has to keep a token that is not used.
        let token = token.filter(|_| plan.applied);
        Ok(MetricsPlan { plan, token })
    }

    pub(crate) async fn set_notifications(
        &self,
        change: &NotificationsChange,
        actor: &str,
    ) -> Outcome<Plan> {
        let step = Step {
            note: "changed notification settings",
            actor,
            dry_run: change.dry_run,
            accept_loosening: change.accept_loosening,
        };
        let edit = async |parts: &mut rules::Integrations, new: &mut New| {
            let mut warnings = Vec::new();
            let config = &mut parts.notifications;
            config.telegram = match &change.telegram {
                Some(wanted) => {
                    let old = config.telegram.take();
                    let api = old
                        .as_ref()
                        .map_or_else(telegram_api, |old| old.api.clone());
                    let old = old.map(|old| old.token_file);
                    let what = "Telegram bot token";
                    let token = wanted.token.as_deref();
                    if let Some(token) = token.map(str::trim).filter(|token| !token.is_empty())
                        && !is_bot_token(token)
                    {
                        return Err(Refusal::Invalid(format!(
                            "{what} must look like 123456:ABC..., as given by @BotFather"
                        )));
                    }
                    Some(TelegramConfig {
                        chat_id: wanted.chat_id.trim().into(),
                        token_file: self.secret("telegram", what, token, old, new)?,
                        api,
                    })
                }
                None => None,
            };
            let channels = [
                ("discord", &change.discord, &mut config.discord),
                ("webhook", &change.webhook, &mut config.webhook),
            ];
            for (name, wanted, place) in channels {
                let Some(wanted) = wanted else {
                    *place = None;
                    continue;
                };
                let url = wanted.url.as_deref().map(str::trim);
                if let Some(url) = url.filter(|url| !url.is_empty()) {
                    let origin = outgoing::origin(url).ok_or_else(|| {
                        Refusal::Invalid(format!("the {name} address must start with https://"))
                    })?;
                    if origin.starts_with("http://") {
                        warnings.push(format!(
                            "notifications are sent to {origin} without encryption"
                        ));
                    }
                }
                let old = place.take().map(|old| old.url_file);
                let url_file = self.secret(name, &format!("{name} address"), url, old, new)?;
                *place = Some(AddressConfig { url_file });
            }
            config.block_spikes = change.block_spikes;
            config.upstreams = change.upstreams;
            config.certificates = change.certificates;
            config.every_block = change.every_block;
            config.pause_minutes = change.pause_minutes;
            Ok(warnings)
        };
        self.set_integrations(step, edit).await
    }

    pub(crate) async fn set_syslog(&self, change: &SyslogChange, actor: &str) -> Outcome<Plan> {
        let step = Step {
            note: if change.enabled {
                "set up syslog"
            } else {
                "turn off syslog"
            },
            actor,
            dry_run: change.dry_run,
            accept_loosening: change.accept_loosening,
        };
        let edit = async |parts: &mut rules::Integrations, _: &mut New| {
            if !change.enabled {
                parts.syslog = None;
                return Ok(Vec::new());
            }
            let ca = change.ca.as_deref().map(str::trim);
            let config = SyslogConfig {
                address: change.address.trim().into(),
                protocol: change.protocol,
                format: change.format,
                ca: ca.filter(|path| !path.is_empty()).map(PathBuf::from),
            };
            let near = config.target().is_some_and(|(host, _)| {
                let ip = host.parse::<std::net::IpAddr>();
                host == "localhost" || ip.is_ok_and(|ip| ip.is_loopback())
            });
            let mut warnings = Vec::new();
            if config.protocol != SyslogProtocol::Tls && !near {
                warnings.push(format!(
                    "events include visitor IP addresses and are sent to {} without encryption",
                    config.address
                ));
            }
            parts.syslog = Some(config);
            Ok(warnings)
        };
        self.set_integrations(step, edit).await
    }

    async fn set_integrations(
        &self,
        step: Step<'_>,
        edit: impl AsyncFnOnce(&mut rules::Integrations, &mut New) -> Outcome<Vec<String>>,
    ) -> Outcome<Plan> {
        let mut active = self.active.lock().await;
        let store = self.store()?;
        let mut parts = active.config.integrations();
        let mut new = New::new();
        let warnings = edit(&mut parts, &mut new).await?;
        let yaml = edit_integrations(&active.yaml, &parts)?;
        let mut saved = Saved::default();
        if !step.dry_run {
            for (path, secret) in &new {
                saved.add(path, secret.as_bytes())?;
            }
        }
        let all = store.exceptions().await?;
        let target = Target {
            yaml: &yaml,
            exceptions: running(&all),
            note: step.note,
            actor: step.actor,
        };
        let mut plan = self
            .change(
                &mut active,
                store,
                all,
                target,
                step.dry_run,
                step.accept_loosening,
            )
            .await?;
        if plan.applied {
            saved.keep();
        }
        plan.warnings.extend(warnings);
        Ok(plan)
    }

    /// A new name each time, so that a rollback of the configuration finds the previous secret.
    pub(super) fn secret_path(&self, name: &str) -> Outcome<PathBuf> {
        let mut random = [0; 8];
        getrandom::fill(&mut random)
            .map_err(|error| Refusal::Unavailable(format!("random number: {error}")))?;
        let random = u64::from_ne_bytes(random);
        let folder = self.data_folder("secrets")?;
        Ok(folder.join(format!("{name}-{random:016x}")))
    }

    /// The file with a secret: a new one, or the present one when there is nothing new.
    fn secret(
        &self,
        name: &str,
        what: &str,
        text: Option<&str>,
        old: Option<PathBuf>,
        new: &mut New,
    ) -> Outcome<PathBuf> {
        let text = text.map(str::trim).filter(|text| !text.is_empty());
        let Some(text) = text else {
            return old.ok_or_else(|| Refusal::Invalid(format!("enter {what}")));
        };
        let secret = secrets::check(text)
            .map_err(|problem| Refusal::Invalid(format!("{what} {problem}")))?;
        let path = self.secret_path(name)?;
        new.push((path.clone(), secret));
        Ok(path)
    }

    /// Sends a message right away.
    pub(crate) async fn test_integration(&self, request: &IntegrationTest) -> Outcome<Done> {
        let target = request.target.as_str();
        let (sent, name) = match target {
            "syslog" => (self.recorder.syslog.test().await, "syslog"),
            "telegram" => (self.recorder.alerts.test(target).await, "Telegram"),
            "discord" => (self.recorder.alerts.test(target).await, "Discord"),
            "webhook" => (self.recorder.alerts.test(target).await, "webhook"),
            _ => {
                return Err(Refusal::NotFound(format!("unknown target \"{target}\"")));
            }
        };
        sent.map_err(|error| Refusal::Invalid(format!("{name}: {error}")))?;
        let config = self.active.lock().await.config.syslog.clone();
        let blind = config.is_some_and(|config| config.protocol == SyslogProtocol::Udp);
        let message = if target == "syslog" && blind {
            "Test message sent. UDP does not report whether it arrived, so check the \
             SIEM."
                .into()
        } else {
            format!("Test message sent to {name}.")
        };
        Ok(Done { message })
    }
}

/// `123456:ABC-def`. It becomes part of an address.
fn is_bot_token(text: &str) -> bool {
    text.split_once(':').is_some_and(|(number, rest)| {
        !number.is_empty()
            && number.bytes().all(|byte| byte.is_ascii_digit())
            && !rest.is_empty()
            && rest
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    })
}
