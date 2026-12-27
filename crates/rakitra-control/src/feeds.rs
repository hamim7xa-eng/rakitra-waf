// SPDX-License-Identifier: AGPL-3.0-only
//! Signed virtual patch packages (DT-14) and threat feeds (DT-15). What was downloaded is kept
//! next to the database, so that it also applies after a restart without a network.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ipnet::IpNet;
use openssl::hash::MessageDigest;
use openssl::pkey::{Id, PKey};
use openssl::sign::Verifier;
use rakitra_rules::{Additions, Config, ModeName, RuleConfig};
use serde::{Deserialize, Serialize};

/// Larger lists are refused as a whole rather than cut.
pub(crate) const MOST_ADDRESSES: usize = 200_000;
pub(crate) const LARGEST_DOWNLOAD: usize = 8 * 1024 * 1024;

/// What a patch feed serves.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Signed {
    /// A [`Package`] in JSON, signed as it is.
    pub package: String,
    /// ECDSA with SHA-256, in Base64.
    pub signature: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Package {
    /// Grows with every release, so that an old package cannot replace a newer one.
    pub version: u64,
    pub patches: Vec<RuleConfig>,
}

pub(crate) fn folder(storage: &Path) -> PathBuf {
    storage.parent().unwrap_or(Path::new(".")).join("feeds")
}

/// Adds the approved patches and the downloaded threat lists to what is active.
pub fn load_feeds(config: &Config, additions: &mut Additions) {
    let folder = folder(&config.storage.path);
    additions.patches = approved(&folder);
    // A patch for an application that is gone, or one the file has now, would refuse the whole
    // configuration.
    additions
        .patches
        .retain(|patch| !config.rules.iter().any(|rule| rule.id == patch.id));
    for feed in &config.feeds.threat {
        let Ok(text) = fs::read_to_string(threat_file(&folder, &feed.name)) else {
            continue;
        };
        match addresses(&text) {
            Ok(list) => {
                additions.threats.insert(feed.name.clone(), Arc::new(list));
            }
            Err(error) => tracing::error!(feed = feed.name, error, "threat feed not used"),
        }
    }
}

pub(crate) fn threat_file(folder: &Path, name: &str) -> PathBuf {
    folder.join(format!("threat-{name}.txt"))
}

pub(crate) fn approved(folder: &Path) -> Vec<RuleConfig> {
    read_json(&folder.join("approved.json")).unwrap_or_default()
}

pub(crate) fn available(folder: &Path) -> Package {
    read_json(&folder.join("available.json")).unwrap_or_default()
}

fn read_json<T: for<'a> Deserialize<'a>>(path: &Path) -> Option<T> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

/// Replaces a file in one step, so that a half-written one is never read.
pub(crate) fn write(folder: &Path, name: &Path, content: &[u8]) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let part = folder.join("part");
    fs::write(&part, content)?;
    fs::rename(part, folder.join(name.file_name().unwrap_or_default()))
}

/// One address or network per line. Private and very wide networks are left out, so that a
/// broken feed cannot refuse everyone.
pub(crate) fn addresses(text: &str) -> Result<Vec<IpNet>, String> {
    let mut found = BTreeSet::new();
    for line in text.lines() {
        let line = line.split(['#', ';']).next().unwrap_or_default().trim();
        let Some(word) = line.split_whitespace().next() else {
            continue;
        };
        let network = word
            .parse::<IpNet>()
            .or_else(|_| word.parse::<IpAddr>().map(IpNet::from));
        let Ok(network) = network else { continue };
        let wide = match network {
            IpNet::V4(net) => {
                net.prefix_len() < 8 || net.addr().is_private() || net.addr().is_loopback()
            }
            IpNet::V6(net) => net.prefix_len() < 16 || net.addr().is_loopback(),
        };
        if !wide {
            found.insert(network);
        }
        if found.len() > MOST_ADDRESSES {
            return Err(format!("more than {MOST_ADDRESSES} addresses"));
        }
    }
    if found.is_empty() {
        return Err("there is not a single address".into());
    }
    Ok(found.into_iter().collect())
}

/// The package of a feed, when it is signed with `key`.
pub(crate) fn verify(key: &[u8], served: &[u8]) -> Result<Package, String> {
    let wrong = || "the package signature does not match the key in public_key".to_owned();
    let signed: Signed =
        serde_json::from_slice(served).map_err(|_| "the feed is not a patch package".to_owned())?;
    let key = PKey::public_key_from_pem(key).map_err(|_| "public_key is not a PEM key")?;
    if key.id() != Id::EC {
        return Err("public_key must be an EC key".into());
    }
    let signature = STANDARD
        .decode(signed.signature.trim())
        .map_err(|_| wrong())?;
    let mut verifier = Verifier::new(MessageDigest::sha256(), &key).map_err(|_| wrong())?;
    if !verifier
        .verify_oneshot(&signature, signed.package.as_bytes())
        .unwrap_or(false)
    {
        return Err(wrong());
    }
    let mut package: Package = serde_json::from_str(&signed.package)
        .map_err(|error| format!("unrecognized package contents: {error}"))?;
    // A package only adds refusals: it cannot let anything through (BR-01).
    package
        .patches
        .retain(|patch| patch.when.is_some() && patch.action != rakitra_rules::RuleAction::Allow);
    for patch in &mut package.patches {
        patch.mode = ModeName::Detect;
    }
    Ok(package)
}

/// Makes the signed form of a package, for those who publish one.
pub fn sign_patches(package: &str, private_key: &[u8]) -> Result<String, String> {
    let failed = |error: openssl::error::ErrorStack| error.to_string();
    serde_json::from_str::<Package>(package).map_err(|error| format!("package: {error}"))?;
    let key = PKey::private_key_from_pem(private_key).map_err(failed)?;
    let mut signer = openssl::sign::Signer::new(MessageDigest::sha256(), &key).map_err(failed)?;
    let signature = signer
        .sign_oneshot_to_vec(package.as_bytes())
        .map_err(failed)?;
    serde_json::to_string_pretty(&Signed {
        package: package.to_owned(),
        signature: STANDARD.encode(signature),
    })
    .map_err(|error| error.to_string())
}
