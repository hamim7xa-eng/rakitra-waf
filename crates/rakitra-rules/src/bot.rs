// SPDX-License-Identifier: AGPL-3.0-only
//! Settings of an application against bots and for access (M5). Every setting of a section has a
//! default, so that a section can be switched on first and filled in afterwards.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::config::{AppConfig, ModeName};

/// What happens to a visitor who is under suspicion.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BotAction {
    #[default]
    Block,
    Challenge,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChallengeWhen {
    /// Only visitors that a rule, a rate limit or their behaviour points at.
    #[default]
    Suspicious,
    Always,
}

#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Difficulty {
    Low,
    #[default]
    Medium,
    High,
}

impl Difficulty {
    /// Zero bits that the hash of a solution starts with.
    pub fn bits(self) -> u32 {
        match self {
            Self::Low => 14,
            Self::Medium => 17,
            Self::High => 20,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CaptchaProvider {
    #[default]
    Turnstile,
    Hcaptcha,
    Recaptcha,
}

/// A CAPTCHA of a provider. Proof of work stays available for when it cannot be reached (AB-04).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct CaptchaConfig {
    pub provider: CaptchaProvider,
    pub site_key: String,
    #[schema(value_type = Option<String>)]
    pub secret_file: Option<PathBuf>,
    /// Replaces the address of the provider where the answers are checked.
    pub verify_url: Option<String>,
}

/// Lets browsers prove that they spend work before they reach the application (AB-03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct ChallengeConfig {
    pub mode: ModeName,
    pub when: ChallengeWhen,
    pub difficulty: Difficulty,
    pub path: String,
    /// How long a visitor that passed is not asked again.
    pub valid_seconds: u32,
    pub captcha: Option<CaptchaConfig>,
}

impl Default for ChallengeConfig {
    fn default() -> Self {
        Self {
            mode: ModeName::Detect,
            when: ChallengeWhen::default(),
            difficulty: Difficulty::default(),
            path: "/*".into(),
            valid_seconds: 3600,
            captcha: None,
        }
    }
}

/// Recognises visitors by the answers they get (AB-05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct BehaviorConfig {
    pub mode: ModeName,
    /// Answers with 404 that one address may cause in `seconds`. 0 does not count them.
    pub not_found: u32,
    /// Other answers from 400 up. 0 does not count them.
    pub errors: u32,
    pub seconds: u32,
    /// How long the address is held to `action` after that.
    pub block_seconds: u32,
    pub action: BotAction,
}

impl Default for BehaviorConfig {
    fn default() -> Self {
        Self {
            mode: ModeName::Detect,
            not_found: 30,
            errors: 50,
            seconds: 60,
            block_seconds: 600,
            action: BotAction::Block,
        }
    }
}

/// Admits a limited number of visitors and lets the others wait (AB-06).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct WaitingRoomConfig {
    pub max_visitors: u32,
    /// A visitor that sends nothing for this long gives up their place.
    pub session_seconds: u32,
}

impl Default for WaitingRoomConfig {
    fn default() -> Self {
        Self {
            max_visitors: 500,
            session_seconds: 600,
        }
    }
}

/// Every protected request needs a token that works once (AB-10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct AntiReplayConfig {
    pub mode: ModeName,
    pub path: String,
    pub methods: Vec<String>,
    pub valid_seconds: u32,
}

impl Default for AntiReplayConfig {
    fn default() -> Self {
        Self {
            mode: ModeName::Detect,
            path: "/*".into(),
            methods: vec!["POST".into()],
            valid_seconds: 300,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum GateKind {
    #[default]
    Password,
    Oidc,
    Ldap,
}

/// Asks visitors who they are before they reach the application (AB-07, AB-08).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct GateConfig {
    pub kind: GateKind,
    pub path: String,
    pub session_seconds: u32,
    /// Argon2id hash of the shared password.
    pub password_hash: Option<String>,
    pub issuer: Option<String>,
    pub client_id: Option<String>,
    /// Holds the client secret of OIDC.
    #[schema(value_type = Option<String>)]
    pub secret_file: Option<PathBuf>,
    /// Who may pass with OIDC. Both empty admits everyone the provider knows.
    pub emails: Vec<String>,
    pub email_domains: Vec<String>,
    /// `ldaps://host:port`, or `ldap://` for a server on this computer.
    pub ldap_url: Option<String>,
    /// The name to log in with, where `{username}` is replaced.
    pub bind_dn: Option<String>,
}

impl Default for GateConfig {
    fn default() -> Self {
        Self {
            kind: GateKind::default(),
            path: "/*".into(),
            session_seconds: 8 * 3600,
            password_hash: None,
            issuer: None,
            client_id: None,
            secret_file: None,
            emails: Vec::new(),
            email_domains: Vec::new(),
            ldap_url: None,
            bind_dn: None,
        }
    }
}

/// Sends pages in a different form on every visit, which hampers tools that read them (AB-09).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct DynamicConfig {
    pub path: String,
    pub html: bool,
    /// Scripts that are not modules.
    pub js: bool,
}

impl Default for DynamicConfig {
    fn default() -> Self {
        Self {
            path: "/*".into(),
            html: true,
            js: false,
        }
    }
}

/// Whether a path is written the way rate limits and these sections expect it.
pub(crate) fn path_is_valid(path: &str) -> bool {
    let fixed = path.strip_suffix('*').unwrap_or(path);
    path.starts_with('/') && !fixed.contains(['*', '?', '%'])
}

pub(crate) fn validate(app: &AppConfig, problems: &mut Vec<String>) {
    let day = 1..=86_400;
    let month = 1..=30 * 86_400;
    let mut check = |ok: bool, text: &str| {
        if !ok {
            problems.push(text.into());
        }
    };
    let paths = [
        app.challenge.as_ref().map(|item| &item.path),
        app.anti_replay.as_ref().map(|item| &item.path),
        app.gate.as_ref().map(|item| &item.path),
        app.dynamic.as_ref().map(|item| &item.path),
    ];
    for path in paths.into_iter().flatten() {
        check(
            path_is_valid(path),
            "bot and gate paths start with /, * is only allowed at the end",
        );
    }

    if let Some(challenge) = &app.challenge {
        check(
            month.contains(&challenge.valid_seconds),
            "challenge.valid_seconds is 1 to 2592000",
        );
        if let Some(captcha) = &challenge.captcha {
            check(!captcha.site_key.is_empty(), "captcha.site_key is required");
            let plain = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_';
            check(
                captcha.site_key.bytes().all(plain),
                "captcha.site_key contains unknown characters",
            );
            check(
                captcha.secret_file.is_some(),
                "captcha.secret_file is required",
            );
        }
    }
    if let Some(behavior) = &app.behavior {
        check(
            behavior.not_found > 0 || behavior.errors > 0,
            "behavior: set not_found or errors",
        );
        check(
            day.contains(&behavior.seconds) && day.contains(&behavior.block_seconds),
            "behavior.seconds and block_seconds are 1 to 86400",
        );
    }
    if let Some(room) = &app.waiting_room {
        check(
            (1..=100_000).contains(&room.max_visitors),
            "waiting_room.max_visitors is 1 to 100000",
        );
        check(
            day.contains(&room.session_seconds),
            "waiting_room.session_seconds is 1 to 86400",
        );
    }
    if let Some(replay) = &app.anti_replay {
        check(
            day.contains(&replay.valid_seconds),
            "anti_replay.valid_seconds is 1 to 86400",
        );
        let upper = |method: &String| {
            !method.is_empty() && method.bytes().all(|byte| byte.is_ascii_uppercase())
        };
        check(
            replay.methods.iter().all(upper),
            "anti_replay.methods must be upper case",
        );
    }
    if let Some(gate) = &app.gate {
        check(
            month.contains(&gate.session_seconds),
            "gate.session_seconds is 1 to 2592000",
        );
        let filled = |value: &Option<String>| value.as_ref().is_some_and(|text| !text.is_empty());
        match gate.kind {
            GateKind::Password => check(
                gate.password_hash
                    .as_ref()
                    .is_some_and(|hash| hash.starts_with("$argon2")),
                "a password gate needs an Argon2 password_hash (set the password in the panel or TUI)",
            ),
            GateKind::Oidc => {
                let secure = gate.issuer.as_deref().is_some_and(secure_or_local);
                check(secure, "gate.issuer must be https://");
                check(filled(&gate.client_id), "gate.client_id is required");
                check(gate.secret_file.is_some(), "gate.secret_file is required");
            }
            GateKind::Ldap => {
                let url = gate.ldap_url.as_deref().unwrap_or_default();
                let local = ["ldap://127.0.0.1", "ldap://localhost", "ldap://[::1]"];
                check(
                    url.starts_with("ldaps://") || local.iter().any(|start| url.starts_with(start)),
                    "gate.ldap_url must be ldaps://, or ldap:// to this server itself",
                );
                check(
                    gate.bind_dn
                        .as_ref()
                        .is_some_and(|name| name.contains("{username}")),
                    "gate.bind_dn must contain {username}",
                );
            }
        }
    }
}

fn secure_or_local(url: &str) -> bool {
    let local = ["http://127.0.0.1", "http://localhost", "http://[::1]"];
    url.starts_with("https://") || local.iter().any(|start| url.starts_with(start))
}

/// What protects less after a change.
pub(crate) fn loosened(old: &AppConfig, new: &AppConfig, found: &mut Vec<String>) {
    let enforced = |mode: ModeName| mode == ModeName::Block;
    if let Some(before) = old.challenge.as_ref().filter(|item| enforced(item.mode)) {
        let kept = new.challenge.as_ref().is_some_and(|now| {
            enforced(now.mode)
                && now.path == before.path
                && now.difficulty >= before.difficulty
                && now.valid_seconds <= before.valid_seconds
                && (now.when == before.when || now.when == ChallengeWhen::Always)
        });
        if !kept {
            found.push("anti-bot challenge was loosened".into());
        }
    }
    if let Some(before) = old.behavior.as_ref().filter(|item| enforced(item.mode)) {
        let stricter = |now: u32, then: u32| then == 0 || (now > 0 && now <= then);
        let kept = new.behavior.as_ref().is_some_and(|now| {
            enforced(now.mode)
                && stricter(now.not_found, before.not_found)
                && stricter(now.errors, before.errors)
                && now.seconds >= before.seconds
                && now.block_seconds >= before.block_seconds
                && (now.action == before.action || now.action == BotAction::Block)
        });
        if !kept {
            found.push("behavior detection was loosened".into());
        }
    }
    if let Some(before) = old.anti_replay.as_ref().filter(|item| enforced(item.mode)) {
        let kept = new.anti_replay.as_ref().is_some_and(|now| {
            enforced(now.mode)
                && now.path == before.path
                && before.methods.iter().all(|item| now.methods.contains(item))
                && now.valid_seconds <= before.valid_seconds
        });
        if !kept {
            found.push("anti-replay was loosened".into());
        }
    }
    if let Some(before) = &old.gate {
        let limited = !before.emails.is_empty() || !before.email_domains.is_empty();
        let kept = new.gate.as_ref().is_some_and(|now| {
            let open = now.emails.is_empty() && now.email_domains.is_empty();
            let added = now.emails.iter().any(|item| !before.emails.contains(item))
                || now
                    .email_domains
                    .iter()
                    .any(|item| !before.email_domains.contains(item));
            now.kind == before.kind && now.path == before.path && !(limited && (open || added))
        });
        if !kept {
            found.push("access gate was loosened".into());
        }
    }
}
