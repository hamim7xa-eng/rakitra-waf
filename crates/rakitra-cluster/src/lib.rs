// SPDX-License-Identifier: AGPL-3.0-only
//! Synchronisation of nodes with the control plane, over gRPC with certificates on both sides
//! (OP-14).
//!
//! A node asks every few seconds and tells which revision it has. The control plane answers with a
//! bundle when that is not the newest one. So a node that was away catches up with one question,
//! and the control plane keeps no queue for it.

mod pki;

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::{Component, Path};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use sha2::{Digest, Sha256};
use tokio::sync::watch;
use tonic::transport::{Certificate, Channel, ClientTlsConfig, Identity, Server, ServerTlsConfig};
use tonic::{Request, Response, Status};

pub use pki::{add_node, init};

mod service {
    include!(concat!(env!("OUT_DIR"), "/rakitra.cluster.v1.Cluster.rs"));
}

/// Largest message. A bundle holds the GeoIP databases.
const MESSAGE: usize = 256 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum ClusterError {
    #[error("{path}: {reason}")]
    File { path: String, reason: String },
    #[error("{0}")]
    Connection(String),
}

/// What a node says about itself.
#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct Report {
    /// Revision of the bundle it runs. Empty before the first one.
    #[prost(string, tag = "1")]
    pub revision: String,
    #[prost(string, tag = "2")]
    pub version: String,
    /// Why the newest bundle was not taken, if it was not.
    #[prost(string, tag = "3")]
    pub problem: String,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct Reply {
    #[prost(string, tag = "1")]
    pub revision: String,
    /// Absent when the node already has this revision.
    #[prost(message, optional, tag = "2")]
    pub bundle: Option<Bundle>,
}

/// Everything a node needs from the control plane. Secrets for services outside, such as
/// passwords, are not part of it.
#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct Bundle {
    #[prost(string, tag = "1")]
    pub yaml: String,
    /// Exceptions and access lists, as JSON.
    #[prost(bytes = "vec", tag = "2")]
    pub additions: Vec<u8>,
    #[prost(message, repeated, tag = "3")]
    pub files: Vec<BundleFile>,
}

#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct BundleFile {
    /// Relative to the data folder, with `/`.
    #[prost(string, tag = "1")]
    pub path: String,
    #[prost(bytes = "vec", tag = "2")]
    pub data: Vec<u8>,
}

impl Bundle {
    pub fn revision(&self) -> String {
        let mut hash = Sha256::new();
        let mut part = |bytes: &[u8]| {
            hash.update((bytes.len() as u64).to_le_bytes());
            hash.update(bytes);
        };
        part(self.yaml.as_bytes());
        part(&self.additions);
        for file in &self.files {
            part(file.path.as_bytes());
            part(&file.data);
        }
        hex(&hash.finalize())
    }

    pub fn encode_bytes(&self) -> Vec<u8> {
        prost::Message::encode_to_vec(self)
    }

    pub fn decode_bytes(bytes: &[u8]) -> Result<Self, ClusterError> {
        prost::Message::decode(bytes)
            .map_err(|error| ClusterError::Connection(format!("broken bundle: {error}")))
    }
}

impl BundleFile {
    /// The path, when it stays inside the folder it is put into.
    pub fn safe_path(&self) -> Option<&Path> {
        let path = Path::new(&self.path);
        let normal = path
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
        (normal && !self.path.is_empty()).then_some(path)
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// PEM of the certificate authority, and of this side's certificate and key.
pub struct Credentials {
    ca: Vec<u8>,
    certificate: Vec<u8>,
    key: Vec<u8>,
}

impl Credentials {
    pub fn read(ca: &Path, certificate: &Path, key: &Path) -> Result<Self, ClusterError> {
        let read = |path: &Path| {
            std::fs::read(path).map_err(|error| ClusterError::File {
                path: path.display().to_string(),
                reason: error.to_string(),
            })
        };
        Ok(Self {
            ca: read(ca)?,
            certificate: read(certificate)?,
            key: read(key)?,
        })
    }
}

/// What the control plane knows about a node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeState {
    pub revision: String,
    pub version: String,
    pub problem: String,
    /// Milliseconds since 1970.
    pub seen: i64,
}

/// Where the control plane gets bundles from.
pub trait Source: Send + Sync + 'static {
    /// The newest bundle and its revision.
    fn current(&self) -> impl Future<Output = Result<(String, Arc<Bundle>), String>> + Send;
}

/// The nodes that reported, by name.
#[derive(Debug, Clone, Default)]
pub struct Registry(Arc<Mutex<BTreeMap<String, NodeState>>>);

impl Registry {
    pub fn nodes(&self) -> BTreeMap<String, NodeState> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

struct Control<S> {
    source: S,
    registry: Registry,
    /// Names that may connect. A certificate of another name is refused, so that removing a name
    /// takes a node out without a new certificate authority.
    allowed: Box<dyn Fn() -> Vec<String> + Send + Sync>,
}

#[tonic::async_trait]
impl<S: Source> service::cluster_server::Cluster for Control<S> {
    async fn sync(&self, request: Request<Report>) -> Result<Response<Reply>, Status> {
        let name = request
            .peer_certs()
            .and_then(|certificates| certificates.first().and_then(|der| pki::name_of(der)))
            .ok_or_else(|| Status::unauthenticated("a node certificate is required"))?;
        if !(self.allowed)().contains(&name) {
            return Err(Status::permission_denied("this node is not registered"));
        }
        let report = request.into_inner();
        let (revision, bundle) = self.source.current().await.map_err(Status::unavailable)?;
        let outdated = report.revision != revision;
        let state = NodeState {
            revision: report.revision.chars().take(64).collect(),
            version: report.version.chars().take(64).collect(),
            problem: report.problem.chars().take(500).collect(),
            seen: now(),
        };
        self.registry
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(name, state);
        Ok(Response::new(Reply {
            revision,
            bundle: outdated.then(|| (*bundle).clone()),
        }))
    }
}

fn now() -> i64 {
    let elapsed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    elapsed.map_or(0, |time| {
        i64::try_from(time.as_millis()).unwrap_or(i64::MAX)
    })
}

/// Serves the nodes until `shutdown` becomes true.
pub async fn serve<S: Source>(
    address: SocketAddr,
    credentials: Credentials,
    source: S,
    registry: Registry,
    allowed: impl Fn() -> Vec<String> + Send + Sync + 'static,
    mut shutdown: watch::Receiver<bool>,
) -> Result<(), ClusterError> {
    let failed = |error: tonic::transport::Error| ClusterError::Connection(error.to_string());
    let tls = ServerTlsConfig::new()
        .identity(Identity::from_pem(credentials.certificate, credentials.key))
        .client_ca_root(Certificate::from_pem(credentials.ca));
    let control = Control {
        source,
        registry,
        allowed: Box::new(allowed),
    };
    let service =
        service::cluster_server::ClusterServer::new(control).max_encoding_message_size(MESSAGE);
    Server::builder()
        .tls_config(tls)
        .map_err(failed)?
        .timeout(Duration::from_secs(60))
        .add_service(service)
        .serve_with_shutdown(address, async move {
            let _ = shutdown.wait_for(|stop| *stop).await;
        })
        .await
        .map_err(failed)
}

/// The connection of a node.
pub struct Node {
    client: service::cluster_client::ClusterClient<Channel>,
}

impl Node {
    /// Does not connect yet, so a control plane that is down is not an error here.
    pub fn new(controller: &str, credentials: Credentials) -> Result<Self, ClusterError> {
        let failed = |error: &dyn std::fmt::Display| {
            ClusterError::Connection(format!("{controller}: {error}"))
        };
        let tls = ClientTlsConfig::new()
            .identity(Identity::from_pem(credentials.certificate, credentials.key))
            .ca_certificate(Certificate::from_pem(credentials.ca));
        let channel = Channel::from_shared(controller.to_owned())
            .map_err(|error| failed(&error))?
            .tls_config(tls)
            .map_err(|error| failed(&error))?
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(60))
            .connect_lazy();
        let client =
            service::cluster_client::ClusterClient::new(channel).max_decoding_message_size(MESSAGE);
        Ok(Self { client })
    }

    pub async fn sync(&mut self, report: Report) -> Result<Reply, ClusterError> {
        self.client
            .sync(report)
            .await
            .map(Response::into_inner)
            .map_err(|status| ClusterError::Connection(status.message().to_owned()))
    }
}
