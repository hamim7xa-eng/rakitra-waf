// SPDX-License-Identifier: AGPL-3.0-only
//! Changes single applications. Each change is a new version of the configuration, like the ones
//! people make in the file.

use std::collections::HashMap;
use std::path::PathBuf;

use rakitra_client::{
    AcmeConsent, App, AppChange, AppDetail, AppRemoval, AppRule, AppSecrets, Done, Lock,
    ModeChange, Plan,
};
use rakitra_rules::{AcmeConfig, AppConfig, Config, ModeName, edit_acme, edit_app, edit_rule};
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::certificates::Saved;
use super::{Active, Manager, Outcome, Refusal, Target, date, running};
use crate::secrets;
use crate::store::{Audit, DAY, HOUR, Pause, Store, now};

/// Longest time that protection can be off before it comes back.
const MAX_PAUSE_HOURS: u32 = 30 * 24;
/// Seconds over which the rate of requests is averaged.
const RATE_SECONDS: i64 = 10;

impl Manager {
    /// The running applications, and until when their protection is off.
    pub async fn apps_with_pauses(&self) -> Vec<App> {
        let mut apps = self.apps();
        let second = now() / 1000;
        for app in &mut apps {
            let pulses = self
                .recorder
                .pulses(second - RATE_SECONDS, second, |name| name == app.name);
            let requests: u64 = pulses.iter().map(|pulse| pulse.requests).sum();
            #[allow(clippy::cast_precision_loss)]
            let average = requests as f64 / RATE_SECONDS as f64;
            app.requests_per_second = average;
        }
        let blocked = match self.store() {
            Ok(store) => store.blocked_since(now() - DAY).await.unwrap_or_default(),
            Err(_) => HashMap::new(),
        };
        for app in &mut apps {
            app.blocked = blocked.get(&app.name).copied().unwrap_or(0);
        }
        // Also without a database, the applications are worth showing.
        let pauses = match self.store() {
            Ok(store) => store.pauses().await.unwrap_or_default(),
            Err(_) => Vec::new(),
        };
        for app in apps.iter_mut().filter(|app| app.mode == "off") {
            let pause = pauses.iter().find(|pause| pause.app == app.name);
            app.paused_until = pause.map(|pause| pause.until);
        }
        apps
    }

    pub async fn app(&self, name: &str) -> Outcome<AppDetail> {
        let active = self.active.lock().await;
        let settings = find(&active.config, name)?.clone();
        let rules = active
            .config
            .rules
            .iter()
            .filter(|rule| rule.apps.is_empty() || rule.apps.iter().any(|app| app == name))
            .map(|rule| AppRule {
                id: rule.id.clone(),
                name: rule.name.clone(),
                mode: rule.mode.to_string(),
            })
            .collect();
        Ok(AppDetail {
            revision: revision(&settings),
            settings,
            rules,
        })
    }

    pub async fn add_app(&self, change: &AppChange, actor: &str) -> Outcome<Plan> {
        let new = settings(&change.settings)?;
        let mut active = self.active.lock().await;
        if find(&active.config, &new.name).is_ok() {
            return Err(Refusal::Invalid(format!(
                "application \"{}\" already exists",
                new.name
            )));
        }
        if new.mode == ModeName::Off {
            return Err(Refusal::Invalid(
                "a new application starts in detect or block mode".into(),
            ));
        }
        let note = format!("added application {}", new.name);
        self.change_app(&mut active, new, &note, actor, change)
            .await
    }

    pub async fn set_app(&self, name: &str, change: &AppChange, actor: &str) -> Outcome<Plan> {
        let new = settings(&change.settings)?;
        let mut active = self.active.lock().await;
        let old = find(&active.config, name)?;
        if new.name != name {
            return Err(Refusal::Invalid(
                "an application's name cannot be changed, because events and exceptions refer to it".into(),
            ));
        }
        let known = change.revision.as_ref();
        if known.is_some_and(|known| *known != revision(old)) {
            return Err(Refusal::Invalid(format!(
                "someone else changed the settings of {name}. Reload, then make your change again"
            )));
        }
        if new.mode == ModeName::Off && old.mode != ModeName::Off {
            return Err(Refusal::Invalid(
                "turning protection off needs a reason and a time limit. Use the mode setting"
                    .into(),
            ));
        }
        let note = format!("changed application {name}");
        self.change_app(&mut active, new, &note, actor, change)
            .await
    }

    pub async fn remove_app(&self, name: &str, removal: &AppRemoval, actor: &str) -> Outcome<Plan> {
        let mut active = self.active.lock().await;
        let old = find(&active.config, name)?;
        // The rules of only this application, like those of its profile, go away with it.
        let (own, shared): (Vec<_>, Vec<_>) = active
            .config
            .rules
            .iter()
            .filter(|rule| rule.apps.iter().any(|app| app == name))
            .partition(|rule| rule.apps.iter().all(|app| app == name));
        if !shared.is_empty() {
            let rules: Vec<_> = shared.iter().map(|rule| rule.id.as_str()).collect();
            return Err(Refusal::Invalid(format!(
                "application {name} is still named in rules {}. Change those rules first",
                rules.join(", ")
            )));
        }
        let mut yaml = active.yaml.clone();
        if !own.is_empty() && !old.endpoints.is_empty() {
            // They may mention the rules.
            let mut bare = old.clone();
            bare.endpoints.clear();
            yaml = edit_app(&yaml, name, Some(&bare))?;
        }
        for rule in own {
            yaml = edit_rule(&yaml, &rule.id, None)?;
        }
        let yaml = edit_app(&yaml, name, None)?;
        let note = format!("deleted application {name}");
        let change = AppChange {
            dry_run: removal.dry_run,
            accept_loosening: removal.accept_loosening,
            ..AppChange::default()
        };
        self.commit_app(&mut active, &yaml, &note, actor, &change)
            .await
    }

    async fn change_app(
        &self,
        active: &mut Active,
        new: AppConfig,
        summary: &str,
        actor: &str,
        change: &AppChange,
    ) -> Outcome<Plan> {
        let mut new = new;
        let upload = change.certificate.as_ref();
        let certificate = upload.map(|upload| self.use_certificate(&mut new, upload));
        let certificate = certificate.transpose()?;
        let logo = change.logo.as_deref();
        let logo = logo.map(|logo| self.use_logo(&mut new, logo)).transpose()?;
        let secrets = self.use_secrets(&mut new, &change.secrets).await?;

        let mut yaml = active.yaml.clone();
        if let Some(consent) = &change.acme
            && active.config.acme.is_none()
        {
            yaml = edit_acme(&yaml, &self.acme(consent)?)?;
        }
        yaml = edit_app(&yaml, &new.name, Some(&new))?;
        let rules = change.profile.map(|profile| profile.rules(&new.name));
        for rule in rules.iter().flatten() {
            if active.config.rules.iter().any(|item| item.id == rule.id) {
                return Err(Refusal::Invalid(format!(
                    "rule \"{}\" already exists. Delete it first, or use another application name",
                    rule.id
                )));
            }
            yaml = edit_rule(&yaml, &rule.id, Some(rule))?;
        }

        let mut saved = Saved::default();
        if !change.dry_run {
            if let Some(certificate) = &certificate {
                certificate.save(&mut saved)?;
            }
            if let Some((path, logo)) = &logo {
                saved.add(path, &logo.bytes)?;
            }
            for (path, secret) in &secrets {
                saved.add(path, secret.as_bytes())?;
            }
        }
        let mut plan = self
            .commit_app(active, &yaml, summary, actor, change)
            .await?;
        saved.keep();
        if change.dry_run {
            plan.warnings
                .extend(certificate.into_iter().flat_map(|item| item.warnings));
        }
        Ok(plan)
    }

    /// Puts the hash of a new password in the settings, and new secrets in files of their own.
    /// Returns the files that still have to be written.
    async fn use_secrets(
        &self,
        app: &mut AppConfig,
        secrets: &AppSecrets,
    ) -> Outcome<Vec<(PathBuf, String)>> {
        let given = |text: &Option<String>| text.clone().filter(|text| !text.is_empty());
        let missing =
            |what: &str| Refusal::Invalid(format!("{what} was given without its setting"));
        let mut files = Vec::new();
        if let Some(password) = given(&secrets.gate_password) {
            let gate = app
                .gate
                .as_mut()
                .ok_or_else(|| missing("the gate password"))?;
            if password.chars().count() < 8 || password.len() > 256 {
                return Err(Refusal::Invalid(
                    "the gate password must be 8 to 256 characters".into(),
                ));
            }
            gate.password_hash = Some(crate::accounts::hash_password(password).await?);
        }
        let mut store = |name: String, text: &str, what: &str| {
            let secret = secrets::check(text)
                .map_err(|problem| Refusal::Invalid(format!("{what} {problem}")))?;
            let path = self.secret_path(&name)?;
            files.push((path.clone(), secret));
            Ok::<_, Refusal>(path)
        };
        if let Some(text) = given(&secrets.gate_secret) {
            let name = format!("{}-gate", app.name);
            let path = store(name, &text, "client secret")?;
            let gate = app.gate.as_mut().ok_or_else(|| missing("client secret"))?;
            gate.secret_file = Some(path);
        }
        if let Some(text) = given(&secrets.captcha_secret) {
            let name = format!("{}-captcha", app.name);
            let path = store(name, &text, "secret CAPTCHA")?;
            let captcha = app
                .challenge
                .as_mut()
                .and_then(|challenge| challenge.captcha.as_mut())
                .ok_or_else(|| missing("secret CAPTCHA"))?;
            captcha.secret_file = Some(path);
        }
        Ok(files)
    }

    /// Who is locked out of an application after failed logins.
    pub fn locks(&self, app: &str) -> Vec<Lock> {
        let mut locks: Vec<Lock> = self
            .plane
            .locks()
            .into_iter()
            .filter_map(|lock| {
                let mut parts = lock.label.split('\t');
                (parts.next()? == app).then_some(())?;
                Some(Lock {
                    id: lock.id.to_string(),
                    rule: parts.next()?.into(),
                    address: parts.next()?.into(),
                    account: parts.next()?.into(),
                    seconds_left: lock.seconds_left,
                })
            })
            .collect();
        locks.sort_by(|a, b| (&a.rule, &a.address).cmp(&(&b.rule, &b.address)));
        locks
    }

    pub fn unlock(&self, app: &str, id: &str) -> Outcome<Done> {
        let gone = || Refusal::NotFound("that lock no longer exists".into());
        // Only the locks of this application, so that the path says what was opened.
        let found = self.locks(app).into_iter().any(|lock| lock.id == id);
        let number = id.parse().ok().filter(|_| found).ok_or_else(gone)?;
        let message = "The lock was released.".to_owned();
        let done = self.plane.unlock(number).then_some(Done { message });
        done.ok_or_else(gone)
    }

    /// Settings for automatic certificates. Everything else keeps its default.
    pub(super) fn acme(&self, consent: &AcmeConsent) -> Outcome<AcmeConfig> {
        let email = consent.email.trim();
        if !email.is_empty() && !email.contains('@') {
            return Err(Refusal::Invalid("invalid email address".into()));
        }
        Ok(AcmeConfig {
            accept_terms: consent.accept_terms,
            email: (!email.is_empty()).then(|| email.into()),
            storage: self.data_folder("acme")?,
            ..AcmeConfig::default()
        })
    }

    async fn commit_app(
        &self,
        active: &mut Active,
        yaml: &str,
        summary: &str,
        actor: &str,
        change: &AppChange,
    ) -> Outcome<Plan> {
        let store = self.store()?;
        let all = store.exceptions().await?;
        let note = match change.note.trim() {
            "" => summary.to_owned(),
            note => format!("{summary}: {note}"),
        };
        let target = Target {
            yaml,
            exceptions: running(&all),
            note: &note,
            actor,
        };
        self.change(
            active,
            store,
            all,
            target,
            change.dry_run,
            change.accept_loosening,
        )
        .await
    }

    /// Changes whether an application blocks. Without protection only for a while (W06).
    pub async fn set_mode(&self, name: &str, change: &ModeChange, actor: &str) -> Outcome<Plan> {
        let mode = Value::from(change.mode.as_str());
        let mode: ModeName = serde_json::from_value(mode)
            .map_err(|_| Refusal::Invalid("mode must be block, detect, or off".into()))?;
        let mut active = self.active.lock().await;
        let store = self.store()?;
        let old = find(&active.config, name)?;
        let before = old.mode;
        let mut new = old.clone();
        new.mode = mode;

        let earlier = store.pauses().await?;
        let earlier = earlier.into_iter().find(|pause| pause.app == name);
        let pause = if mode == ModeName::Off {
            if change.reason.trim().is_empty() {
                return Err(Refusal::Invalid(
                    "give a reason for turning protection off".into(),
                ));
            }
            let hours = change
                .hours
                .filter(|hours| (1..=MAX_PAUSE_HOURS).contains(hours));
            let hours = hours.ok_or_else(|| {
                Refusal::Invalid(format!(
                    "protection can only be turned off temporarily, from 1 hour to {} days",
                    MAX_PAUSE_HOURS / 24
                ))
            })?;
            let back = match &earlier {
                Some(pause) if before == ModeName::Off => pause.mode.clone(),
                _ => before.max(ModeName::Detect).to_string(),
            };
            Some(Pause {
                app: name.into(),
                mode: back,
                until: now() + i64::from(hours) * HOUR,
            })
        } else {
            None
        };
        let summary = match &pause {
            Some(pause) => format!(
                "mode of {name} {before} becomes off until {}",
                date(pause.until)
            ),
            None => format!("mode of {name} {before} becomes {mode}"),
        };
        let steps = AppChange {
            note: change.reason.clone(),
            dry_run: change.dry_run,
            accept_loosening: change.accept_loosening,
            ..AppChange::default()
        };
        if !change.dry_run {
            // First, so that protection never stays off because the end was not stored.
            store.set_pause(name, pause.as_ref()).await?;
        }
        let outcome = self
            .change_app(&mut active, new, &summary, actor, &steps)
            .await;
        if outcome.is_err() && !change.dry_run {
            store.set_pause(name, earlier.as_ref()).await?;
        }
        let mut plan = outcome?;
        // Who may only change the mode does not have to see the rest of the file.
        if !plan.diff.is_empty() {
            plan.diff = format!("--- active\n+++ new\n-mode: {before}\n+mode: {mode}\n");
        }
        Ok(plan)
    }

    /// Turns protection on again where its time without is over.
    pub(super) async fn end_pauses(&self, store: &Store) {
        let pauses = match store.pauses().await {
            Ok(pauses) => pauses,
            Err(error) => return tracing::error!(%error, "paused applications are unknown"),
        };
        for pause in pauses.iter().filter(|pause| pause.until <= now()) {
            match self.end_pause(store, pause).await {
                Ok(true) => tracing::info!(app = pause.app, mode = pause.mode, "protected again"),
                Ok(false) => {}
                // It is tried again.
                Err(error) => {
                    tracing::error!(%error, app = pause.app, "still not protected");
                }
            }
        }
    }

    async fn end_pause(&self, store: &Store, pause: &Pause) -> Outcome<bool> {
        let name = &pause.app;
        let mut active = self.active.lock().await;
        // Another request may have changed it in the meantime.
        if !store.pauses().await?.contains(pause) {
            return Ok(false);
        }
        let paused = find(&active.config, name).is_ok_and(|app| app.mode == ModeName::Off);
        if paused {
            let mut new = find(&active.config, name)?.clone();
            new.mode = if pause.mode == "block" {
                ModeName::Block
            } else {
                ModeName::Detect
            };
            let note = format!("mode of {name} off becomes {}: time is up", new.mode);
            let plan = self
                .change_app(&mut active, new, &note, "system", &AppChange::default())
                .await?;
            let version = plan.version.unwrap_or_default();
            self.add_audit(&Audit {
                time: now(),
                actor: "system".into(),
                interface: "system".into(),
                action: "app.mode".into(),
                object: name.clone(),
                address: "local".into(),
                result: "ok".into(),
                detail: format!("version {version}, {note}"),
                ..Audit::default()
            })
            .await?;
        }
        store.set_pause(name, None).await?;
        Ok(paused)
    }
}

pub(super) fn find<'a>(config: &'a Config, name: &str) -> Outcome<&'a AppConfig> {
    let app = config.apps.iter().find(|app| app.name == name);
    app.ok_or_else(|| Refusal::NotFound(format!("there is no application \"{name}\"")))
}

pub(super) fn settings(value: &Value) -> Outcome<AppConfig> {
    serde_json::from_value(value.clone())
        .map_err(|error| Refusal::Invalid(format!("application settings: {error}")))
}

/// Changes whenever the settings do, so that nobody overwrites what they have not seen.
pub(super) fn revision(settings: &impl std::fmt::Debug) -> String {
    let hash = Sha256::digest(format!("{settings:?}"));
    hash.iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::json;

    use super::*;
    use crate::accounts::tests::Panel;

    #[tokio::test]
    async fn changes_do_not_overwrite_those_of_others() {
        let panel = Panel::start().await;
        let admin = panel.first_admin().await.cookie;
        let first = panel.get("/apps/shop", &admin).await.body;
        let mut change = json!({ "settings": first["settings"], "revision": first["revision"] });
        change["settings"]["threshold"] = 9.into();
        let refused = panel.post("/apps/shop", &admin, change.clone()).await;
        assert_eq!(refused.status, StatusCode::CONFLICT);
        change["settings"]["threshold"] = 4.into();
        let done = panel.post("/apps/shop", &admin, change.clone()).await;
        assert_eq!(done.body["applied"], true, "{}", done.body);

        // Based on what is no longer there.
        change["settings"]["threshold"] = 3.into();
        let refused = panel.post("/apps/shop", &admin, change).await;
        assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
        let now = panel.get("/apps/shop", &admin).await.body;
        assert_eq!(now["settings"]["threshold"], 4);
    }

    #[tokio::test]
    async fn a_new_application_can_be_changed_and_removed() {
        let panel = Panel::start().await;
        let admin = panel.first_admin().await.cookie;
        let new = json!({ "name": "api", "domains": ["api.test"],
            "upstreams": [{ "address": "127.0.0.1:3" }] });
        let added = panel
            .post("/apps", &admin, json!({ "settings": new }))
            .await;
        assert_eq!(added.body["applied"], true, "{}", added.body);
        let again = panel
            .post("/apps", &admin, json!({ "settings": new }))
            .await;
        assert_eq!(again.status, StatusCode::UNPROCESSABLE_ENTITY);

        let mut wrong = new.clone();
        wrong["domain"] = "x".into();
        let answer = panel
            .post("/apps/api", &admin, json!({ "settings": wrong }))
            .await;
        let error = answer.body["error"].as_str().unwrap();
        assert!(error.contains("domain"), "{error}");

        let mut renamed = new.clone();
        renamed["name"] = "other".into();
        let answer = panel
            .post("/apps/api", &admin, json!({ "settings": renamed }))
            .await;
        assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY);

        let removed = panel.post("/apps/api/remove", &admin, json!({})).await;
        assert_eq!(removed.body["applied"], true, "{}", removed.body);
        assert_eq!(
            panel.get("/apps/api", &admin).await.status,
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn protection_comes_back_by_itself() {
        let panel = Panel::start().await;
        let admin = panel.first_admin().await;
        let operator = panel.invite(&admin, "o@shop.test", "operator").await.cookie;
        let block = json!({ "mode": "block" });
        panel.post("/apps/shop/mode", &operator, block).await;
        for incomplete in [
            json!({ "mode": "off", "hours": 1 }),
            json!({ "mode": "off", "reason": "test" }),
            json!({ "mode": "off", "reason": "test", "hours": 721 }),
            json!({ "mode": "disabled" }),
        ] {
            let answer = panel.post("/apps/shop/mode", &operator, incomplete).await;
            assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY);
        }

        let mut off = json!({ "mode": "off", "reason": "test", "hours": 1 });
        let answer = panel.post("/apps/shop/mode", &operator, off.clone()).await;
        assert_eq!(answer.status, StatusCode::CONFLICT);
        let store = panel.manager.store().unwrap();
        assert_eq!(store.pauses().await.unwrap(), []);
        off["accept_loosening"] = true.into();
        for _ in 0..2 {
            // The second time only the end changes, not what comes back.
            let answer = panel.post("/apps/shop/mode", &operator, off.clone()).await;
            assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        }
        let mode = async || panel.manager.app("shop").await.unwrap().settings.mode;
        panel.manager.end_pauses(store).await;
        assert_eq!(mode().await, ModeName::Off);

        let mut pause = store.pauses().await.unwrap().remove(0);
        assert_eq!(pause.mode, "block");
        pause.until = now();
        store.set_pause("shop", Some(&pause)).await.unwrap();
        panel.manager.end_pauses(store).await;
        assert_eq!(mode().await, ModeName::Block);
        assert_eq!(store.pauses().await.unwrap(), []);
        let audit = panel.post("/audit/search", &admin.cookie, json!({ "actor": "system" }));
        assert_eq!(audit.await.body[0]["action"], "app.mode");
    }
}
