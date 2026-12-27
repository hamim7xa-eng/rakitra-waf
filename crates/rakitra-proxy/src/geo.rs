// SPDX-License-Identifier: AGPL-3.0-only

use std::net::IpAddr;
use std::path::{Path, PathBuf};

use maxminddb::Reader;
use rakitra_rules::GeoIpConfig;
use serde::Deserialize;

/// Databases that tell the country and network of an address (DT-12). They are supplied by the
/// administrator, because their licenses do not allow shipping them.
#[derive(Default)]
pub(crate) struct Geo {
    config: GeoIpConfig,
    country: Option<Reader<Vec<u8>>>,
    asn: Option<Reader<Vec<u8>>>,
}

/// A database that is in use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeoDatabase {
    /// `country` or `asn`.
    pub kind: &'static str,
    pub path: PathBuf,
    /// What its maker calls it.
    pub name: String,
    /// Seconds since 1970.
    pub built: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Origin {
    pub country: Option<String>,
    pub asn: Option<u32>,
}

#[derive(Deserialize)]
struct CountryRecord {
    country: Option<Country>,
}

#[derive(Deserialize)]
struct Country {
    iso_code: Option<String>,
}

#[derive(Deserialize)]
struct AsnRecord {
    autonomous_system_number: Option<u32>,
}

impl Geo {
    /// Reads the databases into memory.
    pub fn load(config: &GeoIpConfig) -> Result<Self, String> {
        Ok(Self {
            config: config.clone(),
            country: config.country.as_deref().map(open).transpose()?,
            asn: config.asn.as_deref().map(open).transpose()?,
        })
    }

    pub fn databases(&self) -> Vec<GeoDatabase> {
        let describe = |kind, path: &Option<PathBuf>, reader: &Option<Reader<Vec<u8>>>| {
            let metadata = reader.as_ref()?.metadata();
            Some(GeoDatabase {
                kind,
                path: path.clone()?,
                name: metadata.database_type.clone(),
                built: metadata.build_epoch,
            })
        };
        let country = describe("country", &self.config.country, &self.country);
        let asn = describe("asn", &self.config.asn, &self.asn);
        country.into_iter().chain(asn).collect()
    }

    /// Addresses that are not in the databases have no origin, which `only_countries` refuses.
    pub fn origin(&self, ip: IpAddr) -> Origin {
        let ip = ip.to_canonical();
        let country = self.country.as_ref().and_then(|reader| {
            let record: CountryRecord = reader.lookup(ip).ok()?.decode().ok()??;
            record.country?.iso_code
        });
        let asn = self.asn.as_ref().and_then(|reader| {
            let record: AsnRecord = reader.lookup(ip).ok()?.decode().ok()??;
            record.autonomous_system_number
        });
        Origin { country, asn }
    }
}

fn open(path: &Path) -> Result<Reader<Vec<u8>>, String> {
    std::fs::read(path)
        .map_err(|error| error.to_string())
        .and_then(|bytes| Reader::from_source(bytes).map_err(|error| error.to_string()))
        .map_err(|error| format!("geoip {}: {error}", path.display()))
}

/// Checks that a file is a database that knows countries (`country`) or networks (`asn`).
pub fn check_database(kind: &str, path: &Path) -> Result<(), String> {
    /// Entries without the wanted value, before it is certain that it is another kind.
    const EXAMINED: usize = 10_000;
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let reader = Reader::from_source(bytes).map_err(|_| "not an MMDB database")?;
    let networks = reader.networks(Default::default());
    let networks = networks.map_err(|error| error.to_string())?;
    for found in networks.take(EXAMINED) {
        let found = found.map_err(|error| format!("the database is damaged: {error}"))?;
        let known = if kind == "country" {
            let record = found.decode::<CountryRecord>().ok().flatten();
            let country = record.and_then(|record| record.country);
            country.is_some_and(|country| country.iso_code.is_some())
        } else {
            let record = found.decode::<AsnRecord>().ok().flatten();
            record.is_some_and(|record| record.autonomous_system_number.is_some())
        };
        if known {
            return Ok(());
        }
    }
    Err(if kind == "country" {
        "this database has no country data"
    } else {
        "this database has no ASN data"
    }
    .into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes a database in which `10.0.0.0/8` has the given record, in the format described at
    /// <https://maxmind.github.io/MaxMind-DB/>. Real databases cannot be part of this repository.
    fn database(record: &[u8]) -> Vec<u8> {
        const PREFIX: [u8; 8] = [0, 0, 0, 0, 1, 0, 1, 0];
        let nodes = 8u32;
        let mut bytes = Vec::new();
        for (index, bit) in (0u32..).zip(PREFIX) {
            let next = if index + 1 == nodes {
                nodes + 16
            } else {
                index + 1
            };
            let children = if bit == 0 {
                [next, nodes]
            } else {
                [nodes, next]
            };
            for child in children {
                bytes.extend_from_slice(&child.to_be_bytes()[1..]);
            }
        }
        bytes.extend_from_slice(&[0; 16]);
        bytes.extend_from_slice(record);
        bytes.extend_from_slice(b"\xab\xcd\xefMaxMind.com");
        bytes.push(0xe0 | 9);
        for (name, value) in [
            ("node_count", &[0xc1, 8][..]),
            ("record_size", &[0xa1, 24]),
            ("ip_version", &[0xa1, 4]),
            ("binary_format_major_version", &[0xa1, 2]),
            ("binary_format_minor_version", &[0xa0]),
            ("build_epoch", &[0x01, 0x02, 1]),
            ("database_type", b"\x44Test"),
            ("languages", &[0x00, 0x04]),
            ("description", &[0xe0]),
        ] {
            text(&mut bytes, name);
            bytes.extend_from_slice(value);
        }
        bytes
    }

    fn text(bytes: &mut Vec<u8>, value: &str) {
        let length = u8::try_from(value.len()).unwrap();
        if length < 29 {
            bytes.push(0x40 | length);
        } else {
            bytes.extend_from_slice(&[0x40 | 29, length - 29]);
        }
        bytes.extend_from_slice(value.as_bytes());
    }

    #[test]
    fn reads_country_and_network() {
        let mut country = vec![0xe1];
        text(&mut country, "country");
        country.push(0xe1);
        text(&mut country, "iso_code");
        text(&mut country, "ID");
        let mut asn = vec![0xe1];
        text(&mut asn, "autonomous_system_number");
        asn.extend_from_slice(&[0xc2, 0xfb, 0xf0]);

        let directory = std::env::temp_dir().join(format!("rwaf-geo-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let config = GeoIpConfig {
            country: Some(directory.join("country.mmdb")),
            asn: Some(directory.join("asn.mmdb")),
        };
        std::fs::write(directory.join("country.mmdb"), database(&country)).unwrap();
        std::fs::write(directory.join("asn.mmdb"), database(&asn)).unwrap();
        let geo = Geo::load(&config).unwrap();
        let known = Origin {
            country: Some("ID".into()),
            asn: Some(64496),
        };
        assert_eq!(geo.origin("10.1.2.3".parse().unwrap()), known);
        assert_eq!(geo.origin("::ffff:10.1.2.3".parse().unwrap()), known);
        assert_eq!(geo.origin("192.0.2.1".parse().unwrap()), Origin::default());

        let databases = geo.databases();
        assert_eq!(databases[0].kind, "country");
        assert_eq!(
            (databases[1].name.as_str(), databases[1].built),
            ("Test", 1)
        );
        for (kind, file, fits) in [
            ("country", "country.mmdb", true),
            ("asn", "asn.mmdb", true),
            ("country", "asn.mmdb", false),
            ("asn", "country.mmdb", false),
        ] {
            let result = check_database(kind, &directory.join(file));
            assert_eq!(result.is_ok(), fits, "{kind} {file} {result:?}");
        }

        std::fs::write(directory.join("asn.mmdb"), b"not a database").unwrap();
        assert!(Geo::load(&config).is_err());
        assert!(check_database("asn", &directory.join("asn.mmdb")).is_err());
        std::fs::remove_dir_all(directory).unwrap();
    }
}
