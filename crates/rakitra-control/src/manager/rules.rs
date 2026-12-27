// SPDX-License-Identifier: AGPL-3.0-only
//! Changes single rules (W18, W19). Like applications, they are in the configuration file.

use rakitra_client::{
    AppRemoval, Comparison, Plan, RuleChange, RuleDetail, RuleSummary, RuleText, RuleTextRequest,
    RuleTrial, RuleTrialRequest,
};
use rakitra_engine::{Client, Request};
use rakitra_rules::{Config, ModeName, RuleAction, RuleConfig, edit_rule, rule_text};
use serde_json::Value;

use super::apps::revision;
use super::{Active, Manager, Outcome, RECENT, Refusal, Target, running};
use crate::store::now;

impl Manager {
    /// The rules that count for some applications, or all rules when the list is empty.
    pub async fn rules(&self, apps: &[String]) -> Outcome<Vec<RuleSummary>> {
        let config = self.active.lock().await.config.clone();
        let hits = match self.store() {
            Ok(store) => Some(store.hits_by_rule(apps, now() - RECENT).await?),
            Err(_) => None,
        };
        let counts = |rule: &RuleConfig| {
            apps.is_empty()
                || rule.apps.is_empty()
                || rule.apps.iter().any(|app| apps.contains(app))
        };
        let rules = config.rules.iter().filter(|rule| counts(rule));
        Ok(rules
            .map(|rule| RuleSummary {
                id: rule.id.clone(),
                name: rule.name.clone(),
                detector: rule.detector,
                mode: rule.mode,
                action: rule.action,
                score: rule.score,
                apps: rule.apps.clone(),
                note: rule.note.clone(),
                expires: rule.expires.map(|day| day.to_string()),
                ended: rule.expires.is_some_and(|day| day.is_over()),
                hits: hits
                    .as_ref()
                    .map(|hits| hits.get(&rule.id).copied().unwrap_or(0)),
            })
            .collect())
    }

    pub async fn rule(&self, id: &str) -> Outcome<RuleDetail> {
        let active = self.active.lock().await;
        let settings = find(&active.config, id)?.clone();
        Ok(RuleDetail {
            revision: revision(&settings),
            yaml: rule_text(&settings)?,
            settings,
        })
    }

    pub async fn add_rule(&self, change: &RuleChange, actor: &str) -> Outcome<Plan> {
        let new = settings(&change.settings)?;
        let mut active = self.active.lock().await;
        if find(&active.config, &new.id).is_ok() {
            return Err(Refusal::Invalid(format!(
                "rule \"{}\" already exists",
                new.id
            )));
        }
        if new.mode == ModeName::Block {
            return Err(Refusal::Invalid(
                "a new rule starts in detect mode. Change it to block after you have seen the results"
                    .into(),
            ));
        }
        let note = format!("added rule {}", new.id);
        self.change_rule(&mut active, &new.id, Some(&new), &note, actor, change)
            .await
    }

    pub async fn set_rule(&self, id: &str, change: &RuleChange, actor: &str) -> Outcome<Plan> {
        let new = settings(&change.settings)?;
        let mut active = self.active.lock().await;
        let old = find(&active.config, id)?;
        if new.id != id {
            return Err(Refusal::Invalid(
                "a rule's id cannot be changed, because events and exceptions refer to it".into(),
            ));
        }
        let known = change.revision.as_ref();
        if known.is_some_and(|known| *known != revision(old)) {
            return Err(Refusal::Invalid(format!(
                "someone else changed rule {id}. Reload, then make your change again"
            )));
        }
        let note = if new.mode == old.mode {
            format!("changed rule {id}")
        } else {
            format!("rule {id}: mode {} becomes {}", old.mode, new.mode)
        };
        self.change_rule(&mut active, id, Some(&new), &note, actor, change)
            .await
    }

    pub async fn remove_rule(&self, id: &str, removal: &AppRemoval, actor: &str) -> Outcome<Plan> {
        let mut active = self.active.lock().await;
        find(&active.config, id)?;
        let apps = active.config.apps.iter();
        let apps: Vec<_> = apps
            .filter(|app| {
                app.endpoints
                    .iter()
                    .any(|endpoint| endpoint.rules.contains_key(id))
            })
            .map(|app| app.name.as_str())
            .collect();
        if !apps.is_empty() {
            return Err(Refusal::Invalid(format!(
                "rule {id} is still named in endpoints of applications {}. Change those endpoints first",
                apps.join(", ")
            )));
        }
        let change = RuleChange {
            dry_run: removal.dry_run,
            accept_loosening: removal.accept_loosening,
            ..RuleChange::default()
        };
        let note = format!("deleted rule {id}");
        self.change_rule(&mut active, id, None, &note, actor, &change)
            .await
    }

    async fn change_rule(
        &self,
        active: &mut Active,
        id: &str,
        new: Option<&RuleConfig>,
        summary: &str,
        actor: &str,
        change: &RuleChange,
    ) -> Outcome<Plan> {
        let store = self.store()?;
        let yaml = edit_rule(&active.yaml, id, new)?;
        let wanted = active.config.with_rule(id, new)?;
        let all = store.exceptions().await?;
        let note = match change.note.trim() {
            "" => summary.to_owned(),
            note => format!("{summary}: {note}"),
        };
        let target = Target {
            yaml: &yaml,
            exceptions: running(&all),
            note: &note,
            actor,
        };
        let outcome = self.change(
            active,
            store,
            all,
            target,
            change.dry_run,
            change.accept_loosening,
        );
        let mut plan = outcome.await?;
        plan.warnings
            .extend(new.map(|new| advise(new, &wanted)).unwrap_or_default());
        Ok(plan)
    }

    /// Changes between the two ways to write a rule, and shows where the text is wrong.
    pub fn rule_text(&self, request: &RuleTextRequest) -> Outcome<RuleText> {
        let Some(yaml) = &request.yaml else {
            let value = request.settings.as_ref().unwrap_or(&Value::Null);
            let settings = settings(value)?;
            return Ok(RuleText {
                yaml: rule_text(&settings)?,
                settings: Some(settings),
                line: None,
                error: None,
            });
        };
        let (settings, problem) = match RuleConfig::parse(yaml) {
            Ok(settings) => (Some(settings), None),
            Err(problem) => (None, Some(problem)),
        };
        Ok(RuleText {
            yaml: yaml.clone(),
            settings,
            line: problem.as_ref().and_then(|problem| problem.line),
            error: problem.map(|problem| problem.message),
        })
    }

    /// Tries a rule on one request that somebody made up. Nothing is sent or stored.
    pub async fn try_rule(&self, request: &RuleTrialRequest) -> Outcome<RuleTrial> {
        let rule = settings(&request.settings)?;
        let client = match request.client.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(ip) => {
                let ip = ip.parse();
                Some(ip.map_err(|_| Refusal::Invalid("client must be an IP address".into()))?)
            }
        };
        let origin = client.map(|ip| self.plane.origin(ip)).unwrap_or_default();
        let headers: Vec<_> = request
            .headers
            .iter()
            .map(|(name, value)| (name.to_ascii_lowercase(), value.as_bytes()))
            .collect();
        let headers: Vec<_> = headers
            .iter()
            .map(|(name, value)| (name.as_str(), *value))
            .collect();
        let (path, query) = match request.target.split_once('?') {
            Some((path, query)) => (path, Some(query.as_bytes())),
            None => (request.target.as_str(), None),
        };
        let trial = rule.try_on(&Request {
            method: &request.method,
            path: path.as_bytes(),
            query,
            headers: &headers,
            body: request.body.as_bytes(),
            body_too_large: false,
            client: Client {
                ip: client,
                country: origin.country.as_deref(),
                asn: origin.asn,
            },
        })?;
        Ok(RuleTrial {
            matched: trial.location.is_some(),
            location: trial.location.filter(|place| !place.starts_with("request")),
            comparisons: trial
                .comparisons
                .into_iter()
                .map(|(place, holds)| Comparison { place, holds })
                .collect(),
        })
    }
}

fn find<'a>(config: &'a Config, id: &str) -> Outcome<&'a RuleConfig> {
    let rule = config.rules.iter().find(|rule| rule.id == id);
    rule.ok_or_else(|| Refusal::NotFound(format!("there is no rule \"{id}\"")))
}

pub(super) fn settings(value: &Value) -> Outcome<RuleConfig> {
    serde_json::from_value(value.clone())
        .map_err(|error| Refusal::Invalid(format!("rule settings: {error}")))
}

/// What is allowed, but probably not what was meant.
fn advise(rule: &RuleConfig, config: &Config) -> Vec<String> {
    let mut warnings = Vec::new();
    if let Some(day) = rule.expires
        && day.is_over()
    {
        warnings.push(format!("{day} is in the past, so this rule has no effect"));
    }
    let before = config.rules.iter().take_while(|item| item.id != rule.id);
    let blocking = before
        .filter(|item| item.action != RuleAction::Allow && item.mode == ModeName::Block)
        .count();
    if rule.action == RuleAction::Allow && blocking > 0 {
        warnings.push(format!(
            "rules above it are still checked first and can block: {blocking}"
        ));
    }
    warnings
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::json;

    use crate::accounts::tests::Panel;

    #[tokio::test]
    async fn rules_start_by_only_recording() {
        let panel = Panel::start().await;
        let admin = panel.first_admin().await;
        let viewer = panel.invite(&admin, "v@shop.test", "viewer").await.cookie;
        let admin = admin.cookie;
        let mut new = json!({ "settings": { "id": "cust-1", "name": "Close /wp-config",
            "mode": "block", "action": "block", "apps": ["shop"], "note": "CVE-2026-1",
            "when": { "field": "path", "starts_with": "/wp-config" } } });
        let refused = panel.post("/rules", &admin, new.clone()).await;
        assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
        new["settings"]["mode"] = "detect".into();
        let added = panel.post("/rules", &admin, new.clone()).await;
        assert_eq!(added.body["applied"], true, "{}", added.body);
        let again = panel.post("/rules", &admin, new).await;
        assert_eq!(again.status, StatusCode::UNPROCESSABLE_ENTITY);

        let list = panel.get("/rules", &viewer).await.body;
        assert_eq!(list[0]["id"], "cust-1");
        assert_eq!(
            (&list[0]["hits"], &list[0]["ended"]),
            (&json!(0), &json!(false))
        );
        let answer = panel.get("/rules/cust-1", &viewer).await;
        assert_eq!(answer.status, StatusCode::FORBIDDEN);

        let detail = panel.get("/rules/cust-1", &admin).await.body;
        assert!(detail["yaml"].as_str().unwrap().starts_with("id: cust-1\n"));
        let mut change = json!({ "settings": detail["settings"], "revision": detail["revision"] });
        change["settings"]["mode"] = "block".into();
        change["settings"]["expires"] = "2020-01-31".into();
        let refused = panel.post("/rules/cust-1", &admin, change.clone()).await;
        // It ends, which protects less.
        assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.body);
        change["accept_loosening"] = true.into();
        let done = panel.post("/rules/cust-1", &admin, change.clone()).await;
        assert!(
            done.body["warnings"].to_string().contains("in the past"),
            "{}",
            done.body
        );
        let stale = panel.post("/rules/cust-1", &admin, change).await;
        assert_eq!(stale.status, StatusCode::UNPROCESSABLE_ENTITY);
        let list = panel.get("/rules", &viewer).await.body;
        assert_eq!(list[0]["ended"], true);

        let removal = json!({ "accept_loosening": true });
        let removed = panel.post("/rules/cust-1/remove", &admin, removal).await;
        assert_eq!(removed.body["applied"], true, "{}", removed.body);
        assert_eq!(panel.get("/rules", &viewer).await.body, json!([]));
    }

    #[tokio::test]
    async fn rules_can_be_tried_and_rewritten() {
        let panel = Panel::start().await;
        let admin = panel.first_admin().await.cookie;
        let yaml = "id: a\nname: a\nwhen:\n  all:\n    - {field: path, starts_with: /a}\n    \
                    - {field: 'header:X-Test', exists: true}\n";
        let read = panel
            .post("/rule-text", &admin, json!({ "yaml": yaml }))
            .await;
        let settings = read.body["settings"].clone();
        assert_eq!(settings["when"]["all"][1]["exists"], true, "{}", read.body);
        let written = panel
            .post("/rule-text", &admin, json!({ "settings": settings }))
            .await;
        assert!(
            written.body["yaml"]
                .as_str()
                .unwrap()
                .contains("starts_with: /a")
        );
        let wrong = json!({ "yaml": "id: a\nnama: a\n" });
        let wrong = panel.post("/rule-text", &admin, wrong).await.body;
        assert_eq!(wrong["line"], 2, "{wrong}");

        let mut trial = json!({ "settings": settings, "method": "GET", "target": "/a?x=1" });
        let result = panel.post("/rule-test", &admin, trial.clone()).await.body;
        assert_eq!(result["matched"], false, "{result}");
        assert_eq!(
            result["comparisons"][0],
            json!({ "place": "1", "holds": true })
        );
        trial["headers"] = json!([["x-test", "1"]]);
        let result = panel.post("/rule-test", &admin, trial).await.body;
        assert_eq!(result["matched"], true, "{result}");
    }
}
