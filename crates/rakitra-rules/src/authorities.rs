// SPDX-License-Identifier: AGPL-3.0-only
use std::path::PathBuf;

/// The certificate authorities that this system trusts. The OpenSSL in the program does not know
/// where they are.
pub fn system_authorities() -> Option<PathBuf> {
    let found = openssl_probe::probe().cert_file;
    // The library looks for the file of Linux there.
    let mac = cfg!(target_os = "macos").then(|| PathBuf::from("/etc/ssl/cert.pem"));
    found.or(mac.filter(|file| file.exists()))
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    #[test]
    fn finds_them_on_a_mac() {
        assert!(super::system_authorities().is_some());
    }
}
