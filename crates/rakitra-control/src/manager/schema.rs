// SPDX-License-Identifier: AGPL-3.0-only
//! The learned schema of an application, and keeping one that a person approved (EZ-10).

use std::path::Path;

use rakitra_client::{RuleSetInfo, SchemaFile, SkippedLine};
use serde_json::Value;

use super::{Manager, Outcome, Refusal};

impl Manager {
    pub async fn learned_schema(&self, app: &str) -> Outcome<Value> {
        self.plane.schema(app).ok_or_else(|| {
            Refusal::NotFound(format!(
                "no schema has been learned for \"{app}\" yet. Turn on api.schema.learn, then wait \
                 for a successful request"
            ))
        })
    }

    /// The document that requests of an application are compared with.
    pub async fn approved_schema(&self, app: &str) -> Outcome<Value> {
        let file = self
            .active
            .lock()
            .await
            .config
            .apps
            .iter()
            .find(|known| known.name == app)
            .and_then(|known| known.api.as_ref()?.schema.as_ref()?.file.clone())
            .ok_or_else(|| Refusal::NotFound(format!("\"{app}\" has no approved schema")))?;
        let text = tokio::fs::read_to_string(&file)
            .await
            .map_err(|error| Refusal::Unavailable(format!("{}: {error}", file.display())))?;
        rakitra_api::OpenApi::parse(&text)
            .map(|schema| schema.document().clone())
            .map_err(Refusal::Invalid)
    }

    /// Saves a document that was checked by a person. The application uses it only after its
    /// settings name the file.
    pub async fn save_schema(&self, app: &str, document: &Value) -> Outcome<SchemaFile> {
        let text = serde_json::to_string_pretty(document)
            .map_err(|error| Refusal::Invalid(error.to_string()))?;
        rakitra_api::OpenApi::parse(&text).map_err(Refusal::Invalid)?;
        if !self
            .active
            .lock()
            .await
            .config
            .apps
            .iter()
            .any(|known| known.name == app)
        {
            return Err(Refusal::NotFound(format!(
                "there is no application \"{app}\""
            )));
        }
        let mut random = [0; 8];
        getrandom::fill(&mut random)
            .map_err(|error| Refusal::Unavailable(format!("random number: {error}")))?;
        // A name of its own, so that a rollback also finds the previous one.
        let name = format!("{app}-{:016x}.json", u64::from_ne_bytes(random));
        let folder = self.data_folder("schemas")?;
        crate::feeds::write(&folder, Path::new(&name), text.as_bytes())
            .map_err(|error| Refusal::Unavailable(format!("cannot save the schema: {error}")))?;
        Ok(SchemaFile {
            path: folder.join(name).display().to_string(),
        })
    }
}

impl Manager {
    pub async fn rule_sets(&self) -> Vec<RuleSetInfo> {
        let sets = self.active.lock().await.config.rule_sets.clone();
        let read = move || {
            sets.iter()
                .map(|set| {
                    let mut info = RuleSetInfo {
                        id: set.id.clone(),
                        path: set.path.display().to_string(),
                        mode: set.mode.to_string(),
                        paranoia: set.paranoia,
                        ..RuleSetInfo::default()
                    };
                    match rakitra_rules::rule_set_notes(set) {
                        Ok((rules, notes)) => {
                            info.rules = rules as u64;
                            info.skipped = notes
                                .into_iter()
                                .map(|note| SkippedLine {
                                    file: note.file,
                                    line: note.line as u64,
                                    rule: note.rule,
                                    reason: note.reason,
                                })
                                .collect();
                        }
                        Err(error) => info.error = Some(error),
                    }
                    info
                })
                .collect()
        };
        tokio::task::spawn_blocking(read).await.unwrap_or_default()
    }
}
