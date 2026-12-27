// SPDX-License-Identifier: AGPL-3.0-only

use std::net::IpAddr;

/// Where an application runs: `host:port`, `http://host[:port]` or `https://host[:port]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpstreamAddress {
    pub tls: bool,
    /// Host name or IP address, without brackets.
    pub host: String,
    pub port: u16,
}

impl UpstreamAddress {
    pub fn parse(value: &str) -> Option<Self> {
        let (tls, default_port, rest) = if let Some(rest) = value.strip_prefix("https://") {
            (true, Some(443), rest)
        } else if let Some(rest) = value.strip_prefix("http://") {
            (false, Some(80), rest)
        } else {
            (false, None, value)
        };
        let (host, port) = match rest.strip_prefix('[') {
            Some(rest) => {
                let (host, port) = rest.split_once(']')?;
                host.parse::<std::net::Ipv6Addr>().ok()?;
                (
                    host,
                    if port.is_empty() {
                        None
                    } else {
                        Some(port.strip_prefix(':')?)
                    },
                )
            }
            None => match rest.split_once(':') {
                Some((host, port)) => (host, Some(port)),
                None => (rest, None),
            },
        };
        let port = match port {
            Some(port) => port.parse().ok().filter(|port| *port != 0)?,
            None => default_port?,
        };
        (host.parse::<IpAddr>().is_ok() || is_domain(host)).then(|| Self {
            tls,
            host: host.to_owned(),
            port,
        })
    }

    pub fn ip(&self) -> Option<IpAddr> {
        self.host.parse().ok()
    }
}

pub(crate) fn is_domain(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 253
        && value.split('.').all(|label| {
            !label.is_empty()
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_addresses() {
        let parse = |value| {
            UpstreamAddress::parse(value).map(|address| (address.tls, address.host, address.port))
        };
        assert_eq!(parse("app:3000"), Some((false, "app".into(), 3000)));
        assert_eq!(
            parse("http://10.0.0.1"),
            Some((false, "10.0.0.1".into(), 80))
        );
        assert_eq!(parse("https://a.test"), Some((true, "a.test".into(), 443)));
        assert_eq!(
            parse("https://[::1]:8443"),
            Some((true, "::1".into(), 8443))
        );
        for invalid in [
            "app",
            "app:0",
            "app:70000",
            "http://",
            "http://a/b",
            "ftp://a:1",
            "::1:80",
            "[x]:80",
            "a:1:2",
        ] {
            assert_eq!(parse(invalid), None, "{invalid}");
        }
    }
}
