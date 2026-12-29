// SPDX-License-Identifier: AGPL-3.0-only
//! Lists of addresses, countries and networks (DT-08, DT-12). What people add here is not part of
//! the configuration file, because it has an owner, a reason and often an end.

use std::collections::HashSet;
use std::net::IpAddr;

use rakitra_client::{
    AccessChange, AccessEntry, AccessOverview, AccessPlan, AccessRemoval, GeoDatabase,
};
use rakitra_engine::Client;
use rakitra_rules::{Additions, AppConfig, Config, ModeName, Snapshot, parse_network};

use super::{Comparison, Manager, Outcome, RECENT, Refusal, expiry, has_app};
use crate::store::{StoredAccess, now};

const MAX_ENTRIES: usize = 10_000;
/// Problems that are shown when many values are wrong.
const SHOWN: usize = 10;

/// The address of the person who changes something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Own {
    Known(IpAddr),
    /// The panel is only reachable on the server itself, for example through a tunnel.
    Hidden,
    /// Nobody in front of a screen, or right at the server.
    None,
}

impl Manager {
    /// The entries for some applications, or for all of them when the list is empty.
    pub async fn access(&self, apps: &[String]) -> Outcome<AccessOverview> {
        let entries = self.store()?.access().await?;
        let config = self.active.lock().await.config.clone();
        let sees = |app: &Option<String>| match app {
            Some(app) => apps.is_empty() || apps.contains(app),
            None => true,
        };
        let mut entries: Vec<_> = entries.iter().map(describe).collect();
        entries.extend(config.apps.iter().flat_map(from_file));
        entries.retain(|entry| sees(&entry.app));
        let databases = self.plane.databases().into_iter();
        Ok(AccessOverview {
            entries,
            databases: databases
                .map(|found| GeoDatabase {
                    kind: found.kind.into(),
                    name: found.name,
                    built: i64::try_from(found.built).unwrap_or(0) * 1000,
                })
                .collect(),
        })
    }

    /// Refuses or allows clients, or only shows what that would do.
    pub(crate) async fn add_access(
        &self,
        new: &AccessChange,
        actor: &str,
        own: Own,
    ) -> Outcome<AccessPlan> {
        let store = self.store()?;
        let config = self.active.lock().await.config.clone();
        let present = store.access().await?;
        let mut drafts = drafts(new, actor, &config)?;
        if new.kind != "ip"
            && !self
                .plane
                .databases()
                .iter()
                .any(|item| item.kind == new.kind)
        {
            let what = if new.kind == "country" {
                "countries"
            } else {
                "ASN"
            };
            return Err(Refusal::Invalid(format!(
                "there is no GeoIP database for {what} yet. Install one first"
            )));
        }
        let count = drafts.len();
        let key = |item: &StoredAccess| (item.app.clone(), item.list.clone(), item.value.clone());
        let mut known: HashSet<_> = present
            .iter()
            .filter(|item| item.kind == new.kind)
            .map(key)
            .collect();
        drafts.retain(|item| known.insert(key(item)));
        let skipped = count - drafts.len();
        if drafts.is_empty() {
            return Err(Refusal::Invalid(
                "already on the list. Delete the old entry first if you want to change its reason or \
                 expiry"
                    .into(),
            ));
        }
        if present.len() + drafts.len() > MAX_ENTRIES {
            return Err(Refusal::Invalid(format!(
                "a list holds at most {MAX_ENTRIES} entries, it now has {}",
                present.len()
            )));
        }

        let mut warnings = Vec::new();
        if skipped > 0 {
            warnings.push(format!("already on the list and skipped: {skipped}"));
        }
        if new.list != "allow" {
            warnings.extend(wide(&drafts));
            warnings.extend(only_recorded(&config, new.app.as_deref()));
        }
        let mut wanted = present.clone();
        wanted.extend(drafts.iter().cloned());
        let own_warning = self.own_access(&config, &wanted, own).await?;
        warnings.extend(own_warning.filter(|_| new.list != "allow"));

        let mut plan = AccessPlan {
            entries: drafts.iter().map(describe).collect(),
            impact: None,
            warnings,
        };
        if new.dry_run {
            self.preview(&config, new.app.clone(), &wanted, &mut plan)
                .await?;
            return Ok(plan);
        }
        let active = self.active.lock().await;
        let ids = store.add_access(&drafts).await?;
        let exceptions = store.exceptions().await?;
        match self.activate(&active.config, &exceptions).await {
            Ok(warnings) => plan.warnings.extend(warnings),
            Err(error) => {
                store.end_access(&ids, true).await?;
                return Err(error);
            }
        }
        for (entry, id) in plan.entries.iter_mut().zip(&ids) {
            entry.id = Some(*id);
        }
        tracing::info!(
            actor,
            count = ids.len(),
            list = new.list,
            "access list changed"
        );
        Ok(plan)
    }

    /// Ends entries, or only shows what that would do.
    pub(crate) async fn remove_access(
        &self,
        removal: &AccessRemoval,
        actor: &str,
        apps: &[String],
        own: Own,
    ) -> Outcome<AccessPlan> {
        let store = self.store()?;
        let config = self.active.lock().await.config.clone();
        let present = store.access().await?;
        let ids: HashSet<_> = removal.ids.iter().copied().collect();
        // Who may only change some applications cannot end what is for all of them.
        let may = |item: &StoredAccess| {
            apps.is_empty() || item.app.as_ref().is_some_and(|app| apps.contains(app))
        };
        let (gone, kept): (Vec<_>, Vec<_>) = present
            .into_iter()
            .partition(|item| ids.contains(&item.id) && may(item));
        if gone.is_empty() || gone.len() != ids.len() {
            return Err(Refusal::NotFound(
                "the entry does not exist, has expired, or is written in the configuration file"
                    .into(),
            ));
        }
        let own = self.own_access(&config, &kept, own).await?;
        // Without the others, `only` may become stricter for this person.
        let own = own.filter(|_| gone.iter().any(|item| item.list != "deny"));
        let mut plan = AccessPlan {
            entries: gone.iter().map(describe).collect(),
            impact: None,
            warnings: own.into_iter().collect(),
        };
        if removal.dry_run {
            let mut affected: Vec<_> = gone.iter().map(|item| item.app.clone()).collect();
            affected.dedup();
            let app = match &affected[..] {
                [only] => only.clone(),
                _ => None,
            };
            self.preview(&config, app, &kept, &mut plan).await?;
            return Ok(plan);
        }
        let active = self.active.lock().await;
        let ids: Vec<_> = ids.into_iter().collect();
        store.end_access(&ids, true).await?;
        let exceptions = store.exceptions().await?;
        match self.activate(&active.config, &exceptions).await {
            Ok(warnings) => plan.warnings.extend(warnings),
            Err(error) => {
                store.end_access(&ids, false).await?;
                return Err(error);
            }
        }
        tracing::info!(actor, count = ids.len(), "access entries ended");
        Ok(plan)
    }

    async fn additions_with(&self, access: &[StoredAccess]) -> Outcome<Additions> {
        let mut additions = self.store()?.additions().await?;
        additions.access = access.iter().filter_map(StoredAccess::compile).collect();
        Ok(additions)
    }

    /// Tries the lists on recorded requests.
    async fn preview(
        &self,
        config: &Config,
        app: Option<String>,
        access: &[StoredAccess],
        plan: &mut AccessPlan,
    ) -> Outcome<()> {
        let now_active = self.store()?.additions().await?;
        let wanted = self.additions_with(access).await?;
        let impact = self.compare(Comparison {
            before: Snapshot::compile_with(config, &now_active)?,
            after: Snapshot::compile_with(config, &wanted)?,
            apps: app.into_iter().collect(),
            since: now() - RECENT,
            limit: 20_000,
        });
        match impact.await {
            Ok(impact) => plan.impact = Some(impact),
            // An attack does not wait until another replay is done.
            Err(Refusal::Unavailable(reason)) => {
                plan.warnings
                    .push(format!("the impact was not calculated: {reason}"));
            }
            Err(error) => return Err(error),
        }
        Ok(())
    }

    /// Warns people who are about to lock themselves out (W22).
    async fn own_access(
        &self,
        config: &Config,
        access: &[StoredAccess],
        own: Own,
    ) -> Outcome<Option<String>> {
        let ip = match own {
            Own::Known(ip) => ip,
            Own::Hidden => {
                return Ok(Some(
                    "your IP cannot be seen because the panel is opened through this server. Make sure \
                     your own IP is not being refused"
                        .into(),
                ));
            }
            Own::None => return Ok(None),
        };
        let origin = self.plane.origin(ip);
        let client = Client {
            ip: Some(ip),
            country: origin.country.as_deref(),
            asn: origin.asn,
        };
        let refused = |additions: &Additions| -> Outcome<Vec<String>> {
            let snapshot = Snapshot::compile_with(config, additions)?;
            let apps = snapshot.apps.iter();
            Ok(apps
                .filter(|app| app.policy.refuses(&client))
                .map(|app| app.config.name.clone())
                .collect())
        };
        let before = refused(&self.store()?.additions().await?)?;
        let mut after = refused(&self.additions_with(access).await?)?;
        after.retain(|app| !before.contains(app));
        Ok((!after.is_empty()).then(|| {
            format!(
                "your own IP ({ip}) would be refused too, in {}",
                after.join(", ")
            )
        }))
    }
}

/// Checks what was asked for, and explains everything that is wrong with it at once.
fn drafts(new: &AccessChange, owner: &str, config: &Config) -> Outcome<Vec<StoredAccess>> {
    let invalid = |text: &str| Err(Refusal::Invalid(text.into()));
    if let Some(app) = &new.app
        && !has_app(config, app)
    {
        return Err(Refusal::NotFound(format!(
            "there is no application \"{app}\""
        )));
    }
    match (new.kind.as_str(), new.list.as_str()) {
        ("ip", "deny" | "allow") | ("country", "deny" | "only") | ("asn", "deny") => {}
        ("ip" | "country" | "asn", _) => {
            return invalid("list: deny or allow for ip, deny or only for country, deny for asn");
        }
        _ => return invalid("kind must be ip, country, or asn"),
    }
    let expires = new.expires_hours.map(expiry).transpose()?;
    let typed = new.values.iter().map(|value| (None, value.clone(), None));
    let lines = new.csv.as_deref().map(csv).unwrap_or_default();
    let lines = lines
        .into_iter()
        .map(|(line, value, reason)| (Some(line), value, reason));

    let (mut found, mut problems) = (Vec::new(), Vec::new());
    for (index, (line, text, reason)) in typed.chain(lines).enumerate() {
        let place = line.map_or(String::new(), |line| format!("line {line}: "));
        let Some(value) = normal(&new.kind, text.trim()) else {
            // What a spreadsheet puts on top.
            if line.is_none() || index > 0 || text.contains(|c: char| c.is_ascii_digit()) {
                let example = match new.kind.as_str() {
                    "ip" => "is not an IP or CIDR",
                    "country" => "is not a country code, write two letters, e.g. ID",
                    _ => "is not an ASN number, e.g. AS64496",
                };
                problems.push(format!("{place}\"{text}\" {example}"));
            }
            continue;
        };
        let reason = reason.unwrap_or_else(|| new.reason.trim().into());
        if reason.is_empty() {
            problems.push(format!("{place}a reason is required"));
        }
        found.push(StoredAccess {
            id: 0,
            app: new.app.clone(),
            kind: new.kind.clone(),
            list: new.list.clone(),
            value,
            owner: owner.into(),
            reason: reason.chars().take(200).collect(),
            created: now(),
            expires,
            used: 0,
            last_used: None,
        });
    }
    problems.dedup();
    if !problems.is_empty() {
        let more = problems.len().saturating_sub(SHOWN);
        problems.truncate(SHOWN);
        let more = (more > 0).then(|| format!("\nand {more} more"));
        let text = problems.join("\n");
        return Err(Refusal::Invalid(text + &more.unwrap_or_default()));
    }
    if found.is_empty() {
        return invalid("enter at least one value");
    }
    Ok(found)
}

/// One way to write each value, so that the same one is not added twice.
fn normal(kind: &str, text: &str) -> Option<String> {
    match kind {
        "ip" => {
            let network = parse_network(text)?.trunc();
            Some(if network.prefix_len() == network.max_prefix_len() {
                network.addr().to_canonical().to_string()
            } else {
                network.to_string()
            })
        }
        "country" => {
            let valid = text.len() == 2 && text.bytes().all(|byte| byte.is_ascii_alphabetic());
            valid.then(|| text.to_ascii_uppercase())
        }
        _ => {
            let digits = text
                .get(..2)
                .filter(|start| start.eq_ignore_ascii_case("as"));
            let digits = digits.map_or(text, |_| &text[2..]);
            Some(digits.parse::<u32>().ok()?.to_string())
        }
    }
}

/// Lines with a value and perhaps a reason, separated by a comma or semicolon.
fn csv(text: &str) -> Vec<(usize, String, Option<String>)> {
    let text = text.trim_start_matches('\u{feff}');
    let lines = text.lines().zip(1..).filter(|(line, _)| {
        let line = line.trim();
        !line.is_empty() && !line.starts_with('#')
    });
    lines
        .map(|(line, number)| {
            let mut cells = cells(line).into_iter();
            let value = cells.next().unwrap_or_default();
            let reason = cells.next().filter(|reason| !reason.is_empty());
            (number, value, reason)
        })
        .collect()
}

fn cells(line: &str) -> Vec<String> {
    let mut cells = vec![String::new()];
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                if let Some(cell) = cells.last_mut() {
                    cell.push('"');
                }
            }
            '"' => quoted = !quoted,
            ',' | ';' if !quoted => cells.push(String::new()),
            c => {
                if let Some(cell) = cells.last_mut() {
                    cell.push(c);
                }
            }
        }
    }
    cells.iter().map(|cell| cell.trim().to_owned()).collect()
}

/// Networks so large that they are probably a mistake.
fn wide(drafts: &[StoredAccess]) -> Option<String> {
    let wide: Vec<_> = drafts
        .iter()
        .filter(|item| item.kind == "ip")
        .filter_map(|item| parse_network(&item.value))
        .filter(|network| network.prefix_len() < if network.addr().is_ipv4() { 8 } else { 16 })
        .map(|network| network.to_string())
        .collect();
    (!wide.is_empty()).then(|| {
        format!(
            "{} covers a very large number of addresses",
            wide.join(", ")
        )
    })
}

fn only_recorded(config: &Config, app: Option<&str>) -> Option<String> {
    let apps = config.apps.iter();
    let names: Vec<_> = apps
        .filter(|item| app.is_none_or(|app| item.name == app) && item.mode != ModeName::Block)
        .map(|item| item.name.as_str())
        .collect();
    (!names.is_empty()).then(|| {
        format!(
            "{} is not in Protect mode, so nothing is refused there",
            names.join(", ")
        )
    })
}

fn describe(item: &StoredAccess) -> AccessEntry {
    AccessEntry {
        id: (item.id > 0).then_some(item.id),
        app: item.app.clone(),
        kind: item.kind.clone(),
        list: item.list.clone(),
        value: item.value.clone(),
        owner: item.owner.clone(),
        reason: item.reason.clone(),
        created: Some(item.created),
        expires: item.expires,
        used: Some(item.used),
        last_used: item.last_used,
    }
}

/// What the configuration file says about one application.
fn from_file(app: &AppConfig) -> Vec<AccessEntry> {
    let access = &app.access;
    let networks = |list: &[ipnet::IpNet]| -> Vec<_> {
        let texts = list.iter().map(ToString::to_string);
        texts.filter_map(|text| normal("ip", &text)).collect()
    };
    let asns = access.deny_asns.iter().map(ToString::to_string).collect();
    let lists = [
        ("ip", "deny", networks(&access.deny)),
        ("ip", "allow", networks(&access.allow)),
        ("country", "deny", access.deny_countries.clone()),
        ("country", "only", access.only_countries.clone()),
        ("asn", "deny", asns),
    ];
    let entries = lists.into_iter().flat_map(|(kind, list, values)| {
        values.into_iter().map(move |value| AccessEntry {
            id: None,
            app: Some(app.name.clone()),
            kind: kind.into(),
            list: list.into(),
            value,
            owner: String::new(),
            reason: String::new(),
            created: None,
            expires: None,
            used: None,
            last_used: None,
        })
    });
    entries.collect()
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::json;

    use super::*;
    use crate::accounts::tests::Panel;

    #[test]
    fn writes_the_same_value_in_one_way() {
        for (kind, text, wanted) in [
            ("ip", "10.1.2.3/8", Some("10.0.0.0/8")),
            ("ip", "192.0.2.1/32", Some("192.0.2.1")),
            ("ip", "2001:DB8::1", Some("2001:db8::1")),
            ("ip", "10.0.0.0/33", None),
            ("country", "id", Some("ID")),
            ("country", "IDN", None),
            ("asn", "AS64496", Some("64496")),
            ("asn", "as1", Some("1")),
            ("asn", "é1", None),
        ] {
            assert_eq!(normal(kind, text).as_deref(), wanted, "{text}");
        }
    }

    #[test]
    fn reads_spreadsheets() {
        let text = "\u{feff}IP;Reason\r\n1.1.1.1;\"spam; \"\"bot\"\"\"\r\n\n# old\n 2.2.2.2 \n";
        let reason = Some("spam; \"bot\"".to_owned());
        let wanted = [
            (1, "IP".to_owned(), Some("Reason".to_owned())),
            (2, "1.1.1.1".to_owned(), reason),
            (5, "2.2.2.2".to_owned(), None),
        ];
        assert_eq!(csv(text), wanted);
    }

    #[tokio::test]
    async fn operators_refuse_and_allow_addresses() {
        let panel = Panel::start().await;
        let admin = panel.first_admin().await;
        let operator = panel.invite(&admin, "o@shop.test", "operator").await.cookie;
        let new = json!({ "app": "shop", "kind": "ip", "list": "deny", "reason": "scanning",
            "csv": "ip,reason\n203.0.113.9,\n198.51.100.7/24,from log\n203.0.113.9\n",
            "expires_hours": 24 });
        let mut dry = new.clone();
        dry["dry_run"] = true.into();
        let shown = panel.post("/access", &operator, dry).await;
        assert_eq!(shown.status, StatusCode::OK, "{}", shown.body);
        assert_eq!(shown.body["impact"]["examined"], 0);
        assert_eq!(
            panel.get("/access", &operator).await.body["entries"],
            json!([])
        );

        let done = panel.post("/access", &operator, new.clone()).await.body;
        assert_eq!(done["entries"].as_array().unwrap().len(), 2, "{done}");
        let warnings = done["warnings"].to_string();
        for expected in [
            "already on the list and skipped: 1",
            "shop is not in",
            "your IP cannot be seen",
        ] {
            assert!(warnings.contains(expected), "{expected}: {warnings}");
        }
        let again = panel.post("/access", &operator, new).await;
        assert_eq!(again.status, StatusCode::UNPROCESSABLE_ENTITY);

        let list = panel.get("/access", &operator).await.body;
        assert_eq!(list["entries"][0]["value"], "198.51.100.0/24");
        assert_eq!(list["entries"][0]["reason"], "from log");
        assert_eq!(list["entries"][1]["reason"], "scanning");
        let id = list["entries"][0]["id"].clone();
        let removed = panel
            .post("/access/remove", &operator, json!({ "ids": [id] }))
            .await;
        assert_eq!(removed.status, StatusCode::OK, "{}", removed.body);
        let again = panel
            .post("/access/remove", &operator, json!({ "ids": [id] }))
            .await;
        assert_eq!(again.status, StatusCode::NOT_FOUND);

        let audit = panel.post(
            "/audit/search",
            &admin.cookie,
            json!({ "action": "access." }),
        );
        let audit = audit.await.body;
        assert_eq!(audit[0]["action"], "access.remove");
        assert!(audit.to_string().contains("203.0.113.9"), "{audit}");
    }

    #[tokio::test]
    async fn explains_what_is_wrong() {
        let panel = Panel::start().await;
        let admin = panel.first_admin().await.cookie;
        for (wrong, expected) in [
            (
                json!({ "kind": "ip", "list": "deny", "values": ["1.1.1.1"] }),
                "Reason",
            ),
            (
                json!({ "kind": "ip", "list": "deny", "reason": "x" }),
                "one value",
            ),
            (
                json!({ "kind": "ip", "list": "only", "reason": "x", "values": ["1.1.1.1"] }),
                "deny",
            ),
            (
                json!({ "kind": "ip", "list": "deny", "reason": "x", "csv": "1.1.1.1\nx\n" }),
                "line 2",
            ),
            (
                json!({ "kind": "country", "list": "deny", "reason": "x", "values": ["ID"] }),
                "GeoIP",
            ),
            (
                json!({ "kind": "ip", "list": "deny", "reason": "x", "values": ["1.1.1.1"],
                "app": "other" }),
                "other",
            ),
            (
                json!({ "kind": "ip", "list": "deny", "reason": "x", "values": ["1.1.1.1"],
                "expires_hours": 0 }),
                "expiry",
            ),
        ] {
            let answer = panel.post("/access", &admin, wrong).await;
            let error = answer.body["error"].as_str().unwrap().to_lowercase();
            assert!(error.contains(&expected.to_lowercase()), "{error}");
        }
    }

    #[tokio::test]
    async fn warns_about_the_own_address() {
        let panel = Panel::start().await;
        let new = AccessChange {
            kind: "ip".into(),
            list: "deny".into(),
            values: vec!["203.0.0.0/7".into()],
            reason: "test".into(),
            ..AccessChange::default()
        };
        let own = Own::Known("203.0.113.5".parse().unwrap());
        let plan = panel.manager.add_access(&new, "a", own).await.unwrap();
        let warnings = plan.warnings.join("\n");
        assert!(
            warnings.contains("(203.0.113.5) would be refused too, in shop, blog"),
            "{warnings}"
        );
        assert!(warnings.contains("202.0.0.0/7 covers"), "{warnings}");
        // It is already refused, so there is nothing new to tell.
        let other = AccessChange {
            values: vec!["203.0.113.5".into()],
            ..new
        };
        let plan = panel.manager.add_access(&other, "a", own).await.unwrap();
        assert!(!plan.warnings.join("").contains("your IP"));
    }
}
