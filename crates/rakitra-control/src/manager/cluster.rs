// SPDX-License-Identifier: AGPL-3.0-only
//! Standard mode: the control plane hands out its configuration, nodes take it (OP-13, OP-14).

use std::collections::HashSet;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

use rakitra_client::{ClusterStatus, NodeStatus};
use rakitra_cluster::{Bundle, BundleFile, ClusterError, Credentials, Node, Report, Source};
use rakitra_rules::{Additions, ClusterConfig, ClusterRole, Config};
use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use super::{Manager, Outcome, Refusal};
use crate::store::{self, StoredAccess, StoredException};

/// What of the data folder the nodes get. Secrets of other services, the database and the state
/// of this server stay here.
const FOLDERS: [&str; 7] = [
    "tls", "geoip", "block", "feeds", "schemas", "rules", "plugins",
];
/// How long a bundle is reused when several nodes ask.
const FRESH: Duration = Duration::from_secs(2);
const SAVED: &str = "cluster/bundle.bin";

#[derive(Serialize, Deserialize, Default)]
struct Extras {
    exceptions: Vec<StoredException>,
    access: Vec<StoredAccess>,
}

/// What a node runs until the control plane sends something newer.
pub struct Saved {
    pub yaml: String,
    pub config: Config,
    pub additions: Additions,
    pub revision: String,
}

/// The bundle a node kept, so that it starts also when the control plane is down.
pub fn saved_bundle(local: &Config) -> Result<Option<Saved>, String> {
    let path = crate::backup::data_folder(local)?.join(SAVED);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("{}: {error}", path.display())),
    };
    let bundle = Bundle::decode_bytes(&bytes).map_err(|error| error.to_string())?;
    let (config, additions) = read(&bundle, local)?;
    Ok(Some(Saved {
        revision: bundle.revision(),
        yaml: bundle.yaml,
        config,
        additions,
    }))
}

/// The configuration of a bundle, with what belongs to this server kept as it is here.
fn read(bundle: &Bundle, local: &Config) -> Result<(Config, Additions), String> {
    let mut config = Config::parse(&bundle.yaml).map_err(|error| error.to_string())?;
    config.proxy.listen.clone_from(&local.proxy.listen);
    config.proxy.listen_tls.clone_from(&local.proxy.listen_tls);
    config.admin = local.admin.clone();
    config.storage = local.storage.clone();
    config.cluster.clone_from(&local.cluster);
    config.ebpf = local.ebpf.clone();
    config.kubernetes = None;
    let extras: Extras = serde_json::from_slice(&bundle.additions)
        .map_err(|error| format!("cannot read the exceptions: {error}"))?;
    let additions = store::additions(&extras.exceptions, &extras.access);
    Ok((config, additions))
}

fn private(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("{}: {error}", path.display());
    if let Some(folder) = path.parent() {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(folder)
            .map_err(failed)?;
    }
    // Written next to it first, so that a half written file is never read.
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let _ = fs::remove_file(&part);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&part)
        .map_err(failed)?;
    file.write_all(bytes).map_err(failed)?;
    fs::rename(&part, path).map_err(failed)
}

fn files_of(data: &Path) -> Result<Vec<BundleFile>, String> {
    let mut found = Vec::new();
    for folder in FOLDERS {
        crate::backup::files_below(&data.join(folder), &mut found)?;
    }
    found.sort();
    found
        .into_iter()
        .filter_map(|path| {
            let name = path.strip_prefix(data).ok()?.to_str()?.to_owned();
            Some(
                fs::read(&path)
                    .map(|data| BundleFile { path: name, data })
                    .map_err(|error| format!("{}: {error}", path.display())),
            )
        })
        .collect()
}

/// Writes the files of a bundle into the data folder, only into the folders a bundle may have.
fn unpack(data: &Path, bundle: &Bundle) -> Result<(), String> {
    for file in &bundle.files {
        let path = file
            .safe_path()
            .filter(|path| FOLDERS.iter().any(|folder| path.starts_with(folder)))
            .ok_or_else(|| format!("file name not accepted: {}", file.path))?;
        private(&data.join(path), &file.data)?;
    }
    Ok(())
}

/// Removes what the bundle before this one had and this one does not, so that a list or rule
/// removed on the control plane does not stay in use here. Other files are not touched.
fn forget(data: &Path, bundle: &Bundle) -> Result<(), String> {
    let Ok(bytes) = fs::read(data.join(SAVED)) else {
        return Ok(());
    };
    // A saved bundle that cannot be read is replaced, and names nothing to remove.
    let Ok(before) = Bundle::decode_bytes(&bytes) else {
        return Ok(());
    };
    let kept: HashSet<&str> = bundle.files.iter().map(|file| &*file.path).collect();
    for file in &before.files {
        let Some(path) = file.safe_path().filter(|_| !kept.contains(&*file.path)) else {
            continue;
        };
        if FOLDERS.iter().any(|folder| path.starts_with(folder)) {
            match fs::remove_file(data.join(path)) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    return Err(format!("{}: {error}", file.path));
                }
                _ => {}
            }
        }
    }
    Ok(())
}

/// What the control plane keeps between questions of nodes.
#[derive(Default)]
pub(super) struct Built(tokio::sync::Mutex<Option<(Instant, String, Arc<Bundle>)>>);

struct Bundles(Arc<Manager>);

impl Source for Bundles {
    async fn current(&self) -> Result<(String, Arc<Bundle>), String> {
        let manager = &self.0;
        let mut built = manager.built.0.lock().await;
        if let Some((at, revision, bundle)) = built.as_ref()
            && at.elapsed() < FRESH
        {
            return Ok((revision.clone(), bundle.clone()));
        }
        let bundle = manager.bundle().await.map_err(|error| error.to_string())?;
        let revision = bundle.revision();
        let bundle = Arc::new(bundle);
        *built = Some((Instant::now(), revision.clone(), bundle.clone()));
        Ok((revision, bundle))
    }
}

/// What a node knows about its own synchronisation.
#[derive(Debug, Default, Clone)]
pub(super) struct Followed {
    pub revision: String,
    pub synced: Option<i64>,
    pub problem: String,
}

impl Manager {
    async fn bundle(&self) -> Outcome<Bundle> {
        let store = self.store()?;
        // Held while the files are read, so that no change happens in between.
        let active = self.active.lock().await;
        let mut exceptions = store.exceptions().await?;
        exceptions.retain(StoredException::is_active);
        let extras = Extras {
            exceptions,
            access: store.access().await?,
        };
        let additions =
            serde_json::to_vec(&extras).map_err(|error| Refusal::Unavailable(error.to_string()))?;
        let data = crate::backup::data_folder(&active.config).map_err(Refusal::Unavailable)?;
        let files = tokio::task::spawn_blocking(move || files_of(&data))
            .await
            .map_err(|error| Refusal::Unavailable(error.to_string()))?
            .map_err(Refusal::Unavailable)?;
        Ok(Bundle {
            yaml: active.yaml.clone(),
            additions,
            files,
        })
    }

    /// The revision a node started with.
    pub fn started_with_revision(&self, revision: &str) {
        let mut followed = self.followed.lock().unwrap_or_else(PoisonError::into_inner);
        followed.revision = revision.to_owned();
    }

    /// Serves the nodes, or follows the control plane, as the configuration says. Returns right
    /// away on a single server.
    pub async fn run_cluster(self: Arc<Self>, shutdown: watch::Receiver<bool>) {
        let Some(cluster) = self.started.cluster.clone() else {
            return;
        };
        let result = match cluster.role {
            ClusterRole::Controller => self.serve_nodes(&cluster, shutdown).await,
            ClusterRole::Node => self.follow(&cluster, shutdown).await,
        };
        if let Err(error) = result {
            tracing::error!(%error, "cluster unavailable");
        }
    }

    async fn serve_nodes(
        self: Arc<Self>,
        cluster: &ClusterConfig,
        shutdown: watch::Receiver<bool>,
    ) -> Result<(), ClusterError> {
        let Some(address) = cluster.listen else {
            return Ok(());
        };
        let credentials = credentials(cluster)?;
        let registry = self.registry.clone();
        let allowed = self.clone();
        tracing::info!(%address, "waiting for nodes");
        rakitra_cluster::serve(
            address,
            credentials,
            Bundles(self),
            registry,
            move || {
                allowed
                    .nodes
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone()
            },
            shutdown,
        )
        .await
    }

    async fn follow(
        &self,
        cluster: &ClusterConfig,
        mut shutdown: watch::Receiver<bool>,
    ) -> Result<(), ClusterError> {
        let controller = cluster.controller.clone().unwrap_or_default();
        let mut node = Node::new(&controller, credentials(cluster)?)?;
        let every = Duration::from_secs(cluster.interval_seconds.into());
        loop {
            let followed = self.followed_now();
            let report = Report {
                revision: followed.revision.clone(),
                version: env!("CARGO_PKG_VERSION").into(),
                problem: followed.problem.clone(),
            };
            let outcome = match node.sync(report).await {
                Ok(reply) => match reply.bundle {
                    Some(bundle) => self.take(bundle).await.map(Some),
                    None => Ok(None),
                },
                Err(error) => Err(error.to_string()),
            };
            {
                let mut followed = self.followed.lock().unwrap_or_else(PoisonError::into_inner);
                match outcome {
                    Ok(revision) => {
                        if let Some(revision) = revision {
                            tracing::info!(revision, "configuration taken from the control plane");
                            followed.revision = revision;
                        }
                        followed.synced = Some(store::now());
                        followed.problem.clear();
                    }
                    Err(problem) => {
                        if followed.problem != problem {
                            tracing::warn!(problem, "keeping the present configuration");
                        }
                        followed.problem = problem;
                    }
                }
            }
            tokio::select! {
                () = tokio::time::sleep(every) => {}
                _ = shutdown.wait_for(|stop| *stop) => return Ok(()),
            }
        }
    }

    fn followed_now(&self) -> Followed {
        self.followed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Starts using a bundle, and keeps it for the next start. Returns its revision.
    async fn take(&self, bundle: Bundle) -> Result<String, String> {
        let data = crate::backup::data_folder(&self.started)?;
        let revision = bundle.revision();
        let (config, additions) = read(&bundle, &self.started)?;
        let (folder, unpacked) = (data.clone(), bundle.clone());
        tokio::task::spawn_blocking(move || {
            forget(&folder, &unpacked)?;
            unpack(&folder, &unpacked)
        })
        .await
        .map_err(|error| error.to_string())??;
        self.adopt(bundle.yaml.clone(), config, additions)
            .await
            .map_err(|error| error.to_string())?;
        private(&data.join(SAVED), &bundle.encode_bytes())?;
        Ok(revision)
    }

    pub async fn cluster_status(&self) -> ClusterStatus {
        let Some(cluster) = self.started.cluster.clone() else {
            return ClusterStatus::default();
        };
        match cluster.role {
            ClusterRole::Node => {
                let followed = self.followed_now();
                ClusterStatus {
                    role: Some("node".into()),
                    revision: followed.revision,
                    controller: cluster.controller,
                    synced: followed.synced,
                    problem: followed.problem,
                    nodes: Vec::new(),
                }
            }
            ClusterRole::Controller => {
                let built = Bundles::revision_of(self).await;
                let (revision, problem) = match built {
                    Ok(revision) => (revision, String::new()),
                    Err(problem) => (String::new(), problem),
                };
                let seen = self.registry.nodes();
                let names = self
                    .nodes
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone();
                let nodes = names
                    .into_iter()
                    .map(|name| match seen.get(&name) {
                        Some(node) => NodeStatus {
                            current: node.revision == revision,
                            seen: Some(node.seen),
                            version: node.version.clone(),
                            problem: node.problem.clone(),
                            name,
                        },
                        None => NodeStatus {
                            name,
                            ..NodeStatus::default()
                        },
                    })
                    .collect();
                ClusterStatus {
                    role: Some("controller".into()),
                    revision,
                    problem,
                    nodes,
                    ..ClusterStatus::default()
                }
            }
        }
    }
}

impl Bundles {
    async fn revision_of(manager: &Manager) -> Result<String, String> {
        let bundle = manager.bundle().await.map_err(|error| error.to_string())?;
        Ok(bundle.revision())
    }
}

fn credentials(cluster: &ClusterConfig) -> Result<Credentials, ClusterError> {
    Credentials::read(
        &cluster.ca_file,
        &cluster.certificate_file,
        &cluster.key_file,
    )
}
