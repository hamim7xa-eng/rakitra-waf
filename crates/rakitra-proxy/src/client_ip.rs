// SPDX-License-Identifier: AGPL-3.0-only

use std::net::{IpAddr, SocketAddr};

use http::HeaderMap;
use rakitra_rules::ClientIpConfig;

/// Address of the client. Headers only count when the connection comes from a trusted proxy.
/// The list is read from the right, because each proxy appends the address it saw, and
/// everything left of the first untrusted address could be made up by the client.
pub(crate) fn resolve(peer: IpAddr, headers: &HeaderMap, config: &ClientIpConfig) -> IpAddr {
    let mut client = peer.to_canonical();
    if !is_trusted(client, config) {
        return client;
    }
    let values: Vec<_> = headers.get_all(config.header.as_str()).iter().collect();
    for value in values.into_iter().rev() {
        let Ok(value) = value.to_str() else {
            return client;
        };
        for entry in value.rsplit(',') {
            let Some(address) = parse(entry.trim()) else {
                return client;
            };
            client = address;
            if !is_trusted(client, config) {
                return client;
            }
        }
    }
    client
}

pub(crate) fn is_trusted(address: IpAddr, config: &ClientIpConfig) -> bool {
    config
        .trusted_proxies
        .iter()
        .any(|network| network.contains(&address))
}

fn parse(entry: &str) -> Option<IpAddr> {
    entry
        .parse::<IpAddr>()
        .or_else(|_| entry.parse::<SocketAddr>().map(|address| address.ip()))
        .ok()
        .map(|address| address.to_canonical())
}

/// Headers that applications commonly believe about the client. All are removed, and only the
/// ones Rakitra WAF determined itself are added again.
pub(crate) fn is_forwarding_header(name: &str, config: &ClientIpConfig) -> bool {
    const NAMES: [&str; 13] = [
        "cf-connecting-ip",
        "client-ip",
        "fastly-client-ip",
        "forwarded",
        "true-client-ip",
        "x-client-ip",
        "x-cluster-client-ip",
        "x-forwarded",
        "x-forwarded-for",
        "x-forwarded-host",
        "x-forwarded-port",
        "x-forwarded-proto",
        "x-real-ip",
    ];
    let name = name.replace('_', "-");
    NAMES.contains(&name.as_str()) || name.eq_ignore_ascii_case(&config.header)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolved(peer: &str, header: &[&'static str]) -> String {
        let config = ClientIpConfig {
            trusted_proxies: vec!["10.0.0.0/8".parse().unwrap()],
            ..Default::default()
        };
        let mut headers = HeaderMap::new();
        for value in header {
            headers.append("x-forwarded-for", value.parse().unwrap());
        }
        resolve(peer.parse().unwrap(), &headers, &config).to_string()
    }

    #[test]
    fn ignores_headers_from_untrusted_peers() {
        assert_eq!(resolved("203.0.113.9", &["1.1.1.1"]), "203.0.113.9");
    }

    #[test]
    fn takes_the_last_address_no_proxy_vouches_for() {
        assert_eq!(
            resolved("10.0.0.1", &["6.6.6.6, 203.0.113.9"]),
            "203.0.113.9"
        );
        assert_eq!(
            resolved("10.0.0.1", &["6.6.6.6, 203.0.113.9, 10.0.0.2"]),
            "203.0.113.9"
        );
        assert_eq!(
            resolved("10.0.0.1", &["6.6.6.6", "203.0.113.9"]),
            "203.0.113.9"
        );
        assert_eq!(
            resolved("::ffff:10.0.0.1", &["203.0.113.9:5000"]),
            "203.0.113.9"
        );
        assert_eq!(resolved("10.0.0.1", &["[2001:db8::1]:5000"]), "2001:db8::1");
    }

    #[test]
    fn stops_at_garbage() {
        assert_eq!(
            resolved("10.0.0.1", &["203.0.113.9, unknown, 10.0.0.2"]),
            "10.0.0.2"
        );
        assert_eq!(resolved("10.0.0.1", &[]), "10.0.0.1");
    }
}
