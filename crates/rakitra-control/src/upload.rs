// SPDX-License-Identifier: AGPL-3.0-only

use std::path::{Path, PathBuf};

use axum::body::Body;
use http_body_util::BodyExt;
use tokio::fs::OpenOptions;
use tokio::io::AsyncWriteExt;

use crate::manager::Refusal;

/// The largest databases have about 150 MB.
const MAX_BYTES: usize = 512 * 1024 * 1024;

/// A file that somebody sent. It is deleted when nobody moved it to another place.
pub(crate) struct Upload(PathBuf);

impl Upload {
    /// Writes a request body to a new file, without keeping all of it in memory.
    pub async fn receive(path: PathBuf, mut body: Body) -> Result<Self, Refusal> {
        let failed = |error: &dyn std::fmt::Display| {
            Refusal::Unavailable(format!("cannot save the file: {error}"))
        };
        let mut options = OpenOptions::new();
        let options = options.write(true).create_new(true).mode(0o640);
        let mut file = options.open(&path).await.map_err(|error| failed(&error))?;
        let upload = Self(path);
        let mut size = 0;
        while let Some(frame) = body.frame().await {
            let frame = frame.map_err(|error| {
                Refusal::Invalid(format!("the upload was interrupted: {error}"))
            })?;
            let Some(bytes) = frame.data_ref() else {
                continue;
            };
            size += bytes.len();
            if size > MAX_BYTES {
                return Err(Refusal::Invalid("the file is larger than 512 MB".into()));
            }
            file.write_all(bytes)
                .await
                .map_err(|error| failed(&error))?;
        }
        file.sync_all().await.map_err(|error| failed(&error))?;
        Ok(upload)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Upload {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use tokio::fs;

    use super::*;

    #[tokio::test]
    async fn uploads_do_not_stay_behind() {
        let path = std::env::temp_dir().join(format!("rwaf-upload-{}", std::process::id()));
        let upload = Upload::receive(path.clone(), Body::from("data"))
            .await
            .unwrap();
        assert_eq!(fs::read(upload.path()).await.unwrap(), b"data");
        // Never writes over a file that exists.
        assert!(
            Upload::receive(path.clone(), Body::from("more"))
                .await
                .is_err()
        );
        drop(upload);
        assert!(!path.exists());
    }
}
