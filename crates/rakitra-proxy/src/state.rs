// SPDX-License-Identifier: AGPL-3.0-only

use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};

use arc_swap::ArcSwapOption;
use openssl::x509::X509;
use rakitra_engine::Policy;
use rakitra_rules::{AppConfig, Snapshot};
use tokio::sync::Semaphore;

use crate::acme;
use crate::block_page::{BlockPage, Logo};
use crate::geo::Geo;
use crate::pool::Pool;
use crate::shared::Shared;
use crate::tls::Certificate;

/// A snapshot with everything that belongs to it at run time.
pub(crate) struct State {
    pub snapshot: Snapshot,
    /// In the order of `snapshot.apps`.
    runtimes: Vec<Runtime>,
    pub geo: Geo,
    /// Permits for each KiB of request bodies that are held for inspection (NF-03).
    pub body_memory: Arc<Semaphore>,
    /// Absent when each node counts for itself.
    pub shared: Option<Shared>,
}

pub(crate) struct Runtime {
    pub pool: Pool,
    pub page: BlockPage,
    /// Replaced when ACME renews it.
    pub certificate: ArcSwapOption<Certificate>,
    pub acme_error: Mutex<Option<String>>,
    /// Secrets that the configuration refers to. Without them the CAPTCHA gives way to proof of
    /// work, and the OIDC gate lets nobody in.
    pub captcha_secret: Option<String>,
    pub gate_secret: Option<String>,
}

#[derive(Clone, Copy)]
pub(crate) struct AppRef<'a> {
    pub config: &'a AppConfig,
    pub policy: &'a Policy,
    pub runtime: &'a Runtime,
}

#[derive(Debug, thiserror::Error)]
pub enum StateError {
    #[error("application \"{app}\": {reason}")]
    App { app: String, reason: String },
    #[error("{0}")]
    General(String),
}

impl State {
    /// Loads certificates and resolves upstream names, so this blocks. Returns problems that do
    /// not prevent the configuration from being used.
    pub fn new(
        snapshot: Snapshot,
        previous: Option<&Self>,
    ) -> Result<(Self, Vec<String>), StateError> {
        let geo = Geo::load(&snapshot.geoip).map_err(StateError::General)?;
        // Requests in flight keep the old limit, so both apply for a moment after a change.
        let kilobytes = usize::try_from(snapshot.body_memory_mb).unwrap_or(usize::MAX);
        let kilobytes = kilobytes.saturating_mul(1024).min(Semaphore::MAX_PERMITS);
        let body_memory = Arc::new(Semaphore::new(kilobytes));
        let mut warnings = Vec::new();
        let shared = snapshot.shared_redis.as_ref().and_then(|file| {
            let shared = std::fs::read_to_string(file)
                .map_err(|error| error.to_string())
                .and_then(|address| Shared::new(&address));
            shared
                .map_err(|error| {
                    warnings.push(format!("shared_limits: {}: {error}", file.display()));
                })
                .ok()
        });
        let mut runtimes = Vec::new();
        for app in &snapshot.apps {
            let config = &app.config;
            let failed = |reason| StateError::App {
                app: config.name.clone(),
                reason,
            };
            let ca = upstream_ca(config).map_err(failed)?;
            let certificate = certificate(&snapshot, config, &mut warnings).map_err(failed)?;
            let old = previous.and_then(|previous| previous.named(&config.name));
            let pool = Pool::new(config, ca, old.map(|app| &app.runtime.pool), &mut warnings);
            // Without its logo the page is still useful, and the application stays protected.
            let logo = config.block_page.logo.as_deref().and_then(|path| {
                let logo = Logo::read(path);
                logo.map_err(|error| {
                    warnings.push(format!("application \"{}\": {error}", config.name))
                })
                .ok()
            });
            let mut secret = |path: Option<&std::path::PathBuf>| {
                let path = path?;
                let text = std::fs::read_to_string(path).map_err(|error| {
                    warnings.push(format!(
                        "application \"{}\": {}: {error}",
                        config.name,
                        path.display()
                    ));
                });
                let text = text.ok()?.trim().to_owned();
                (!text.is_empty()).then_some(text)
            };
            let captcha = config
                .challenge
                .as_ref()
                .and_then(|item| item.captcha.as_ref());
            let captcha_secret = secret(captcha.and_then(|item| item.secret_file.as_ref()));
            let gate_secret = secret(
                config
                    .gate
                    .as_ref()
                    .and_then(|item| item.secret_file.as_ref()),
            );
            runtimes.push(Runtime {
                captcha_secret,
                gate_secret,
                pool,
                page: BlockPage::new(&config.block_page, logo.as_ref()),
                certificate: ArcSwapOption::new(certificate.map(Arc::new)),
                acme_error: Mutex::new(None),
            });
        }
        let state = Self {
            snapshot,
            runtimes,
            geo,
            body_memory,
            shared,
        };
        Ok((state, warnings))
    }

    pub fn app(&self, index: usize) -> Option<AppRef<'_>> {
        let app = self.snapshot.apps.get(index)?;
        let runtime = self.runtimes.get(index)?;
        Some(AppRef {
            config: &app.config,
            policy: &app.policy,
            runtime,
        })
    }

    pub fn apps(&self) -> impl Iterator<Item = AppRef<'_>> {
        (0..self.runtimes.len()).filter_map(|index| self.app(index))
    }

    pub fn named(&self, name: &str) -> Option<AppRef<'_>> {
        self.apps().find(|app| app.config.name == name)
    }
}

/// The authorities that certificates of the upstreams are checked with, when not the usual ones.
pub(crate) fn upstream_ca(app: &AppConfig) -> Result<Option<Vec<X509>>, String> {
    let Some(path) = &app.upstream_tls.ca else {
        return Ok(None);
    };
    std::fs::read(path)
        .map_err(|error| error.to_string())
        .and_then(|pem| X509::stack_from_pem(&pem).map_err(|error| error.to_string()))
        .and_then(|list| {
            if list.is_empty() {
                Err("contains no certificate".into())
            } else {
                Ok(Some(list))
            }
        })
        .map_err(|error| format!("upstream_tls.ca {}: {error}", path.display()))
}

fn certificate(
    snapshot: &Snapshot,
    app: &AppConfig,
    warnings: &mut Vec<String>,
) -> Result<Option<Certificate>, String> {
    let Some(tls) = &app.tls else { return Ok(None) };
    let (Some(chain), Some(key)) = (&tls.certificate, &tls.key) else {
        let storage = snapshot.acme.as_ref().map(|acme| &acme.storage);
        return Ok(storage.and_then(|storage| acme::load(storage, &app.name)));
    };
    let certificate = Certificate::from_files(chain, key)?;
    let mut warn =
        |problem: String| warnings.push(format!("application \"{}\": {problem}", app.name));
    if certificate.days_left() < 14 {
        warn(format!(
            "the certificate expires in {} days",
            certificate.days_left()
        ));
    }
    for domain in app
        .domains
        .iter()
        .filter(|domain| !certificate.covers(domain))
    {
        warn(format!("the certificate is not valid for {domain}"));
    }
    if std::fs::metadata(key).is_ok_and(|file| file.permissions().mode() & 0o004 != 0) {
        warn(format!(
            "all users can read the private key {}",
            key.display()
        ));
    }
    Ok(Some(certificate))
}
