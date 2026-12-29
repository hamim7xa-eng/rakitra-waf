// SPDX-License-Identifier: AGPL-3.0-only
//! Which language model explains things (EZ-13). There is no setting for an address, so that data
//! can only go to the company that is named here.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::Config;

/// Companies that offer their own models. Routers and resellers are left out on purpose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AdvisorProvider {
    Openai,
    Anthropic,
    GoogleVertex,
    Deepseek,
}

impl AdvisorProvider {
    pub const ALL: [Self; 4] = [
        Self::Openai,
        Self::Anthropic,
        Self::GoogleVertex,
        Self::Deepseek,
    ];

    /// As in the configuration.
    pub fn id(self) -> &'static str {
        match self {
            Self::Openai => "openai",
            Self::Anthropic => "anthropic",
            Self::GoogleVertex => "google_vertex",
            Self::Deepseek => "deepseek",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Openai => "OpenAI",
            Self::Anthropic => "Anthropic",
            Self::GoogleVertex => "Google Cloud",
            Self::Deepseek => "DeepSeek",
        }
    }
}

/// What the AI chat may do. It is a choice of its own, also when the Advisor is on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChatMode {
    #[default]
    Off,
    /// It answers questions, and only reads.
    Look,
}

impl ChatMode {
    pub const ALL: [Self; 2] = [Self::Off, Self::Look];

    pub fn id(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Look => "look",
        }
    }
}

/// Conversations in your own words. They use the company and the key of the Advisor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ChatConfig {
    pub mode: ChatMode,
    /// For the whole server.
    pub messages_per_day: u32,
    /// For one person or token.
    pub messages_per_person: u32,
    /// How long a conversation can be read. Never longer than events are kept.
    pub keep_days: u32,
}

impl Default for ChatConfig {
    fn default() -> Self {
        Self {
            mode: ChatMode::Off,
            messages_per_day: 200,
            messages_per_person: 50,
            keep_days: 30,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct AdvisorConfig {
    pub enabled: bool,
    pub provider: Option<AdvisorProvider>,
    pub model: String,
    /// File with the API key, or with the key of a service account for Google Cloud.
    pub api_key_file: Option<PathBuf>,
    /// Only for Google Cloud.
    pub project: Option<String>,
    pub region: Option<String>,
    /// For the whole server.
    pub questions_per_day: u32,
    pub viewers_may_ask: bool,
    /// Whether the value that a rule matched is sent, masked.
    pub send_marked_values: bool,
    pub chat: ChatConfig,
}

impl Default for AdvisorConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: None,
            model: String::new(),
            api_key_file: None,
            project: None,
            region: None,
            questions_per_day: 100,
            viewers_may_ask: false,
            send_marked_values: true,
            chat: ChatConfig::default(),
        }
    }
}

/// It becomes a part of an address.
fn is_model(text: &str) -> bool {
    let known = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_');
    (1..=100).contains(&text.len()) && text.bytes().all(known) && !text.contains("..")
}

fn is_project(text: &str) -> bool {
    let known = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
    (6..=30).contains(&text.len())
        && text.bytes().all(known)
        && text.starts_with(|c: char| c.is_ascii_lowercase())
        && !text.ends_with('-')
}

/// `global`, `us`, `eu`, or a name such as `europe-west4`. It becomes a part of the host name.
fn is_region(text: &str) -> bool {
    if ["global", "us", "eu"].contains(&text) {
        return true;
    }
    let name = text.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = text.len() - name.len();
    let parts: Vec<_> = name.split('-').collect();
    (1..=2).contains(&digits)
        && text.len() <= 40
        && (2..=3).contains(&parts.len())
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_lowercase()))
}

impl AdvisorConfig {
    /// Whether people can chat. Without the Advisor there is nobody to ask.
    pub fn chats(&self) -> bool {
        self.enabled && self.chat.mode != ChatMode::Off
    }

    pub(crate) fn problems(&self, problems: &mut Vec<String>) {
        let mut add = |text: &str| problems.push(format!("advisor.{text}"));
        if self.enabled {
            if self.provider.is_none() {
                add("provider is missing");
            }
            if self.model.is_empty() {
                add("model is missing");
            }
            if self.api_key_file.is_none() {
                add("api_key_file is missing");
            }
        }
        if !self.model.is_empty() && !is_model(&self.model) {
            add("model uses letters, digits, dots, hyphens, and underscores");
        }
        if !(1..=10_000).contains(&self.questions_per_day) {
            add("questions_per_day must be 1 to 10000");
        }
        if !(1..=10_000).contains(&self.chat.messages_per_day) {
            add("chat.messages_per_day must be 1 to 10000");
        }
        if !(1..=10_000).contains(&self.chat.messages_per_person) {
            add("chat.messages_per_person must be 1 to 10000");
        }
        if !(1..=365).contains(&self.chat.keep_days) {
            add("chat.keep_days must be 1 to 365");
        }
        if self.provider == Some(AdvisorProvider::GoogleVertex) {
            if self.enabled && (self.project.is_none() || self.region.is_none()) {
                add("project and region are needed for google_vertex");
            }
        } else if self.project.is_some() || self.region.is_some() {
            add("project and region are only for google_vertex");
        }
        if self
            .project
            .as_deref()
            .is_some_and(|text| !is_project(text))
        {
            add("project must be the ID of a Google Cloud project, such as my-project-123");
        }
        if self.region.as_deref().is_some_and(|text| !is_region(text)) {
            add("region must be global, us, eu, or a region such as europe-west4");
        }
    }
}

/// Data that goes to a company it did not go to before (BR-04). Someone has to agree.
pub(crate) fn loosened(old: &Config, new: &Config, found: &mut Vec<String>) {
    let (old, new) = (&old.advisor, &new.advisor);
    let Some(provider) = new.provider.filter(|_| new.enabled) else {
        return;
    };
    let name = provider.name();
    if !old.enabled || old.provider != Some(provider) {
        found.push(format!(
            "facts about requests, with sensitive data masked, are sent to {name}"
        ));
    } else if new.send_marked_values && !old.send_marked_values {
        found.push(format!(
            "the values that rules matched are sent to {name}, masked"
        ));
    }
    if new.chats() && (!old.chats() || old.provider != Some(provider)) {
        found.push(format!(
            "what people write in the AI chat, and what it looks at for them, is sent to {name}, \
             masked"
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit_advisor;

    fn yaml(advisor: &str) -> String {
        format!("version: 1\nproxy: {{listen: ['127.0.0.1:80']}}\n{advisor}")
    }

    fn parse(advisor: &str) -> Result<Config, String> {
        Config::parse(&yaml(advisor)).map_err(|error| error.to_string())
    }

    #[test]
    fn is_off_until_it_is_asked_for() {
        assert_eq!(parse("").unwrap().advisor, AdvisorConfig::default());
        assert!(!AdvisorConfig::default().enabled);
    }

    #[test]
    fn only_goes_to_known_companies() {
        for provider in AdvisorProvider::ALL {
            let place = match provider {
                AdvisorProvider::GoogleVertex => ", project: my-project-1, region: europe-west4",
                _ => "",
            };
            let text = format!(
                "advisor: {{enabled: true, provider: {}, model: a-1.2, api_key_file: /k{place}}}",
                provider.id()
            );
            assert_eq!(parse(&text).unwrap().advisor.provider, Some(provider));
        }
        for (text, problem) in [
            ("{provider: openrouter}", "openrouter"),
            ("{url: 'https://example.com'}", "url"),
            ("{base_url: 'https://example.com'}", "base_url"),
            ("{enabled: true}", "provider is missing"),
            (
                "{enabled: true, provider: openai, model: a}",
                "api_key_file",
            ),
            (
                "{enabled: true, provider: google_vertex, model: a, api_key_file: /k}",
                "project",
            ),
            (
                "{provider: openai, project: my-project-1}",
                "only for google_vertex",
            ),
            ("{model: 'a/../b'}", "model uses"),
            ("{model: 'a..b'}", "model uses"),
            ("{model: 'a?b'}", "model uses"),
            ("{questions_per_day: 0}", "1 to 10000"),
        ] {
            let error = parse(&format!("advisor: {text}")).unwrap_err();
            assert!(error.contains(problem), "{text}: {error}");
        }
    }

    #[test]
    fn the_chat_has_limits_that_make_sense() {
        let base = "advisor: {enabled: true, provider: openai, model: a, api_key_file: k, chat: {mode: look";
        assert!(parse(&format!("{base}}}}}")).unwrap().advisor.chats());
        for (field, most) in [
            ("messages_per_day", 10_000),
            ("messages_per_person", 10_000),
            ("keep_days", 365),
        ] {
            assert!(parse(&format!("{base}, {field}: {most}}}}}")).is_ok());
            for wrong in [0, most + 1] {
                let error = parse(&format!("{base}, {field}: {wrong}}}}}")).unwrap_err();
                assert!(error.contains(&format!("advisor.chat.{field}")), "{error}");
            }
        }
        // Without the Advisor there is nobody to ask.
        let off = parse("advisor: {chat: {mode: look}}").unwrap();
        assert!(!off.advisor.chats());
        assert!(parse("advisor: {chat: {mode: act}}").is_err());
    }

    #[test]
    fn a_region_or_project_cannot_become_another_address() {
        for region in [
            "global",
            "eu",
            "us-central1",
            "northamerica-northeast1",
            "asia-southeast2",
        ] {
            assert!(is_region(region), "{region}");
        }
        for region in [
            "",
            "evil.test",
            "a.evil.test/",
            "us-central1.evil",
            "evil.test#1",
            "us_central1",
            "US-central1",
            "us-central",
            "us--central1",
            "-central1",
            "us-central123",
            "@evil-a1",
            "global1",
            "1",
        ] {
            assert!(!is_region(region), "{region}");
        }
        assert!(is_project("my-project-123"));
        for project in [
            "",
            "short",
            "My-project",
            "a/../../b",
            "my-project-",
            "1my-project",
        ] {
            assert!(!is_project(project), "{project}");
        }
    }

    #[test]
    fn someone_agrees_before_data_goes_to_a_company() {
        let with = |provider: &str, more: &str| {
            parse(&format!(
                "advisor: {{enabled: true, provider: {provider}, model: a, api_key_file: /k{more}}}"
            ))
            .unwrap()
        };
        let off = parse("").unwrap();
        let openai = with("openai", "");
        let hidden = with("openai", ", send_marked_values: false");
        assert!(crate::loosened(&off, &openai)[0].ends_with("sent to OpenAI"));
        assert!(crate::loosened(&openai, &with("deepseek", ""))[0].ends_with("sent to DeepSeek"));
        assert!(crate::loosened(&hidden, &openai)[0].contains("values that rules matched"));
        assert!(crate::loosened(&openai, &hidden).is_empty());
        let chat = with("openai", ", chat: {mode: look}");
        assert!(crate::loosened(&openai, &chat)[0].contains("AI chat"));
        assert_eq!(crate::loosened(&off, &chat).len(), 2);
        assert!(crate::loosened(&chat, &openai).is_empty());
        assert!(crate::loosened(&chat, &chat).is_empty());
        assert!(crate::loosened(&openai, &off).is_empty());
        assert!(crate::loosened(&openai, &openai).is_empty());
    }

    #[test]
    fn is_added_changed_and_removed() {
        let start = yaml("# mine\nadmin: {web_ui: true}\n");
        let on = AdvisorConfig {
            enabled: true,
            provider: Some(AdvisorProvider::Deepseek),
            model: "deepseek-flash".into(),
            api_key_file: Some("/k".into()),
            chat: ChatConfig {
                mode: ChatMode::Look,
                keep_days: 7,
                ..ChatConfig::default()
            },
            ..AdvisorConfig::default()
        };
        let text = edit_advisor(&start, &on).unwrap();
        assert!(
            text.contains("# mine") && text.contains("provider: deepseek"),
            "{text}"
        );
        assert_eq!(Config::parse(&text).unwrap().advisor, on);
        let off = edit_advisor(&text, &AdvisorConfig::default()).unwrap();
        assert_eq!(
            Config::parse(&off).unwrap().advisor,
            AdvisorConfig::default()
        );
        assert!(off.contains("# mine"));
    }
}
