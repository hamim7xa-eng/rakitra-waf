// SPDX-License-Identifier: AGPL-3.0-only
//! A certificate authority for tests, and a TLS client that trusts it.

use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};

use openssl::asn1::Asn1Time;
use openssl::bn::{BigNum, MsbOption};
use openssl::ec::{EcGroup, EcKey};
use openssl::hash::MessageDigest;
use openssl::nid::Nid;
use openssl::pkey::{PKey, Private};
use openssl::ssl::{SslConnector, SslMethod, SslStream, SslVersion};
use openssl::x509::extension::{BasicConstraints, SubjectAlternativeName};
use openssl::x509::{X509, X509Builder, X509Name, X509NameBuilder};

use crate::harness::connect;

pub struct Authority {
    pub certificate: X509,
    key: PKey<Private>,
}

fn name(name: &str) -> X509Name {
    let mut builder = X509NameBuilder::new().unwrap();
    builder.append_entry_by_text("CN", name).unwrap();
    builder.build()
}

fn builder(subject: &X509Name, key: &PKey<Private>) -> X509Builder {
    let mut serial = BigNum::new().unwrap();
    serial.rand(127, MsbOption::MAYBE_ZERO, false).unwrap();
    let mut builder = X509::builder().unwrap();
    builder.set_version(2).unwrap();
    builder
        .set_serial_number(&serial.to_asn1_integer().unwrap())
        .unwrap();
    builder.set_subject_name(subject).unwrap();
    builder.set_pubkey(key).unwrap();
    builder
        .set_not_before(&Asn1Time::days_from_now(0).unwrap())
        .unwrap();
    builder
        .set_not_after(&Asn1Time::days_from_now(90).unwrap())
        .unwrap();
    builder
}

fn new_key() -> PKey<Private> {
    let group = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1).unwrap();
    PKey::from_ec_key(EcKey::generate(&group).unwrap()).unwrap()
}

impl Authority {
    pub fn new() -> Self {
        let key = new_key();
        let name = name("Rakitra WAF Test CA");
        let mut builder = builder(&name, &key);
        builder.set_issuer_name(&name).unwrap();
        builder
            .append_extension(BasicConstraints::new().critical().ca().build().unwrap())
            .unwrap();
        builder.sign(&key, MessageDigest::sha256()).unwrap();
        Self {
            certificate: builder.build(),
            key,
        }
    }

    /// Writes `<file>.pem` and `<file>.key` for the names, and returns their paths.
    pub fn issue(&self, directory: &Path, file: &str, names: &[&str]) -> (PathBuf, PathBuf) {
        let key = new_key();
        let mut builder = builder(&name(names[0]), &key);
        builder
            .set_issuer_name(self.certificate.subject_name())
            .unwrap();
        let mut alternatives = SubjectAlternativeName::new();
        for name in names {
            alternatives.dns(name);
        }
        let extension = {
            let context = builder.x509v3_context(Some(&self.certificate), None);
            alternatives.build(&context).unwrap()
        };
        builder.append_extension(extension).unwrap();
        builder.sign(&self.key, MessageDigest::sha256()).unwrap();
        let paths = (
            directory.join(format!("{file}.pem")),
            directory.join(format!("{file}.key")),
        );
        std::fs::write(&paths.0, builder.build().to_pem().unwrap()).unwrap();
        std::fs::write(&paths.1, key.private_key_to_pem_pkcs8().unwrap()).unwrap();
        paths
    }

    pub fn write(&self, directory: &Path) -> PathBuf {
        let path = directory.join("ca.pem");
        std::fs::write(&path, self.certificate.to_pem().unwrap()).unwrap();
        path
    }

    pub fn connect(
        &self,
        address: SocketAddr,
        name: &str,
        options: Client,
    ) -> Result<SslStream<TcpStream>, String> {
        let mut builder = SslConnector::builder(SslMethod::tls()).unwrap();
        builder
            .cert_store_mut()
            .add_cert(self.certificate.clone())
            .unwrap();
        builder.set_max_proto_version(options.max_version).unwrap();
        if options.http2 {
            builder.set_alpn_protos(b"\x02h2").unwrap();
        }
        builder
            .build()
            .connect(name, connect(address))
            .map_err(|error| error.to_string())
    }
}

#[derive(Default)]
pub struct Client {
    pub http2: bool,
    pub max_version: Option<SslVersion>,
}
