// SPDX-License-Identifier: AGPL-3.0-only
//! Making a release: its signing key, and signed update packages (SC-06).

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use anyhow::{Context, Result, anyhow};
use openssl::ec::{EcGroup, EcKey};
use openssl::nid::Nid;
use openssl::pkey::PKey;

/// A file that was not there, with `mode`.
fn new_file(path: &Path, mode: u32, content: &[u8]) -> Result<()> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(path)
        .and_then(|mut file| file.write_all(content))
        .with_context(|| format!("cannot create {}", path.display()))
}

/// The private key stays with whoever releases. The public one is given to the build.
pub fn release_key(directory: &Path) -> Result<()> {
    fs::create_dir_all(directory)?;
    let group = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1)?;
    let key = PKey::from_ec_key(EcKey::generate(&group)?)?;
    let private = directory.join("release.key");
    let public = directory.join("release.pub");
    new_file(&private, 0o600, &key.private_key_to_pem_pkcs8()?)?;
    new_file(&public, 0o644, &key.public_key_to_pem()?)?;
    println!(
        "Secret key: {}. Keep it outside the repository and off the server.",
        private.display()
    );
    println!(
        "Build a release with: RAKITRA_WAF_RELEASE_KEY=\"$(cat {})\" cargo build --release",
        public.display()
    );
    Ok(())
}

pub fn package(
    binary: &Path,
    version: &str,
    target: &str,
    notes: Option<&Path>,
    key: &Path,
    out: &Path,
) -> Result<()> {
    let read = |path: &Path| fs::read(path).with_context(|| path.display().to_string());
    let notes = match notes {
        Some(path) => fs::read_to_string(path).with_context(|| path.display().to_string())?,
        None => String::new(),
    };
    let (package, index) =
        rakitra_control::pack_update(&read(binary)?, version, target, notes.trim(), &read(key)?)
            .map_err(|error| anyhow!(error))?;
    fs::create_dir_all(out)?;
    let file = out.join(&index.file);
    new_file(&file, 0o644, &package)?;
    // What a server looks at for its target. It points at the newest one.
    let latest = out.join(format!("{target}.json"));
    fs::write(&latest, serde_json::to_vec_pretty(&index)?)?;
    println!("{}\n{}", file.display(), latest.display());
    Ok(())
}
