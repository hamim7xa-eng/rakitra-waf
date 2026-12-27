// SPDX-License-Identifier: AGPL-3.0-only
//! Downloads feeds, and applies the virtual patches a person chose.

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use rakitra_client::{FeedStatus, Feeds, PatchInfo};
use rakitra_rules::{ModeName, ThreatFeedConfig};

use super::{Manager, Outcome, Refusal};
use crate::feeds;
use crate::outgoing;

const PATIENCE: Duration = Duration::from_secs(60);

impl Manager {
    pub async fn feeds(&self) -> Outcome<Feeds> {
        let config = self.active.lock().await.config.clone();
        let folder = feeds::folder(&config.storage.path);
        let threat = config.feeds.threat.iter().map(|feed| {
            let file = feeds::threat_file(&folder, &feed.name);
            let addresses = fs::read_to_string(&file)
                .ok()
                .and_then(|text| feeds::addresses(&text).ok())
                .map_or(0, |list| list.len() as u64);
            let updated = modified(&file)
                .and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok())
                .map(|since| since.as_secs() as i64);
            FeedStatus {
                name: feed.name.clone(),
                mode: feed.mode.to_string(),
                addresses,
                updated,
            }
        });
        let approved = feeds::approved(&folder);
        let package = feeds::available(&folder);
        let mut patches: Vec<PatchInfo> = package
            .patches
            .iter()
            .map(|patch| {
                let applied = approved.iter().find(|item| item.id == patch.id);
                PatchInfo {
                    id: patch.id.clone(),
                    name: patch.name.clone(),
                    note: patch.note.clone(),
                    applied: applied.map(|item| item.mode.to_string()),
                    changed: applied.is_some_and(|item| item.when != patch.when),
                }
            })
            .collect();
        // Applied ones stay until someone removes them, also when the feed drops them.
        patches.extend(
            approved
                .iter()
                .filter(|item| !package.patches.iter().any(|patch| patch.id == item.id))
                .map(|item| PatchInfo {
                    id: item.id.clone(),
                    name: item.name.clone(),
                    note: item.note.clone(),
                    applied: Some(item.mode.to_string()),
                    changed: false,
                }),
        );
        Ok(Feeds {
            threat: threat.collect(),
            patch_version: package.version,
            patches,
        })
    }

    /// Downloads the patch package and keeps it when its signature is right. Nothing is applied.
    pub async fn check_patches(&self) -> Outcome<Feeds> {
        let config = self.active.lock().await.config.clone();
        let Some(feed) = &config.feeds.patches else {
            return Err(Refusal::Invalid("feeds.patches is not set".into()));
        };
        let key = fs::read(&feed.public_key)
            .map_err(|error| Refusal::Invalid(format!("{}: {error}", feed.public_key.display())))?;
        let served = outgoing::get(&feed.url, feeds::LARGEST_DOWNLOAD, PATIENCE)
            .await
            .map_err(Refusal::Unavailable)?;
        let package = feeds::verify(&key, &served).map_err(Refusal::Invalid)?;
        let folder = feeds::folder(&config.storage.path);
        if package.version < feeds::available(&folder).version {
            return Err(Refusal::Invalid(
                "the package is older than one already accepted".into(),
            ));
        }
        store(&folder, "available.json", &package)?;
        self.feeds().await
    }

    /// Applies a patch of the accepted package in one mode, or removes it when `mode` is `None`.
    pub async fn set_patch(&self, id: &str, mode: Option<&str>) -> Outcome<Feeds> {
        let mode = match mode {
            None => None,
            Some("block") => Some(ModeName::Block),
            Some("detect") => Some(ModeName::Detect),
            Some(_) => return Err(Refusal::Invalid("mode: block or detect".into())),
        };
        let active = self.active.lock().await;
        let folder = feeds::folder(&active.config.storage.path);
        let mut approved = feeds::approved(&folder);
        let before = approved.clone();
        match mode {
            Some(mode) => {
                let patch = feeds::available(&folder)
                    .patches
                    .into_iter()
                    .find(|patch| patch.id == id);
                let known = approved.iter().position(|item| item.id == id);
                let mut patch = patch
                    .or_else(|| known.map(|at| approved[at].clone()))
                    .ok_or_else(|| Refusal::NotFound(format!("there is no patch \"{id}\"")))?;
                if active.config.rules.iter().any(|rule| rule.id == patch.id) {
                    return Err(Refusal::Invalid(format!(
                        "the configuration already has a rule \"{id}\""
                    )));
                }
                patch.mode = mode;
                approved.retain(|item| item.id != id);
                approved.push(patch);
            }
            None => approved.retain(|item| item.id != id),
        }
        store(&folder, "approved.json", &approved)?;
        let exceptions = self.store()?.exceptions().await?;
        if let Err(error) = self.activate(&active.config, &exceptions).await {
            store(&folder, "approved.json", &before)?;
            return Err(error);
        }
        drop(active);
        self.feeds().await
    }

    /// Downloads the threat lists that are due, and starts using new ones.
    pub(super) async fn update_threats(&self) {
        let config = self.active.lock().await.config.clone();
        let folder = feeds::folder(&config.storage.path);
        let mut changed = false;
        for feed in &config.feeds.threat {
            changed |= update_threat(&folder, feed).await;
        }
        if !changed {
            return;
        }
        let active = self.active.lock().await;
        let Ok(store) = self.store() else { return };
        match store.exceptions().await {
            Ok(exceptions) => {
                if let Err(error) = self.activate(&active.config, &exceptions).await {
                    tracing::error!(%error, "new threat lists were not applied");
                }
            }
            Err(error) => tracing::error!(%error, "new threat lists were not applied"),
        }
    }
}

/// Whether the list changed.
async fn update_threat(folder: &Path, feed: &ThreatFeedConfig) -> bool {
    let file = feeds::threat_file(folder, &feed.name);
    let interval = Duration::from_secs(u64::from(feed.interval_hours) * 3600);
    let fresh = modified(&file)
        .and_then(|time| time.elapsed().ok())
        .is_some_and(|age| age < interval);
    if fresh {
        return false;
    }
    let downloaded = outgoing::get(&feed.url, feeds::LARGEST_DOWNLOAD, PATIENCE)
        .await
        .and_then(|bytes| String::from_utf8(bytes).map_err(|_| "not text".into()))
        .and_then(|text| feeds::addresses(&text).map(|_| text));
    match downloaded {
        Ok(text) => {
            let changed = fs::read_to_string(&file).ok().as_ref() != Some(&text);
            match feeds::write(folder, &file, text.as_bytes()) {
                Ok(()) => changed,
                Err(error) => {
                    tracing::error!(feed = feed.name, %error, "threat feed not saved");
                    false
                }
            }
        }
        Err(error) => {
            tracing::warn!(feed = feed.name, error, "threat feed not updated");
            false
        }
    }
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|found| found.modified()).ok()
}

fn store(folder: &Path, name: &str, value: &impl serde::Serialize) -> Outcome<()> {
    let failed = |error: String| Refusal::Unavailable(format!("cannot save the feed: {error}"));
    let bytes = serde_json::to_vec_pretty(value).map_err(|error| failed(error.to_string()))?;
    feeds::write(folder, Path::new(name), &bytes).map_err(|error| failed(error.to_string()))
}
