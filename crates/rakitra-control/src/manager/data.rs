// SPDX-License-Identifier: AGPL-3.0-only
//! How long data is kept, what is recorded and what is masked (W35).

use rakitra_client::{DataChange, DataOverview, DataSettings, Plan};
use rakitra_rules::{Config, LoggingConfig, StorageConfig, edit_data};

use super::{Manager, Outcome, Target, running};

fn describe(config: &Config) -> DataSettings {
    let storage = &config.storage;
    DataSettings {
        event_days: storage.event_days,
        recording: storage.recording.enabled,
        recording_days: storage.recording.days,
        sample_percent: storage.recording.sample_percent,
        audit_days: storage.audit_days,
        max_mb: storage.max_mb,
        mask: config.logging.mask.clone(),
    }
}

/// The present configuration with these settings.
fn changed(config: &Config, wanted: &DataSettings) -> (StorageConfig, LoggingConfig) {
    let mut storage = config.storage.clone();
    storage.event_days = wanted.event_days;
    storage.recording.enabled = wanted.recording;
    storage.recording.days = wanted.recording_days;
    storage.recording.sample_percent = wanted.sample_percent;
    storage.audit_days = wanted.audit_days;
    storage.max_mb = wanted.max_mb;
    let mut logging = config.logging.clone();
    logging.mask.clear();
    for name in wanted.mask.iter().map(|name| name.trim()) {
        if !name.is_empty() && !logging.mask.iter().any(|known| known == name) {
            logging.mask.push(name.to_owned());
        }
    }
    (storage, logging)
}

impl Manager {
    pub(crate) async fn data(&self) -> Outcome<DataOverview> {
        let settings = describe(&self.active.lock().await.config);
        let store = self.store()?;
        let usage = store.usage().await?;
        Ok(DataOverview {
            settings,
            bytes: usage.bytes,
            events: usage.events,
            recordings: usage.requests,
            audit_entries: store.audit_count().await?,
        })
    }

    pub(crate) async fn set_data(&self, change: &DataChange, actor: &str) -> Outcome<Plan> {
        let mut active = self.active.lock().await;
        let store = self.store()?;
        let (storage, logging) = changed(&active.config, &change.settings);
        let yaml = edit_data(&active.yaml, &storage, &logging)?;
        // Counted before anything is deleted.
        let older = store.older(&storage).await?;
        let all = store.exceptions().await?;
        let target = Target {
            yaml: &yaml,
            exceptions: running(&all),
            note: "changed data and privacy settings",
            actor,
        };
        let mut plan = self
            .change(
                &mut active,
                store,
                all,
                target,
                change.dry_run,
                change.accept_loosening,
            )
            .await?;
        let counts = [
            (older.events, "event"),
            (older.recordings, "recordings"),
            (older.audit, "audit entries"),
        ];
        let gone: Vec<_> = counts
            .iter()
            .filter(|(count, _)| *count > 0)
            .map(|(count, what)| format!("{count} {what}"))
            .collect();
        if !gone.is_empty() && !plan.diff.is_empty() {
            plan.warnings.push(format!(
                "data older than the retention period is deleted permanently: {}",
                gone.join(", ")
            ));
        }
        let size = store.usage().await?.bytes;
        if u64::from(storage.max_mb) * 1024 * 1024 < size {
            plan.warnings.push(format!(
                "the database is now {} MB, so the oldest recordings and events are deleted until it fits",
                size.div_ceil(1024 * 1024)
            ));
        }
        Ok(plan)
    }
}
