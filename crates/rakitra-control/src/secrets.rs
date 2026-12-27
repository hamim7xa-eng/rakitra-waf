// SPDX-License-Identifier: AGPL-3.0-only
//! Files with one secret: a token, or an address that contains one.

use std::path::Path;

const MAX_BYTES: usize = 4096;

/// The secret in a file. Read each time, so that it can be replaced at any moment. Errors name
/// the file, but never what is in it.
pub(crate) async fn read(path: &Path) -> Result<String, String> {
    let shown = path.display();
    let text = tokio::fs::read(path)
        .await
        .map_err(|error| format!("cannot read {shown}: {error}"))?;
    let text = String::from_utf8(text).unwrap_or_default();
    check(&text).map_err(|problem| format!("{shown}: {problem}"))
}

/// The secret without the line break that editors add.
pub(crate) fn check(text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("empty".into());
    }
    if text.len() > MAX_BYTES || !text.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err("must be a single line without spaces".into());
    }
    Ok(text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn never_shows_what_is_in_a_file() {
        let path = std::env::temp_dir().join(format!("rwaf-secret-{}", std::process::id()));
        std::fs::write(&path, "hidden value").unwrap();
        let error = read(&path).await.unwrap_err();
        assert!(!error.contains("hidden"), "{error}");
        std::fs::write(&path, "one\n").unwrap();
        assert_eq!(read(&path).await.unwrap(), "one");
        std::fs::remove_file(&path).unwrap();
        assert!(read(&path).await.unwrap_err().contains("cannot read"));
    }
}
