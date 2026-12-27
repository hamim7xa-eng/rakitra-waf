// SPDX-License-Identifier: AGPL-3.0-only
//! A certificate authority of its own for the cluster.

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::Write;
use std::net::IpAddr;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::Path;

use openssl::asn1::Asn1Time;
use openssl::bn::{BigNum, MsbOption};
use openssl::ec::{EcGroup, EcKey};
use openssl::error::ErrorStack;
use openssl::hash::MessageDigest;
use openssl::nid::Nid;
use openssl::pkey::{PKey, Private};
use openssl::x509::extension::{
    BasicConstraints, ExtendedKeyUsage, KeyUsage, SubjectAlternativeName,
};
use openssl::x509::{X509, X509NameBuilder};

use crate::ClusterError;

const CA_DAYS: u32 = 3650;
const DAYS: u32 = 825;

/// The common name of a certificate in DER.
pub(crate) fn name_of(der: &[u8]) -> Option<String> {
    let certificate = X509::from_der(der).ok()?;
    let entry = certificate
        .subject_name()
        .entries_by_nid(Nid::COMMONNAME)
        .next()?;
    // A name with a NUL byte in it must not pass for the part before the byte.
    entry
        .data()
        .to_string()
        .ok()
        .filter(|name| !name.contains('\0'))
}

fn key() -> Result<PKey<Private>, ErrorStack> {
    let group = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1)?;
    PKey::from_ec_key(EcKey::generate(&group)?)
}

enum Use<'a> {
    Authority,
    /// Host names and addresses nodes connect to.
    Server(&'a [String]),
    Node,
}

fn certificate(
    name: &str,
    usage: &Use<'_>,
    own: &PKey<Private>,
    issuer: Option<(&X509, &PKey<Private>)>,
) -> Result<X509, ErrorStack> {
    let mut subject = X509NameBuilder::new()?;
    subject.append_entry_by_nid(Nid::COMMONNAME, name)?;
    let subject = subject.build();
    let mut serial = BigNum::new()?;
    serial.rand(128, MsbOption::MAYBE_ZERO, false)?;
    let mut builder = X509::builder()?;
    builder.set_version(2)?;
    builder.set_serial_number(&*serial.to_asn1_integer()?)?;
    builder.set_subject_name(&subject)?;
    builder.set_issuer_name(issuer.map_or(&*subject, |(ca, _)| ca.subject_name()))?;
    builder.set_pubkey(own)?;
    let days = if issuer.is_none() { CA_DAYS } else { DAYS };
    builder.set_not_before(&*Asn1Time::days_from_now(0)?)?;
    builder.set_not_after(&*Asn1Time::days_from_now(days)?)?;
    match usage {
        Use::Authority => {
            builder.append_extension(BasicConstraints::new().critical().ca().build()?)?;
            builder.append_extension(KeyUsage::new().critical().key_cert_sign().build()?)?;
        }
        Use::Server(hosts) => {
            builder.append_extension(ExtendedKeyUsage::new().server_auth().build()?)?;
            let mut names = SubjectAlternativeName::new();
            for host in *hosts {
                if host.parse::<IpAddr>().is_ok() {
                    names.ip(host);
                } else {
                    names.dns(host);
                }
            }
            let context = builder.x509v3_context(issuer.map(|(ca, _)| &**ca), None);
            let names = names.build(&context)?;
            builder.append_extension(names)?;
        }
        Use::Node => {
            builder.append_extension(ExtendedKeyUsage::new().client_auth().build()?)?;
        }
    }
    builder.sign(issuer.map_or(own, |(_, key)| key), MessageDigest::sha256())?;
    Ok(builder.build())
}

fn save(path: &Path, content: &[u8]) -> Result<(), ClusterError> {
    let failed = |error: std::io::Error| ClusterError::File {
        path: path.display().to_string(),
        reason: error.to_string(),
    };
    // Never over an existing file: a new authority would lock every node out.
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(failed)?;
    file.write_all(content).map_err(failed)
}

fn failed(error: ErrorStack) -> ClusterError {
    ClusterError::Connection(format!("certificate: {error}"))
}

/// Makes `ca.crt`, `ca.key`, `server.crt` and `server.key` in a folder. `hosts` are the names and
/// addresses nodes will use to reach the control plane.
pub fn init(folder: &Path, hosts: &[String]) -> Result<(), ClusterError> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)
        .map_err(|error| ClusterError::File {
            path: folder.display().to_string(),
            reason: error.to_string(),
        })?;
    let made = || -> Result<_, ErrorStack> {
        let ca_key = key()?;
        let ca = certificate("Rakitra cluster", &Use::Authority, &ca_key, None)?;
        let server_key = key()?;
        let server = certificate(
            "control-plane",
            &Use::Server(hosts),
            &server_key,
            Some((&ca, &ca_key)),
        )?;
        Ok([
            ("ca.key", ca_key.private_key_to_pem_pkcs8()?),
            ("ca.crt", ca.to_pem()?),
            ("server.key", server_key.private_key_to_pem_pkcs8()?),
            ("server.crt", server.to_pem()?),
        ])
    };
    for (name, content) in made().map_err(failed)? {
        save(&folder.join(name), &content)?;
    }
    Ok(())
}

/// Makes `NAME.crt` and `NAME.key` for a node, signed by the authority in the folder.
pub fn add_node(folder: &Path, name: &str) -> Result<(), ClusterError> {
    let read = |file: &str| {
        let path = folder.join(file);
        fs::read(&path).map_err(|error| ClusterError::File {
            path: path.display().to_string(),
            reason: error.to_string(),
        })
    };
    let (ca, ca_key) = (read("ca.crt")?, read("ca.key")?);
    let made = || -> Result<_, ErrorStack> {
        let ca = X509::from_pem(&ca)?;
        let ca_key = PKey::private_key_from_pem(&ca_key)?;
        let node_key = key()?;
        let node = certificate(name, &Use::Node, &node_key, Some((&ca, &ca_key)))?;
        Ok((node_key.private_key_to_pem_pkcs8()?, node.to_pem()?))
    };
    let (node_key, node) = made().map_err(failed)?;
    save(&folder.join(format!("{name}.key")), &node_key)?;
    save(&folder.join(format!("{name}.crt")), &node)
}
