// SPDX-License-Identifier: AGPL-3.0-only
//! Settings of the AI Advisor (EZ-13). The API key goes to a file of its own, and is never sent
//! back or logged.

use rakitra_client::{AdvisorChange, Plan};
use rakitra_rules::{AdvisorConfig, AdvisorProvider, ChatConfig, edit_advisor};

use super::certificates::Saved;
use super::{Manager, Outcome, Refusal, Target, running};
use crate::advisor::{check_key, project_of, read_key};

/// Settings with everything filled in, and a key that is not saved yet.
struct Wanted {
    settings: AdvisorConfig,
    key: Option<String>,
}

fn trimmed(text: Option<&String>) -> Option<String> {
    let text = text?.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

fn wanted(old: &AdvisorConfig, change: &AdvisorChange) -> Outcome<Wanted> {
    let given = trimmed(change.key.as_ref());
    let key = given
        .map(|text| check_key(change.provider, &text))
        .transpose()
        .map_err(|problem| Refusal::Invalid(format!("the API key: {problem}")))?;
    // Otherwise one company would get the key of another.
    let kept = old.provider == Some(change.provider);
    if key.is_none() && !kept && (change.enabled || old.api_key_file.is_some()) {
        return Err(Refusal::Invalid(format!(
            "enter an API key of {}",
            change.provider.name()
        )));
    }
    if key.is_none() && old.api_key_file.is_none() && change.enabled {
        return Err(Refusal::Invalid("enter an API key".into()));
    }
    let google = change.provider == AdvisorProvider::GoogleVertex;
    let project = trimmed(change.project.as_ref())
        .or_else(|| key.as_deref().and_then(project_of))
        .or_else(|| old.project.clone().filter(|_| kept));
    let settings = AdvisorConfig {
        enabled: change.enabled,
        provider: Some(change.provider),
        model: change.model.trim().into(),
        api_key_file: old.api_key_file.clone().filter(|_| kept),
        project: project.filter(|_| google),
        region: trimmed(change.region.as_ref()).filter(|_| google),
        questions_per_day: change.questions_per_day,
        viewers_may_ask: change.viewers_may_ask,
        send_marked_values: change.send_marked_values,
        chat: change.chat.as_ref().map_or_else(
            || old.chat.clone(),
            |chat| ChatConfig {
                mode: chat.mode,
                messages_per_day: chat.messages_per_day,
                messages_per_person: chat.messages_per_person,
                keep_days: chat.keep_days,
            },
        ),
    };
    Ok(Wanted { settings, key })
}

/// A key that cannot be used. The protection does not depend on it.
pub(super) async fn warning(config: &AdvisorConfig) -> Option<String> {
    let (Some(provider), Some(file)) = (config.provider, &config.api_key_file) else {
        return None;
    };
    let read = read_key(provider, file).await;
    read.err().filter(|_| config.enabled)
}

impl Manager {
    pub(crate) async fn set_advisor(&self, change: &AdvisorChange, actor: &str) -> Outcome<Plan> {
        let mut active = self.active.lock().await;
        let store = self.store()?;
        let Wanted { mut settings, key } = wanted(&active.config.advisor, change)?;
        let mut saved = Saved::default();
        if let Some(key) = key {
            let path = self.secret_path("advisor")?;
            if !change.dry_run {
                saved.add(&path, key.as_bytes())?;
            }
            settings.api_key_file = Some(path);
        }
        let yaml = edit_advisor(&active.yaml, &settings)?;
        let all = store.exceptions().await?;
        let target = Target {
            yaml: &yaml,
            exceptions: running(&all),
            note: match (active.config.advisor.enabled, settings.enabled) {
                (false, true) => "turned the AI Advisor on",
                (true, false) => "turned the AI Advisor off",
                _ if !active.config.advisor.chats() && settings.chats() => "turned the AI chat on",
                _ if active.config.advisor.chats() && !settings.chats() => "turned the AI chat off",
                _ => "changed the AI Advisor",
            },
            actor,
        };
        let (dry_run, accepted) = (change.dry_run, change.accept_loosening);
        let plan = self
            .change(&mut active, store, all, target, dry_run, accepted)
            .await?;
        if plan.applied {
            saved.keep();
        }
        Ok(plan)
    }

    /// What a test uses: the settings that were entered, with the stored key when none was.
    pub(crate) async fn advisor_to_test(
        &self,
        change: &AdvisorChange,
    ) -> Outcome<(AdvisorConfig, String)> {
        let (yaml, old) = {
            let active = self.active.lock().await;
            (active.yaml.clone(), active.config.advisor.clone())
        };
        let change = AdvisorChange {
            enabled: true,
            ..change.clone()
        };
        let Wanted { mut settings, key } = wanted(&old, &change)?;
        let key = match (key, &settings.api_key_file) {
            (Some(key), _) => {
                // Only for the check of the settings. Nothing is written.
                settings.api_key_file = Some(self.secret_path("advisor")?);
                key
            }
            (None, Some(file)) => read_key(change.provider, file)
                .await
                .map_err(Refusal::Unavailable)?,
            (None, None) => return Err(Refusal::Invalid("enter an API key".into())),
        };
        edit_advisor(&yaml, &settings)?;
        Ok((settings, key))
    }
}

#[cfg(test)]
impl Manager {
    pub(crate) fn secrets_for_tests(&self) -> std::path::PathBuf {
        self.data_folder("secrets").unwrap()
    }
}
