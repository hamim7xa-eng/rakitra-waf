// SPDX-License-Identifier: AGPL-3.0-only
//! Gets and renews certificates with ACME, proving control of a domain over HTTP-01.

use std::collections::HashMap;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use instant_acme::{
    Account, AccountCredentials, AuthorizationStatus, ChallengeType, Identifier, NewAccount,
    NewOrder, OrderStatus, RetryPolicy,
};
use openssl::ec::{EcGroup, EcKey};
use openssl::hash::MessageDigest;
use openssl::nid::Nid;
use openssl::pkey::{PKey, Private};
use openssl::stack::Stack;
use openssl::x509::X509ReqBuilder;
use openssl::x509::extension::SubjectAlternativeName;
use rakitra_rules::AcmeConfig;
use tokio::time::Instant;

use crate::gateway::Gateway;
use crate::tls::Certificate;

pub(crate) const CHALLENGE_PATH: &[u8] = b"/.well-known/acme-challenge/";
/// Not a valid name of an application, so that it cannot be the same as one.
const PANEL: &str = "_panel";
const FIRST_RETRY: Duration = Duration::from_secs(5 * 60);
const LONGEST_RETRY: Duration = Duration::from_secs(12 * 60 * 60);
const ORDER_TIMEOUT: Duration = Duration::from_secs(5 * 60);

/// Answers to challenges in progress: token to key authorization.
#[derive(Clone, Default)]
pub(crate) struct Challenges(Arc<RwLock<HashMap<String, String>>>);

impl Challenges {
    pub fn answer(&self, token: &str) -> Option<String> {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(token)
            .cloned()
    }

    fn insert(&self, token: String, answer: String) {
        self.0
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(token, answer);
    }

    fn clear(&self) {
        self.0
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }
}

/// Orders missing certificates and renews the ones that are due, one at a time.
#[derive(Default)]
pub(crate) struct Manager {
    /// When a failed application may be tried again, to stay within the authority's limits.
    retries: HashMap<String, (Instant, Duration)>,
    /// The control plane reads it from the file.
    panel: Option<Certificate>,
}

impl Manager {
    pub async fn run(&mut self, gateway: &Gateway) {
        let state = gateway.state();
        let Some(acme) = &state.snapshot.acme else {
            return;
        };
        for app in state.apps() {
            let config = app.config;
            if !config.tls.as_ref().is_some_and(|tls| tls.acme) {
                continue;
            }
            let usable = |certificate: &Certificate| {
                !certificate.is_due() && config.domains.iter().all(|name| certificate.covers(name))
            };
            if app
                .runtime
                .certificate
                .load()
                .as_deref()
                .is_some_and(usable)
            {
                continue;
            }
            // A reload may have replaced the state while the certificate was being saved.
            if let Some(stored) = load(&acme.storage, &config.name).filter(|stored| usable(stored))
            {
                app.runtime.certificate.store(Some(Arc::new(stored)));
                continue;
            }
            let ordered = self.order(acme, &config.name, &config.domains, gateway);
            let error = match ordered.await {
                Some(Ok(certificate)) => {
                    app.runtime.certificate.store(Some(Arc::new(certificate)));
                    None
                }
                Some(Err(error)) => Some(error),
                None => continue,
            };
            *app.runtime
                .acme_error
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = error;
        }
        self.renew_panel(acme, &state.snapshot.panel_names, gateway)
            .await;
    }

    async fn renew_panel(&mut self, acme: &AcmeConfig, names: &[String], gateway: &Gateway) {
        let usable = |certificate: &Certificate| {
            !certificate.is_due() && names.iter().all(|name| certificate.covers(name))
        };
        if names.is_empty() || self.panel.as_ref().is_some_and(usable) {
            return;
        }
        self.panel = load(&acme.storage, PANEL).filter(usable);
        if self.panel.is_none()
            && let Some(Ok(certificate)) = self.order(acme, PANEL, names, gateway).await
        {
            self.panel = Some(certificate);
        }
    }

    /// `None` when it is too early to try again.
    async fn order(
        &mut self,
        acme: &AcmeConfig,
        name: &str,
        domains: &[String],
        gateway: &Gateway,
    ) -> Option<Result<Certificate, String>> {
        let retry = self.retries.get(name).copied();
        if retry.is_some_and(|(at, _)| at > Instant::now()) {
            return None;
        }
        let ordered = order(acme, name, domains, gateway);
        let ordered = tokio::time::timeout(ORDER_TIMEOUT, ordered).await;
        gateway.challenges().clear();
        let ordered = ordered.unwrap_or_else(|_| Err("timed out".into()));
        match &ordered {
            Ok(certificate) => {
                tracing::info!(target: "rakitra_waf::tls", app = name,
                    days = certificate.days_left(), "certificate issued");
                self.retries.remove(name);
            }
            Err(error) => {
                let delay = retry.map_or(FIRST_RETRY, |(_, delay)| (delay * 2).min(LONGEST_RETRY));
                tracing::error!(target: "rakitra_waf::tls", app = name, error,
                    retry_seconds = delay.as_secs(), "certificate could not be issued");
                self.retries
                    .insert(name.into(), (Instant::now() + delay, delay));
            }
        }
        Some(ordered)
    }
}

async fn order(
    acme: &AcmeConfig,
    name: &str,
    domains: &[String],
    gateway: &Gateway,
) -> Result<Certificate, String> {
    let failed = |error: instant_acme::Error| error.to_string();
    let account = account(acme).await?;
    let names: Vec<_> = domains
        .iter()
        .map(|name| name.to_ascii_lowercase())
        .collect();
    let identifiers: Vec<_> = names.iter().cloned().map(Identifier::Dns).collect();
    let mut order = account
        .new_order(&NewOrder::new(&identifiers))
        .await
        .map_err(failed)?;

    let mut authorizations = order.authorizations();
    while let Some(authorization) = authorizations.next().await {
        let mut authorization = authorization.map_err(failed)?;
        match authorization.status {
            AuthorizationStatus::Valid => continue,
            AuthorizationStatus::Pending => {}
            status => return Err(format!("domain authorization has status {status:?}")),
        }
        let mut challenge = authorization
            .challenge(ChallengeType::Http01)
            .ok_or("the issuer does not offer an HTTP-01 challenge")?;
        let answer = challenge.key_authorization().as_str().to_owned();
        gateway.challenges().insert(challenge.token.clone(), answer);
        challenge.set_ready().await.map_err(failed)?;
    }

    let retries = RetryPolicy::new().timeout(Duration::from_secs(120));
    let status = order.poll_ready(&retries).await.map_err(failed)?;
    if status != OrderStatus::Ready {
        let mut reasons = Vec::new();
        let mut authorizations = order.authorizations();
        while let Some(Ok(mut authorization)) = authorizations.next().await {
            if let Ok(state) = authorization.refresh().await {
                let problems = state
                    .challenges
                    .iter()
                    .filter_map(|item| item.error.as_ref());
                reasons.extend(problems.map(ToString::to_string));
            }
        }
        return Err(format!("domain validation failed: {}", reasons.join("; ")));
    }
    let (key, request) = signing_request(&names).map_err(|error| error.to_string())?;
    order.finalize_csr(&request).await.map_err(failed)?;
    let chain = order.poll_certificate(&retries).await.map_err(failed)?;

    let certificate = Certificate::from_pem(chain.as_bytes(), &key)?;
    // Key and certificate share one file, so that they can never be out of step.
    let mut content = key;
    content.extend_from_slice(chain.as_bytes());
    write_private(&certificate_path(&acme.storage, name), &content)
        .map_err(|error| format!("cannot save the certificate: {error}"))?;
    Ok(certificate)
}

/// Uses the stored account, or registers one. Accounts belong to one authority.
async fn account(acme: &AcmeConfig) -> Result<Account, String> {
    let failed = |error: instant_acme::Error| format!("ACME account: {error}");
    let builder = || match &acme.ca {
        Some(path) => Account::builder_with_root(path),
        None => Account::builder(),
    };
    let name = openssl::sha::sha256(acme.directory.as_bytes());
    let name: String = name
        .iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let path = acme.storage.join(format!("account-{name}.json"));
    match fs::read(&path) {
        Ok(stored) => {
            let credentials: AccountCredentials = serde_json::from_slice(&stored)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            return builder()
                .map_err(failed)?
                .from_credentials(credentials)
                .await
                .map_err(failed);
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("{}: {error}", path.display())),
    }
    let contact = acme.email.as_ref().map(|email| format!("mailto:{email}"));
    let contact: Vec<_> = contact.iter().map(String::as_str).collect();
    let new = NewAccount {
        contact: &contact,
        terms_of_service_agreed: acme.accept_terms,
        only_return_existing: false,
    };
    let (account, credentials) = builder()
        .map_err(failed)?
        .create(&new, acme.directory.clone(), None)
        .await
        .map_err(failed)?;
    let content = serde_json::to_vec(&credentials).map_err(|error| error.to_string())?;
    write_private(&path, &content).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(account)
}

/// A new key in PEM, and the request to certify it in DER.
fn signing_request(names: &[String]) -> Result<(Vec<u8>, Vec<u8>), openssl::error::ErrorStack> {
    let group = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1)?;
    let key: PKey<Private> = PKey::from_ec_key(EcKey::generate(&group)?)?;
    let mut request = X509ReqBuilder::new()?;
    request.set_pubkey(&key)?;
    let mut alternatives = SubjectAlternativeName::new();
    for name in names {
        alternatives.dns(name);
    }
    let mut extensions = Stack::new()?;
    extensions.push(alternatives.build(&request.x509v3_context(None))?)?;
    request.add_extensions(&extensions)?;
    request.sign(&key, MessageDigest::sha256())?;
    Ok((key.private_key_to_pem_pkcs8()?, request.build().to_der()?))
}

fn certificate_path(storage: &Path, name: &str) -> PathBuf {
    storage.join(format!("{name}.pem"))
}

/// The file with the key and certificate of the panel, once there is one.
pub fn panel_certificate(storage: &Path) -> PathBuf {
    certificate_path(storage, PANEL)
}

/// The stored certificate of an application or the panel, if there is a readable one.
pub(crate) fn load(storage: &Path, name: &str) -> Option<Certificate> {
    let path = certificate_path(storage, name);
    let content = fs::read(&path).ok()?;
    Certificate::from_pem(&content, &content)
        .inspect_err(|error| {
            tracing::warn!(target: "rakitra_waf::tls", path = %path.display(), error,
                "stored certificate cannot be read");
        })
        .ok()
}

/// Replaces a file in one step, readable for the current user only.
fn write_private(path: &Path, content: &[u8]) -> io::Result<()> {
    let directory = path.parent().unwrap_or(Path::new("."));
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)?;
    let temporary = path.with_extension("tmp");
    match fs::remove_file(&temporary) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temporary)?;
    file.write_all(content)?;
    file.sync_all()?;
    fs::rename(&temporary, path)?;
    File::open(directory)?.sync_all()
}
