// SPDX-License-Identifier: AGPL-3.0-only
//! Signed updates (OP-23, SC-06).
//!
//! A package is one file, so that it can be carried to a server without network: `RKWAFUP1`, the
//! manifest, its signature, and the program compressed with gzip. The signature is ECDSA P-256
//! with SHA-256 over the manifest, which holds the hash of the program. `openssl dgst -sha256
//! -sign` makes such signatures.
//!
//! The key to verify with is built into the program. It never comes from the configuration, which
//! the panel can change, because whoever chooses the key chooses what runs.
//!
//! The service only puts a verified package next to its database. `root` installs it at the next
//! start, and checks everything again. `root` writes nothing in folders of the service.

use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use openssl::hash::MessageDigest;
use openssl::pkey::{Id, PKey, Private, Public};
use openssl::sign::{Signer, Verifier};
use rakitra_client::UpdateInfo;
use rakitra_rules::Config;
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const MAGIC: &[u8; 8] = b"RKWAFUP1";
/// Largest package and largest program. Far above what is needed, but a bound.
pub(crate) const MAX_PACKAGE: usize = 128 * 1024 * 1024;
const MAX_BINARY: u64 = 512 * 1024 * 1024;
const MAX_MANIFEST: usize = 64 * 1024;
/// Where a package waits, next to the database.
const WAITING: &str = "updates/pending.rkpkg";

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
/// The public key in PEM, given when the program was built.
const BUILT_IN: Option<&str> = option_env!("RAKITRA_WAF_RELEASE_KEY");

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub version: String,
    /// For example `linux-x86_64`.
    pub target: String,
    /// Of the program, in hex.
    pub sha256: String,
    pub size: u64,
    pub notes: String,
}

impl Manifest {
    pub(crate) fn info(&self) -> UpdateInfo {
        UpdateInfo {
            version: self.version.clone(),
            notes: self.notes.clone(),
            bytes: self.size,
        }
    }
}

/// What a server with releases gives at `<url>/<target>.json`.
#[derive(Debug, Serialize, Deserialize)]
pub struct Index {
    /// The manifest, exactly as it was signed.
    pub manifest: String,
    /// In base64.
    pub signature: String,
    /// Name of the package next to this index.
    pub file: String,
}

pub fn target() -> String {
    // The static build has its own packages, so that an update never swaps it for one that
    // needs the C library of the system.
    let libc = if cfg!(target_env = "musl") {
        "-musl"
    } else {
        ""
    };
    format!("{}-{}{libc}", std::env::consts::OS, std::env::consts::ARCH)
}

/// The key that releases have to be signed with. `None` when this program was built without one,
/// and then it installs nothing.
pub(crate) fn trusted_key() -> Option<PKey<Public>> {
    // Only for tests, which cannot build the program again with their own key.
    #[cfg(debug_assertions)]
    if let Some(file) = std::env::var_os("RAKITRA_WAF_RELEASE_KEY_FILE")
        && let Ok(pem) = fs::read(file)
    {
        return PKey::public_key_from_pem(&pem).ok();
    }
    PKey::public_key_from_pem(BUILT_IN?.as_bytes()).ok()
}

fn required_key() -> Result<PKey<Public>, String> {
    trusted_key().ok_or_else(|| {
        "this program was built without a release key, so it cannot check updates".into()
    })
}

fn verify(key: &PKey<Public>, manifest: &[u8], signature: &[u8]) -> Result<Manifest, String> {
    let wrong = || "the package signature does not match the release key".to_owned();
    if key.id() != Id::EC {
        return Err(wrong());
    }
    let mut verifier = Verifier::new(MessageDigest::sha256(), key).map_err(|_| wrong())?;
    let good = verifier.verify_oneshot(signature, manifest);
    if !good.unwrap_or(false) {
        return Err(wrong());
    }
    let manifest: Manifest = serde_json::from_slice(manifest)
        .map_err(|error| format!("unrecognized package contents: {error}"))?;
    if manifest.target != target() {
        return Err(format!(
            "this package is for {}, this server is {}",
            manifest.target,
            target()
        ));
    }
    Ok(manifest)
}

/// The manifest in an index, when its signature is right.
pub(crate) fn read_index(index: &Index) -> Result<Manifest, String> {
    let signature = STANDARD
        .decode(index.signature.trim())
        .map_err(|_| "the signature cannot be read".to_owned())?;
    verify(&required_key()?, index.manifest.as_bytes(), &signature)
}

pub(crate) fn is_newer(version: &str) -> bool {
    match (Version::parse(version), Version::parse(CURRENT)) {
        (Ok(found), Ok(current)) => found > current,
        _ => false,
    }
}

fn newer(manifest: &Manifest) -> Result<(), String> {
    if is_newer(&manifest.version) {
        return Ok(());
    }
    Err(format!(
        "the package holds version {}, which is not newer than {CURRENT}",
        manifest.version
    ))
}

fn take<'a>(input: &mut &'a [u8], length: usize) -> Result<&'a [u8], String> {
    if input.len() < length {
        return Err("the package is truncated".into());
    }
    let (first, rest) = input.split_at(length);
    *input = rest;
    Ok(first)
}

/// The manifest of a package with a right signature, and the compressed program after it.
/// `package` may be only the beginning of one.
fn header(package: &[u8]) -> Result<(Manifest, &[u8]), String> {
    let key = required_key()?;
    let mut input = package;
    if take(&mut input, MAGIC.len())? != MAGIC {
        return Err("this is not a Rakitra WAF update package".into());
    }
    let length = take(&mut input, 4)?;
    let length =
        u32::from_be_bytes(length.try_into().map_err(|_| "the package is truncated")?) as usize;
    if length > MAX_MANIFEST {
        return Err("the package is damaged".into());
    }
    let manifest = take(&mut input, length)?;
    let length = take(&mut input, 2)?;
    let length = u16::from_be_bytes(length.try_into().map_err(|_| "the package is truncated")?);
    let signature = take(&mut input, usize::from(length))?;
    Ok((verify(&key, manifest, signature)?, input))
}

/// The manifest of a package, and the program in it, when everything about it is right.
pub(crate) fn open(package: &[u8]) -> Result<(Manifest, Vec<u8>), String> {
    if package.len() > MAX_PACKAGE {
        return Err("the package is too large".into());
    }
    // Nothing of the package is unpacked before the signature was checked.
    let (manifest, input) = header(package)?;
    if manifest.size > MAX_BINARY {
        return Err("the package is damaged".into());
    }
    let mut binary = Vec::new();
    GzDecoder::new(input)
        .take(manifest.size + 1)
        .read_to_end(&mut binary)
        .map_err(|_| "the program inside the package is damaged".to_owned())?;
    if binary.len() as u64 != manifest.size || hex(&Sha256::digest(&binary)) != manifest.sha256 {
        return Err("the program inside the package is not the one that was signed".into());
    }
    Ok((manifest, binary))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Makes a package and the index for it. `key` is the private key in PEM.
pub fn pack(
    binary: &[u8],
    version: &str,
    target: &str,
    notes: &str,
    key: &[u8],
) -> Result<(Vec<u8>, Index), String> {
    Version::parse(version).map_err(|error| format!("version {version}: {error}"))?;
    let failed = |error: openssl::error::ErrorStack| error.to_string();
    let key: PKey<Private> = PKey::private_key_from_pem(key).map_err(failed)?;
    if key.id() != Id::EC {
        return Err("the release key must be ECDSA P-256".into());
    }
    let manifest = serde_json::to_string(&Manifest {
        version: version.into(),
        target: target.into(),
        sha256: hex(&Sha256::digest(binary)),
        size: binary.len() as u64,
        notes: notes.into(),
    })
    .map_err(|error| error.to_string())?;
    let mut signer = Signer::new(MessageDigest::sha256(), &key).map_err(failed)?;
    let signature = signer
        .sign_oneshot_to_vec(manifest.as_bytes())
        .map_err(failed)?;
    let too_long = |_| "the release notes are too long".to_owned();
    if manifest.len() > MAX_MANIFEST {
        return Err("the release notes are too long".into());
    }
    let mut package = MAGIC.to_vec();
    package.extend(
        u32::try_from(manifest.len())
            .map_err(too_long)?
            .to_be_bytes(),
    );
    package.extend(manifest.as_bytes());
    package.extend(
        u16::try_from(signature.len())
            .map_err(too_long)?
            .to_be_bytes(),
    );
    package.extend(&signature);
    let mut compressed = GzEncoder::new(package, Compression::default());
    compressed
        .write_all(binary)
        .map_err(|error| error.to_string())?;
    let package = compressed.finish().map_err(|error| error.to_string())?;
    if package.len() > MAX_PACKAGE {
        return Err("the package is too large".into());
    }
    let index = Index {
        manifest,
        signature: STANDARD.encode(signature),
        file: format!("rakitra-waf-{version}-{target}.rkpkg"),
    };
    Ok((package, index))
}

fn reason(path: &Path, error: impl std::fmt::Display) -> String {
    format!("{}: {error}", path.display())
}

/// Reads a package, and never more than one may have.
pub(crate) fn read_package(file: &Path) -> Result<Vec<u8>, String> {
    let regular = fs::metadata(file).map_err(|error| reason(file, error))?;
    if !regular.is_file() {
        return Err(reason(file, "not a regular file"));
    }
    let mut bytes = Vec::new();
    File::open(file)
        .and_then(|input| input.take(MAX_PACKAGE as u64 + 1).read_to_end(&mut bytes))
        .map_err(|error| reason(file, error))?;
    if bytes.len() > MAX_PACKAGE {
        return Err(reason(file, "the package is too large"));
    }
    Ok(bytes)
}

/// Keeps a verified package for the next start.
pub(crate) fn stage(data: &Path, package: &[u8]) -> Result<Manifest, String> {
    let (manifest, _) = open(package)?;
    newer(&manifest)?;
    let waiting = data.join(WAITING);
    if let Some(folder) = waiting.parent() {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(folder)
            .map_err(|error| reason(folder, error))?;
    }
    write_replacing(&waiting, package, 0o600)?;
    Ok(manifest)
}

/// The package that waits for a start. Only its signed beginning is read, because this is asked
/// often; the program in it is checked when it is staged and again when it is installed.
pub(crate) fn pending(data: &Path) -> Option<Manifest> {
    let mut start = Vec::new();
    let file = File::open(data.join(WAITING)).ok()?;
    file.take(MAX_MANIFEST as u64 + 2048)
        .read_to_end(&mut start)
        .ok()?;
    header(&start).ok().map(|(manifest, _)| manifest)
}

/// Removes a package that is not newer anymore, because it was installed. Returns its version.
pub(crate) fn installed(data: &Path) -> Option<String> {
    let manifest = pending(data)?;
    if is_newer(&manifest.version) {
        return None;
    }
    fs::remove_file(data.join(WAITING)).ok()?;
    (manifest.version == CURRENT).then_some(manifest.version)
}

/// `false` when nothing was waiting.
pub(crate) fn cancel(data: &Path) -> Result<bool, String> {
    let waiting = data.join(WAITING);
    match fs::remove_file(&waiting) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(reason(&waiting, error)),
    }
}

/// Writes a new file and then gives it the name, so that there is always a whole one.
fn write_replacing(path: &Path, content: &[u8], mode: u32) -> Result<(), String> {
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let _ = fs::remove_file(&part);
    let written = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(&part)
        .and_then(|mut file| {
            file.write_all(content)?;
            // Not less than asked because of the umask.
            file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(mode))?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&part, path));
    written.map_err(|error| {
        let _ = fs::remove_file(&part);
        reason(path, error)
    })
}

/// The program as it was before the last installation.
pub fn previous(program: &Path) -> PathBuf {
    let mut name = program.as_os_str().to_owned();
    name.push(".previous");
    PathBuf::from(name)
}

/// Where the hash of a program that was rolled back is kept, next to the program.
fn refused(program: &Path) -> PathBuf {
    let mut name = program.as_os_str().to_owned();
    name.push(".refused");
    PathBuf::from(name)
}

/// Does nothing when the program already is the one in the package, so that the previous one
/// stays what it was.
fn replace(program: &Path, binary: &[u8]) -> Result<bool, String> {
    let present = fs::read(program).map_err(|error| reason(program, error))?;
    if present == binary {
        return Ok(false);
    }
    write_replacing(&previous(program), &present, 0o755)?;
    write_replacing(program, binary, 0o755)?;
    Ok(true)
}

/// Replaces the program with the one in the package, and keeps the present one.
pub fn install(package: &Path, program: &Path) -> Result<UpdateInfo, String> {
    let (manifest, binary) = open(&read_package(package)?)?;
    newer(&manifest)?;
    replace(program, &binary)?;
    // A person asked for it, so an earlier roll back does not count anymore.
    let _ = fs::remove_file(refused(program));
    Ok(manifest.info())
}

/// Installs what the service prepared, if anything. Called by `root` before the service starts.
/// `None` when there is nothing to do.
pub fn install_staged(config: &Path, program: &Path) -> Result<Option<UpdateInfo>, String> {
    let config = Config::read(config).and_then(|text| Config::parse(&text));
    // Without a usable configuration the start fails anyway, with a better message.
    let Ok(config) = config else { return Ok(None) };
    let waiting = crate::backup::data_folder(&config)?.join(WAITING);
    if !waiting.exists() {
        return Ok(None);
    }
    let (manifest, binary) = open(&read_package(&waiting)?)?;
    // The service removes it when it runs.
    if !is_newer(&manifest.version) {
        return Ok(None);
    }
    // Not again at the next start what someone rolled back.
    let rolled_back = fs::read_to_string(refused(program)).ok();
    if rolled_back.is_some_and(|hash| hash == manifest.sha256) {
        return Err(format!(
            "version {} was rolled back before. Cancel it, or install it with `update install`",
            manifest.version
        ));
    }
    Ok(replace(program, &binary)?.then(|| manifest.info()))
}

/// Puts the previous program back. `running` may be the previous one itself, which still works
/// when the new one does not.
pub fn roll_back(running: &Path) -> Result<PathBuf, String> {
    let name = running.as_os_str().to_string_lossy().into_owned();
    let program = PathBuf::from(name.strip_suffix(".previous").unwrap_or(&name));
    let old = previous(&program);
    let content = fs::read(&old).map_err(|error| reason(&old, error))?;
    let left = fs::read(&program).map_err(|error| reason(&program, error))?;
    write_replacing(&program, &content, 0o755)?;
    write_replacing(
        &refused(&program),
        hex(&Sha256::digest(&left)).as_bytes(),
        0o644,
    )?;
    Ok(program)
}

#[cfg(test)]
mod tests {
    use openssl::ec::{EcGroup, EcKey};
    use openssl::nid::Nid;

    use super::*;

    fn keys() -> (Vec<u8>, PKey<Public>) {
        let group = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1).unwrap();
        let key = PKey::from_ec_key(EcKey::generate(&group).unwrap()).unwrap();
        let public = key.public_key_to_pem().unwrap();
        let private = key.private_key_to_pem_pkcs8().unwrap();
        (private, PKey::public_key_from_pem(&public).unwrap())
    }

    #[test]
    fn only_what_was_signed_is_accepted() {
        let (private, public) = keys();
        let (package, index) = pack(b"program", "9.0.0", &target(), "new", &private).unwrap();
        let signature = STANDARD.decode(&index.signature).unwrap();
        let manifest = verify(&public, index.manifest.as_bytes(), &signature).unwrap();
        assert_eq!(manifest.version, "9.0.0");
        assert!(package.starts_with(MAGIC));
        // Another key, or a changed manifest.
        let (_, other) = keys();
        assert!(verify(&other, index.manifest.as_bytes(), &signature).is_err());
        let changed = index.manifest.replace("9.0.0", "9.9.9");
        assert!(verify(&public, changed.as_bytes(), &signature).is_err());
    }

    #[test]
    fn installing_again_keeps_the_previous_program() {
        let folder = std::env::temp_dir().join(format!("rwaf-replace-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let program = folder.join("program");
        fs::write(&program, "old").unwrap();
        assert!(replace(&program, b"new").unwrap());
        // As when the new one did not start and systemd tries again.
        assert!(!replace(&program, b"new").unwrap());
        assert_eq!(fs::read(previous(&program)).unwrap(), b"old");
        roll_back(&program).unwrap();
        assert_eq!(fs::read(&program).unwrap(), b"old");
        let hash = hex(&Sha256::digest(b"new"));
        assert_eq!(fs::read_to_string(refused(&program)).unwrap(), hash);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn only_newer_versions_are_installed() {
        assert!(is_newer("9.0.0"));
        assert!(!is_newer(CURRENT));
        assert!(!is_newer("0.0.1"));
        assert!(!is_newer("not a version"));
    }
}
