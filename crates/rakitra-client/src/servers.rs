// SPDX-License-Identifier: AGPL-3.0-only
//! What this person knows about servers on other computers: which certificate they trust, and the
//! session they logged in with. Only they can read the file.

use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{Credential, Remote, Url};

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Known {
    /// Absent when the authorities of this computer vouch for the server.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Servers {
    path: PathBuf,
}

impl Servers {
    /// In the home directory of the person.
    pub fn open() -> io::Result<Self> {
        let given = |name| std::env::var_os(name).filter(|value| !value.is_empty());
        let directory = match (given("XDG_CONFIG_HOME"), given("HOME")) {
            (Some(directory), _) => PathBuf::from(directory),
            (None, Some(home)) => PathBuf::from(home).join(".config"),
            (None, None) => return Err(io::Error::new(ErrorKind::NotFound, "HOME is not set")),
        };
        Ok(Self::at(directory.join("rakitra-waf/servers.json")))
    }

    fn at(path: PathBuf) -> Self {
        Self { path }
    }

    fn all(&self) -> io::Result<BTreeMap<String, Known>> {
        match std::fs::read(&self.path) {
            Ok(text) => serde_json::from_slice(&text).map_err(|error| self.explain(error.into())),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(error) => Err(self.explain(error)),
        }
    }

    pub fn get(&self, url: &Url) -> io::Result<Known> {
        Ok(self.all()?.remove(&url.to_string()).unwrap_or_default())
    }

    /// Remembers something about a server.
    pub fn change(&self, url: &Url, change: impl FnOnce(&mut Known)) -> io::Result<()> {
        let mut all = self.all()?;
        change(all.entry(url.to_string()).or_default());
        all.retain(|_, known| *known != Known::default());
        self.write(&all).map_err(|error| self.explain(error))
    }

    fn write(&self, all: &BTreeMap<String, Known>) -> io::Result<()> {
        if let Some(directory) = self.path.parent() {
            let mut builder = std::fs::DirBuilder::new();
            builder.recursive(true).mode(0o700).create(directory)?;
        }
        // Two programs do not write the same file, and nobody sees half of it.
        let new = self
            .path
            .with_extension(format!("{}.new", std::process::id()));
        let _ = std::fs::remove_file(&new);
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&new)?;
        file.write_all(&serde_json::to_vec_pretty(all)?)?;
        std::fs::rename(new, &self.path)
    }

    fn explain(&self, error: io::Error) -> io::Error {
        io::Error::new(error.kind(), format!("{}: {error}", self.path.display()))
    }

    /// The server with what is known about it. A fingerprint that is given is used instead of the
    /// one that was stored.
    pub fn remote(&self, url: Url, fingerprint: Option<&str>) -> Result<Remote, String> {
        let known = self.get(&url).map_err(|error| error.to_string())?;
        let mut remote = Remote::new(url, fingerprint.or(known.fingerprint.as_deref()))?;
        if let Some(session) = known.session {
            remote.credential = Credential::Session(session);
        }
        Ok(remote)
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn remembers_servers_where_nobody_else_can_read_it() {
        let directory = std::env::temp_dir().join(format!("rwaf-servers-{}", std::process::id()));
        let servers = Servers::at(directory.join("a/servers.json"));
        let url = Url::parse("https://waf.test:9443").unwrap();
        assert!(servers.get(&url).unwrap() == Known::default());
        let session = |text: Option<&str>| {
            let text = text.map(Into::into);
            servers.change(&url, |known| known.session = text).unwrap();
        };
        session(Some("one"));
        let hex = "ab".repeat(32);
        let trust = |known: &mut Known| known.fingerprint = Some(hex.clone());
        servers.change(&url, trust).unwrap();
        let remote = servers.remote(url.clone(), None).unwrap();
        assert_eq!(remote.credential, Credential::Session("one".into()));
        assert_eq!(remote.fingerprint(), Some(hex.as_str()));
        let mode = |path: &str| {
            let path = directory.join(path);
            std::fs::metadata(path).unwrap().permissions().mode() & 0o777
        };
        assert_eq!((mode("a"), mode("a/servers.json")), (0o700, 0o600));
        session(None);
        servers
            .change(&url, |known| known.fingerprint = None)
            .unwrap();
        let text = std::fs::read_to_string(directory.join("a/servers.json")).unwrap();
        assert_eq!(text, "{}");
        std::fs::remove_dir_all(directory).unwrap();
    }
}
