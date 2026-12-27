// SPDX-License-Identifier: AGPL-3.0-only

use std::fs::{self, DirBuilder, Permissions};
use std::io;
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, PermissionsExt};
use std::path::Path;

use tokio::net::{UnixListener, UnixStream};

#[derive(Debug, thiserror::Error)]
pub enum SocketError {
    #[error("rakitra-waf is already running (socket {0} is active)")]
    InUse(String),
    #[error("{0} already exists and is not a socket, not deleting it")]
    NotASocket(String),
    #[error("cannot create socket {path}: {source}")]
    Io { path: String, source: io::Error },
}

/// Binds the management socket for the current user only. A socket left behind by a crashed
/// process is replaced, any other file is not.
pub async fn bind_socket(path: &Path) -> Result<UnixListener, SocketError> {
    let name = || path.display().to_string();
    let failed = |source| SocketError::Io {
        path: name(),
        source,
    };

    if let Some(directory) = path.parent() {
        DirBuilder::new()
            .recursive(true)
            .mode(0o750)
            .create(directory)
            .map_err(failed)?;
    }
    match fs::symlink_metadata(path) {
        Ok(metadata) if !metadata.file_type().is_socket() => {
            return Err(SocketError::NotASocket(name()));
        }
        Ok(_) => match UnixStream::connect(path).await {
            Err(error) if error.kind() == io::ErrorKind::ConnectionRefused => {
                fs::remove_file(path).map_err(failed)?;
            }
            Ok(_) => return Err(SocketError::InUse(name())),
            Err(error) => return Err(failed(error)),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(failed(error)),
    }
    let listener = UnixListener::bind(path).map_err(failed)?;
    fs::set_permissions(path, Permissions::from_mode(0o600)).map_err(failed)?;
    Ok(listener)
}
