// SPDX-License-Identifier: AGPL-3.0-only

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use rakitra_engine::{Detector, Inspection, Match, Source};

/// Detects addresses that make the application call itself, its network, or a cloud metadata
/// service. Links to the site itself are accepted, since it may run on a private address.
///
/// Host names that resolve to a private address cannot be recognized without a lookup.
pub struct Ssrf;

impl Detector for Ssrf {
    fn inspect(&self, input: &Inspection<'_>) -> Result<Option<Match>, String> {
        let own = input
            .request
            .header("host")
            .map(|host| host_name(host).to_ascii_lowercase());
        input.find(&[Source::Query, Source::Body], |_, value| {
            is_internal(value, own.as_deref())
        })
    }
}

fn is_internal(value: &[u8], own: Option<&[u8]>) -> bool {
    let value = value.trim_ascii();
    let start = value.get(..value.len().min(32)).unwrap_or_default();
    let lower = start.to_ascii_lowercase();
    // `jar:` and `url:` wrap another address.
    let wrapper = ["jar:", "url:"]
        .iter()
        .find(|prefix| lower.starts_with(prefix.as_bytes()))
        .map_or(0, |prefix| prefix.len());
    let (value, lower) = (&value[wrapper..], &lower[wrapper..]);
    let schemes = [
        "gopher:", "dict:", "ldap:", "ldaps:", "tftp:", "netdoc:", "sftp:", "rmi:",
    ];
    if schemes.iter().any(|scheme| {
        lower.starts_with(scheme.as_bytes()) && lower[scheme.len()..].starts_with(b"//")
    }) {
        return true;
    }
    let address = ["http:", "https:", "ftp:", "ws:", "wss:"]
        .iter()
        .find(|scheme| lower.starts_with(scheme.as_bytes()))
        .map(|scheme| &value[scheme.len()..])
        .or_else(|| value.starts_with(b"//").then_some(value));
    let Some(address) = address else {
        return false;
    };
    // Clients accept any number of slashes, and backslashes too.
    let slashes = address
        .iter()
        .take_while(|byte| matches!(byte, b'/' | b'\\'))
        .count();
    let address = &address[slashes..];
    let end = address
        .iter()
        .position(|byte| {
            matches!(byte, b'/' | b'\\' | b'?' | b'#' | b'!') || byte.is_ascii_whitespace()
        })
        .unwrap_or(address.len());
    let authority = &address[..end];
    let host = match authority.iter().rposition(|byte| *byte == b'@') {
        Some(index) => &authority[index + 1..],
        None => authority,
    };
    let host = host_name(host).to_ascii_lowercase();
    if own.is_some_and(|own| own == host) {
        return false;
    }
    is_internal_host(&host)
}

/// Removes the port and the brackets of an IPv6 address.
fn host_name(host: &[u8]) -> &[u8] {
    if let Some(rest) = host.strip_prefix(b"[") {
        let end = rest.iter().position(|b| *b == b']').unwrap_or(rest.len());
        return &rest[..end];
    }
    let end = host.iter().position(|b| *b == b':').unwrap_or(host.len());
    &host[..end]
}

fn is_internal_host(host: &[u8]) -> bool {
    let Ok(host) = std::str::from_utf8(host) else {
        return false;
    };
    let host = host.trim_end_matches('.');
    if let Ok(ip) = host.parse::<Ipv6Addr>() {
        return is_internal_ip(IpAddr::V6(ip));
    }
    if let Some(ip) = lenient_ipv4(host) {
        return is_internal_ip(IpAddr::V4(ip));
    }
    // Services that resolve a name to the address written in it.
    for service in [".nip.io", ".xip.io", ".sslip.io"] {
        if let Some(name) = host.strip_suffix(service) {
            let numbers: Vec<_> = name.split(['.', '-']).collect();
            return numbers.windows(4).any(|part| {
                lenient_ipv4(&part.join(".")).is_some_and(|ip| is_internal_ip(ip.into()))
            });
        }
    }
    matches!(
        host,
        "localhost"
            | "localtest.me"
            | "lvh.me"
            | "metadata"
            | "instance-data"
            | "ip6-localhost"
            | "host.docker.internal"
            | "kubernetes.default.svc"
    ) || [
        ".localhost",
        ".localtest.me",
        ".lvh.me",
        ".internal",
        ".cluster.local",
    ]
    .iter()
    .any(|suffix| host.ends_with(suffix))
}

fn is_internal_ip(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => {
            let [first, second, ..] = ip.octets();
            ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                || first == 0
                || (first == 100 && (64..128).contains(&second))
        }
        IpAddr::V6(ip) => {
            ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_unique_local()
                || ip.is_unicast_link_local()
                || ip.to_ipv4().is_some_and(|ip| is_internal_ip(ip.into()))
        }
    }
}

/// Reads the forms `inet_aton` accepts: `127.1`, `0x7f.0.0.1`, `017700000001`, `2130706433`.
fn lenient_ipv4(host: &str) -> Option<Ipv4Addr> {
    let parts: Vec<_> = host.split('.').collect();
    if parts.len() > 4 {
        return None;
    }
    let mut address = 0u32;
    for (index, part) in parts.iter().enumerate() {
        let number = if let Some(digits) = part.strip_prefix("0x") {
            u32::from_str_radix(digits, 16).ok()?
        } else if part.len() > 1 && part.starts_with('0') {
            u32::from_str_radix(part, 8).ok()?
        } else {
            part.parse().ok()?
        };
        let remaining = u32::try_from(4 - index).ok()?;
        if index + 1 == parts.len() {
            // The last number fills all bytes that are left.
            if remaining < 4 && number >> (8 * remaining) != 0 {
                return None;
            }
            address |= number;
        } else {
            if number > 255 {
                return None;
            }
            address |= number << (8 * (remaining - 1));
        }
    }
    Some(address.into())
}

#[cfg(test)]
mod tests {
    use rakitra_engine::Request;

    use super::*;
    use crate::testing::{check, request};

    #[test]
    fn detects_internal_addresses() {
        check(
            &Ssrf,
            true,
            &[
                "http://127.0.0.1/admin",
                "http://localhost:8080",
                "https://10.0.0.5",
                "http://192.168.1.1/",
                "http://169.254.169.254/latest/meta-data/",
                "http://metadata.google.internal/",
                "http://[::1]/",
                "http://[::ffff:127.0.0.1]/",
                "http://[::ffff:a9fe:a9fe]/",
                "http://2130706433/",
                "http://0x7f000001/",
                "http://0177.0.0.1/",
                "http://127.1/",
                "http://0/",
                "http://example.com@127.0.0.1/",
                "http:\\\\127.0.0.1\\",
                "http:127.0.0.1",
                "//127.0.0.1/x",
                "http://127.0.0.1.nip.io/",
                "gopher://x:25/_HELO",
                "dict://x:11211/stat",
                "jar:http://127.0.0.1!/x",
            ],
        );
    }

    #[test]
    fn accepts_public_addresses() {
        check(
            &Ssrf,
            false,
            &[
                "https://example.com/",
                "http://8.8.8.8/",
                "https://example.com/?next=http://x",
                "http://172.32.0.1/",
                "127.0.0.1",
                "see http://localhost for details",
                "//cdn.example.com/x.js",
                "https://internal.example.com/",
                "http://1.2.3.4.5/",
                "",
            ],
        );
    }

    #[test]
    fn accepts_links_to_the_site_itself() {
        let headers = [("host", &b"192.168.1.10:8080"[..])];
        let target = |query: &'static [u8]| {
            request(
                &Ssrf,
                &Request {
                    path: b"/login",
                    query: Some(query),
                    headers: &headers,
                    ..Request::default()
                },
            )
        };
        assert!(!target(b"next=http://192.168.1.10:8080/home"));
        assert!(target(b"next=http://192.168.1.11/home"));
    }
}
