// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::{BTreeSet, HashMap};
use std::net::IpAddr;
use std::time::SystemTime;

use ipnet::IpNet;

use crate::Client;

/// Who may reach an application (DT-08, DT-12). It is checked before the rules.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Access {
    pub allow: Vec<IpNet>,
    pub deny: Vec<IpNet>,
    /// Refuse everyone who is not in `allow`.
    pub only_allowed: bool,
    pub deny_countries: Vec<String>,
    /// When not empty, only these countries are accepted. Unknown ones are refused.
    pub only_countries: Vec<String>,
    pub deny_asns: Vec<u32>,
    /// What people added while it was running, on top of the lists above.
    pub entries: AccessEntries,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    Allow(IpNet),
    Deny(IpNet),
    DenyCountry(String),
    OnlyCountry(String),
    DenyAsn(u32),
}

/// One line of an access list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessEntry {
    pub id: i64,
    pub origin: Origin,
    /// Has no effect from then on.
    pub expires: Option<SystemTime>,
}

/// Entries, arranged so that the time to look something up does not depend on their number.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccessEntries {
    allow: Networks,
    deny: Networks,
    deny_countries: HashMap<String, Active>,
    only_countries: HashMap<String, Active>,
    deny_asns: HashMap<u32, Active>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Active {
    id: i64,
    expires: Option<SystemTime>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Networks {
    entries: HashMap<IpNet, Active>,
    /// The lengths of prefixes that occur, the longest first.
    lengths_v4: Vec<u8>,
    lengths_v6: Vec<u8>,
}

/// What refuses a client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Refused {
    pub list: &'static str,
    pub entry: Option<i64>,
}

impl Active {
    fn holds(&self) -> bool {
        self.expires.is_none_or(|end| end > SystemTime::now())
    }

    /// Of two entries for the same, the one that holds longest counts.
    fn outlasts(&self, other: &Self) -> bool {
        match (self.expires, other.expires) {
            (_, None) => false,
            (None, Some(_)) => true,
            (Some(end), Some(other)) => end > other,
        }
    }
}

impl AccessEntries {
    pub fn new(list: impl IntoIterator<Item = AccessEntry>) -> Self {
        fn add<K: Eq + std::hash::Hash>(map: &mut HashMap<K, Active>, key: K, new: Active) {
            let known = map.entry(key).or_insert(new);
            if new.outlasts(known) {
                *known = new;
            }
        }
        let mut entries = Self::default();
        for AccessEntry {
            id,
            origin,
            expires,
        } in list
        {
            let new = Active { id, expires };
            match origin {
                Origin::Allow(network) => add(&mut entries.allow.entries, network.trunc(), new),
                Origin::Deny(network) => add(&mut entries.deny.entries, network.trunc(), new),
                Origin::DenyCountry(code) => {
                    add(&mut entries.deny_countries, code.to_ascii_uppercase(), new);
                }
                Origin::OnlyCountry(code) => {
                    add(&mut entries.only_countries, code.to_ascii_uppercase(), new);
                }
                Origin::DenyAsn(number) => add(&mut entries.deny_asns, number, new),
            }
        }
        entries.allow.arrange();
        entries.deny.arrange();
        entries
    }
}

impl Networks {
    fn arrange(&mut self) {
        let lengths = |v4: bool| {
            let networks = self.entries.keys();
            let lengths: BTreeSet<_> = networks
                .filter(|network| network.addr().is_ipv4() == v4)
                .map(IpNet::prefix_len)
                .collect();
            lengths.into_iter().rev().collect()
        };
        (self.lengths_v4, self.lengths_v6) = (lengths(true), lengths(false));
    }

    fn find(&self, ip: IpAddr) -> Option<i64> {
        let lengths = if ip.is_ipv4() {
            &self.lengths_v4
        } else {
            &self.lengths_v6
        };
        lengths.iter().find_map(|length| {
            let network = IpNet::new(ip, *length).ok()?.trunc();
            let found = self.entries.get(&network)?;
            found.holds().then_some(found.id)
        })
    }
}

impl Access {
    /// Whether an allow list names the client.
    pub(crate) fn allows(&self, client: &Client<'_>) -> bool {
        client.ip.map(|ip| ip.to_canonical()).is_some_and(|ip| {
            self.allow.iter().any(|network| network.contains(&ip))
                || self.entries.allow.find(ip).is_some()
        })
    }

    /// Returns what refuses the client, or `None` when it is accepted.
    pub(crate) fn refuses(&self, client: &Client<'_>) -> Option<Refused> {
        let because = |list, entry| Some(Refused { list, entry });
        let entries = &self.entries;
        let ip = client.ip.map(|ip| ip.to_canonical());
        let within = |networks: &[IpNet]| {
            ip.is_some_and(|ip| networks.iter().any(|network| network.contains(&ip)))
        };
        if within(&self.allow) || ip.is_some_and(|ip| entries.allow.find(ip).is_some()) {
            return None;
        }
        if self.only_allowed {
            return because("access-allow", None);
        }
        if within(&self.deny) {
            return because("access-deny", None);
        }
        if let Some(id) = ip.and_then(|ip| entries.deny.find(ip)) {
            return because("access-deny", Some(id));
        }

        let country = client.country.map(str::to_ascii_uppercase);
        let country_in = |list: &[String]| {
            let country = country.as_ref();
            country
                .is_some_and(|country| list.iter().any(|item| item.eq_ignore_ascii_case(country)))
        };
        let entry_in = |list: &HashMap<String, Active>| {
            let found = country.as_ref().and_then(|country| list.get(country))?;
            found.holds().then_some(found.id)
        };
        if country_in(&self.deny_countries) {
            return because("access-country", None);
        }
        if let Some(id) = entry_in(&entries.deny_countries) {
            return because("access-country", Some(id));
        }
        let limited =
            !self.only_countries.is_empty() || entries.only_countries.values().any(Active::holds);
        if limited
            && !country_in(&self.only_countries)
            && entry_in(&entries.only_countries).is_none()
        {
            return because("access-country", None);
        }

        let asn = client.asn?;
        if self.deny_asns.contains(&asn) {
            return because("access-asn", None);
        }
        let found = entries.deny_asns.get(&asn).filter(|entry| entry.holds())?;
        because("access-asn", Some(found.id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(access: &Access, client: &Client<'_>) -> Option<&'static str> {
        access.refuses(client).map(|refused| refused.list)
    }

    fn client(ip: &str) -> Client<'_> {
        Client {
            ip: Some(ip.parse().unwrap()),
            ..Client::default()
        }
    }

    #[test]
    fn lists_of_addresses() {
        let access = Access {
            allow: vec!["10.0.0.5/32".parse().unwrap()],
            deny: vec!["10.0.0.0/8".parse().unwrap()],
            ..Access::default()
        };
        assert_eq!(refused(&access, &client("10.0.0.5")), None);
        assert_eq!(refused(&access, &client("10.0.0.6")), Some("access-deny"));
        assert_eq!(
            refused(&access, &client("::ffff:10.0.0.6")),
            Some("access-deny")
        );
        assert_eq!(refused(&access, &client("192.0.2.1")), None);
        let strict = Access {
            only_allowed: true,
            ..access
        };
        assert_eq!(refused(&strict, &client("10.0.0.5")), None);
        assert_eq!(refused(&strict, &client("192.0.2.1")), Some("access-allow"));
        assert_eq!(refused(&strict, &Client::default()), Some("access-allow"));
    }

    #[test]
    fn countries_and_networks() {
        let from = |country, asn| Client {
            country,
            asn,
            ..client("192.0.2.1")
        };
        let deny = Access {
            deny_countries: vec!["XX".into()],
            deny_asns: vec![64496],
            ..Access::default()
        };
        assert_eq!(
            refused(&deny, &from(Some("XX"), None)),
            Some("access-country")
        );
        assert_eq!(refused(&deny, &from(None, Some(64496))), Some("access-asn"));
        assert_eq!(refused(&deny, &from(Some("ID"), Some(1))), None);
        assert_eq!(refused(&deny, &from(None, None)), None);
        let only = Access {
            only_countries: vec!["ID".into()],
            ..Access::default()
        };
        assert_eq!(refused(&only, &from(Some("ID"), None)), None);
        assert_eq!(
            refused(&only, &from(Some("SG"), None)),
            Some("access-country")
        );
        assert_eq!(refused(&only, &from(None, None)), Some("access-country"));
    }
    #[test]
    fn entries_end_and_name_themselves() {
        let later = SystemTime::now() + std::time::Duration::from_secs(60);
        let entry = |id, origin, expires| AccessEntry {
            id,
            origin,
            expires,
        };
        let net = |text: &str| text.parse::<IpNet>().unwrap();
        let with = |list: Vec<AccessEntry>| Access {
            entries: AccessEntries::new(list),
            ..Access::default()
        };
        let past = Some(SystemTime::UNIX_EPOCH);
        let access = with(vec![
            entry(1, Origin::Deny(net("10.0.0.0/8")), Some(later)),
            // The bits after the prefix have no meaning.
            entry(2, Origin::Deny(net("10.1.2.3/16")), None),
            entry(3, Origin::Allow(net("10.1.0.9/32")), None),
            entry(4, Origin::Deny(net("192.0.2.1/32")), past),
            entry(5, Origin::Deny(net("2001:db8::/32")), None),
            entry(6, Origin::DenyAsn(7), None),
            // The same network twice.
            entry(7, Origin::Deny(net("198.51.100.0/24")), Some(later)),
            entry(8, Origin::Deny(net("198.51.100.0/24")), past),
        ]);
        for (ip, wanted) in [
            ("10.9.9.9", Some(1)),
            ("10.1.9.9", Some(2)),
            ("::ffff:10.1.9.9", Some(2)),
            ("10.1.0.9", None),
            ("192.0.2.1", None),
            ("2001:db8::1", Some(5)),
            ("2001:db9::1", None),
            ("198.51.100.4", Some(7)),
        ] {
            let found = access.refuses(&client(ip)).and_then(|found| found.entry);
            assert_eq!(found, wanted, "{ip}");
        }
        let from = |country, asn| Client {
            country: Some(country),
            asn: Some(asn),
            ..client("203.0.113.1")
        };
        assert_eq!(refused(&access, &from("ID", 7)), Some("access-asn"));
        assert_eq!(refused(&access, &from("ID", 8)), None);

        let only = with(vec![entry(
            1,
            Origin::OnlyCountry("ID".into()),
            Some(later),
        )]);
        assert_eq!(refused(&only, &from("ID", 1)), None);
        assert_eq!(refused(&only, &from("SG", 1)), Some("access-country"));
        assert_eq!(
            refused(&only, &client("203.0.113.1")),
            Some("access-country")
        );
        let ended = with(vec![entry(1, Origin::OnlyCountry("ID".into()), past)]);
        assert_eq!(refused(&ended, &from("SG", 1)), None);
    }
}
