// SPDX-License-Identifier: AGPL-3.0-only
//! Installs the GeoIP databases that people upload (DT-12, W22).

use std::fs;
use std::path::{Path, PathBuf};

use rakitra_client::Done;
use rakitra_proxy::check_database;
use rakitra_rules::edit_geoip;

use super::{Manager, Outcome, Refusal, Target, running};

impl Manager {
    /// Where uploaded databases are kept. Next to the storage, because the service may write
    /// there.
    fn database_path(&self, kind: &str) -> Outcome<PathBuf> {
        if !["country", "asn"].contains(&kind) {
            return Err(Refusal::NotFound(format!("unknown database \"{kind}\"")));
        }
        Ok(self.data_folder("geoip")?.join(format!("{kind}.mmdb")))
    }

    /// A new place for an upload, on the same file system as the database it becomes.
    pub(crate) fn upload_path(&self, kind: &str) -> Outcome<PathBuf> {
        let path = self.database_path(kind)?;
        if let Some(directory) = path.parent() {
            fs::create_dir_all(directory).map_err(|error| failed(&error))?;
        }
        let mut random = [0; 8];
        getrandom::fill(&mut random).map_err(|error| failed(&error))?;
        let random = u64::from_ne_bytes(random);
        Ok(path.with_extension(format!("{random:016x}.upload")))
    }

    /// Uses an uploaded file from now on. The present database stays when that does not work.
    pub(crate) async fn install_database(
        &self,
        kind: &str,
        uploaded: &Path,
        actor: &str,
    ) -> Outcome<Done> {
        let path = self.database_path(kind)?;
        let (checked, file) = (kind.to_owned(), uploaded.to_owned());
        tokio::task::spawn_blocking(move || check_database(&checked, &file))
            .await
            .unwrap_or_else(|error| Err(error.to_string()))
            .map_err(Refusal::Invalid)?;

        let mut active = self.active.lock().await;
        let store = self.store()?;
        let previous = path.with_extension("mmdb.old");
        let had_one = path.exists();
        if had_one {
            fs::rename(&path, &previous).map_err(|error| failed(&error))?;
        }
        let outcome = async {
            fs::rename(uploaded, &path).map_err(|error| failed(&error))?;
            let mut geoip = active.config.geoip.clone();
            let place = match kind {
                "country" => &mut geoip.country,
                _ => &mut geoip.asn,
            };
            let all = store.exceptions().await?;
            if place.as_ref() == Some(&path) {
                self.activate(&active.config, &all).await?;
                return Ok(());
            }
            *place = Some(path.clone());
            let yaml = edit_geoip(&active.yaml, &geoip)?;
            let note = format!("install GeoIP database {kind}");
            let target = Target {
                yaml: &yaml,
                exceptions: running(&all),
                note: &note,
                actor,
            };
            self.change(&mut active, store, all, target, false, false)
                .await
                .map(drop)
        }
        .await;
        if outcome.is_err() {
            let restored = if had_one {
                fs::rename(&previous, &path)
            } else {
                fs::remove_file(&path)
            };
            if let Err(error) = restored {
                tracing::error!(%error, "the previous database was not restored");
            }
        } else if had_one {
            let _ = fs::remove_file(&previous);
        }
        outcome?;
        let what = if kind == "country" { "Country" } else { "ASN" };
        Ok(Done {
            message: format!("{what} database is now in use."),
        })
    }
}

fn failed(error: &dyn std::fmt::Display) -> Refusal {
    Refusal::Unavailable(format!("cannot save the database: {error}"))
}
