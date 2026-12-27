// SPDX-License-Identifier: AGPL-3.0-only
//! Looking for updates and preparing them (OP-23, W38).

use std::sync::PoisonError;
use std::time::Duration;

use rakitra_client::{Done, UpdateInfo, Updates};

use super::{Manager, Outcome, Refusal};
use crate::update::{self, Index};
use crate::{backup, outgoing};

/// For getting a whole package over a slow line.
const DOWNLOAD: Duration = Duration::from_secs(10 * 60);

impl Manager {
    async fn update_source(&self) -> Option<String> {
        let active = self.active.lock().await;
        active.config.update.url.clone()
    }

    fn found(&self) -> Option<Index> {
        let found = self.available.lock();
        let found = found.unwrap_or_else(PoisonError::into_inner);
        found.as_ref().map(|index| Index {
            manifest: index.manifest.clone(),
            signature: index.signature.clone(),
            file: index.file.clone(),
        })
    }

    pub(crate) async fn updates(&self) -> Outcome<Updates> {
        let data = backup::data_folder(&self.started).map_err(Refusal::Unavailable)?;
        let available = self
            .found()
            .and_then(|index| update::read_index(&index).ok())
            .filter(|manifest| update::is_newer(&manifest.version));
        let pending = tokio::task::spawn_blocking(move || update::pending(&data))
            .await
            .map_err(|error| Refusal::Unavailable(error.to_string()))?;
        Ok(Updates {
            version: update::CURRENT.into(),
            target: update::target(),
            trusted: update::trusted_key().is_some(),
            source: self
                .update_source()
                .await
                .and_then(|url| outgoing::origin(&url)),
            available: available.map(|manifest| manifest.info()),
            pending: pending
                .filter(|manifest| update::is_newer(&manifest.version))
                .map(|manifest| manifest.info()),
        })
    }

    async fn fetch(&self, name: &str, limit: usize) -> Outcome<Vec<u8>> {
        let Some(url) = self.update_source().await else {
            return Err(Refusal::Invalid(
                "no release address is set (update.url). Upload an offline package instead".into(),
            ));
        };
        let url = format!("{}/{name}", url.trim_end_matches('/'));
        outgoing::get(&url, limit, DOWNLOAD)
            .await
            .map_err(Refusal::Unavailable)
    }

    /// Asks the source of releases what the newest one is. Only when a person asks, so that
    /// nothing is sent from the server on its own.
    pub(crate) async fn check_update(&self) -> Outcome<Updates> {
        let name = format!("{}.json", update::target());
        let bytes = self.fetch(&name, 256 * 1024).await?;
        let index: Index = serde_json::from_slice(&bytes).map_err(|_| {
            Refusal::Unavailable("unrecognized answer from the release source".into())
        })?;
        update::read_index(&index).map_err(Refusal::Invalid)?;
        *self
            .available
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(index);
        self.updates().await
    }

    pub(crate) async fn download_update(&self) -> Outcome<UpdateInfo> {
        let Some(index) = self.found() else {
            return Err(Refusal::Invalid("check for updates first".into()));
        };
        let manifest = update::read_index(&index).map_err(Refusal::Invalid)?;
        // A name only, so that the index cannot send the server elsewhere.
        let plain = index
            .file
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-._+".contains(&byte))
            && !index.file.starts_with('.');
        if !plain {
            return Err(Refusal::Invalid("invalid package name".into()));
        }
        let package = self.fetch(&index.file, update::MAX_PACKAGE).await?;
        let staged = self.stage_update(package).await?;
        if staged.version != manifest.version {
            return Err(Refusal::Invalid(
                "the downloaded package is not the one that was announced".into(),
            ));
        }
        Ok(staged)
    }

    /// Checks a package, and keeps it for the next start.
    pub(crate) async fn stage_update(&self, package: Vec<u8>) -> Outcome<UpdateInfo> {
        let data = backup::data_folder(&self.started).map_err(Refusal::Unavailable)?;
        let _turn = self.backups.lock().await;
        let staged = tokio::task::spawn_blocking(move || update::stage(&data, &package))
            .await
            .map_err(|error| Refusal::Unavailable(error.to_string()))?;
        staged
            .map(|manifest| manifest.info())
            .map_err(Refusal::Invalid)
    }

    pub(crate) async fn cancel_update(&self) -> Outcome<Done> {
        let data = backup::data_folder(&self.started).map_err(Refusal::Unavailable)?;
        let _turn = self.backups.lock().await;
        if !update::cancel(&data).map_err(Refusal::Unavailable)? {
            return Err(Refusal::NotFound("there is no pending update".into()));
        }
        Ok(Done {
            message: "Update cancelled. Nothing changed.".into(),
        })
    }

    /// Writes into the audit log that an update was installed.
    pub(super) async fn remember_update(&self) {
        let Ok(data) = backup::data_folder(&self.started) else {
            return;
        };
        if let Some(version) = update::installed(&data) {
            self.add_system_audit("update.installed", &version, "ok", "")
                .await;
        }
    }
}
