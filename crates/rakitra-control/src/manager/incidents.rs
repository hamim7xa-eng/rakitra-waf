// SPDX-License-Identifier: AGPL-3.0-only
//! Attack chains (EZ-14): which stage an event belongs to, and how a chain is shown. The stages
//! follow fixed rules, so the same events always give the same incident.

use std::collections::{BTreeSet, HashMap};
use std::time::Duration;

use rakitra_client::{
    Incident, IncidentDetail, IncidentQuery, IncidentStage, IncidentStep, LEVELS, STAGES,
};
use rakitra_rules::{Config, DetectorName, ModeName, RuleConfig};
use tokio::sync::watch;

use super::{Manager, Outcome, Refusal, hours_ago};
use crate::access::{Caller, Scope};
use crate::report::{self, Format, Subject};
use crate::store::{IncidentFilter, Moment, StoredIncident, StoredStage, now};

const PROBE: i64 = 1;
const SIGN_IN: i64 = 2;
const EXPLOIT: i64 = 3;
const PLANT: i64 = 4;
const LEAK: i64 = 5;

/// How often new events are put into incidents.
const PASS: Duration = Duration::from_secs(1);
const WEEK_HOURS: u32 = 7 * 24;
/// Events that are read for a timeline, and steps that it can have.
const MOMENTS: u32 = 5000;
const STEPS: usize = 200;

/// The stage and the name of what rules find.
pub(crate) struct Meanings {
    rules: HashMap<String, (i64, String)>,
}

fn of_detector(detector: DetectorName) -> (i64, &'static str) {
    use DetectorName as D;
    match detector {
        D::CommandInjection => (EXPLOIT, "Command injection"),
        D::Crlf => (EXPLOIT, "CRLF injection"),
        D::DataLeak => (LEAK, "Data leak"),
        // Ordinary visitors run into errors too, so this says nothing about an attack.
        D::ErrorLeak => (0, "Error leak"),
        D::LdapInjection => (EXPLOIT, "LDAP injection"),
        D::MalformedBody => (0, "Broken body"),
        D::PathTraversal => (EXPLOIT, "Path traversal"),
        D::SqlInjection => (EXPLOIT, "SQL injection"),
        D::Ssrf => (EXPLOIT, "SSRF"),
        D::Upload => (PLANT, "Upload"),
        D::Webshell => (PLANT, "Webshell"),
        D::XpathInjection => (EXPLOIT, "XPath injection"),
        D::Xss => (EXPLOIT, "XSS"),
        D::Xxe => (EXPLOIT, "XXE"),
    }
}

/// Rules without a detector have no fixed meaning. Those that come with Rakitra WAF for a kind of
/// application say in their name or note what they are about.
fn of_custom(rule: &RuleConfig) -> i64 {
    let note = rule.note.as_deref().unwrap_or_default();
    if rule.id.ends_with("-upload-php") {
        PLANT
    } else if rule.name.contains("CVE-") || note.contains("CVE-") {
        EXPLOIT
    } else if note.starts_with("Profile ") {
        PROBE
    } else {
        0
    }
}

/// What is not a rule of the configuration.
fn of_built_in(id: &str) -> (i64, &str) {
    const KNOWN: [(&str, i64, &str); 13] = [
        ("access-country", 0, "Country not allowed"),
        ("access-asn", 0, "Network not allowed"),
        ("access-allow", 0, "Not on the allow list"),
        ("access-", 0, "IP on the deny list"),
        ("rate:", 0, "Too many requests"),
        ("login:", SIGN_IN, "Too many sign-in attempts"),
        ("bot:replay", SIGN_IN, "Repeated request"),
        ("bot:", PROBE, "Scanning"),
        ("threat-", 0, "Known bad address"),
        ("limit", 0, "Request too large"),
        ("graphql", 0, "GraphQL limit"),
        ("grpc", 0, "Unknown gRPC method"),
        ("openapi", 0, "Not on the API list"),
    ];
    if let Some((_, stage, title)) = KNOWN.iter().find(|(start, ..)| id.starts_with(start)) {
        return (*stage, title);
    }
    // Rules of the OWASP CRS, such as `crs:942100`.
    let number = id.rsplit_once(':').map_or("", |(_, number)| number);
    if number.len() != 6 || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return (0, id);
    }
    match &number[..3] {
        "913" => (PROBE, "Scanner"),
        "930" => (EXPLOIT, "Path traversal"),
        "931" => (EXPLOIT, "Remote file inclusion"),
        "932" => (EXPLOIT, "Command injection"),
        "933" => (EXPLOIT, "PHP injection"),
        "934" | "944" => (EXPLOIT, "Code injection"),
        "941" => (EXPLOIT, "XSS"),
        "942" => (EXPLOIT, "SQL injection"),
        "943" => (EXPLOIT, "Session fixation"),
        _ => (0, id),
    }
}

impl Meanings {
    pub fn new(config: &Config) -> Self {
        let rules = config.rules.iter().map(|rule| {
            let meaning = match rule.detector {
                Some(detector) => {
                    let (stage, title) = of_detector(detector);
                    (stage, title.to_owned())
                }
                None => (of_custom(rule), rule.name.clone()),
            };
            (rule.id.clone(), meaning)
        });
        Self {
            rules: rules.collect(),
        }
    }

    fn of(&self, rule: &str) -> (i64, String) {
        match self.rules.get(rule) {
            Some((stage, title)) => (*stage, title.clone()),
            None => {
                let (stage, title) = of_built_in(rule);
                (stage, title.to_owned())
            }
        }
    }

    /// The furthest stage among the rules that an event matched.
    pub fn stage(&self, rules: &[String]) -> i64 {
        rules.iter().map(|rule| self.of(rule).0).max().unwrap_or(0)
    }

    /// The rule that says most about an event, and its name.
    fn main(&self, moment: &Moment) -> (Option<String>, String) {
        let known = moment.rules.iter().map(|rule| (rule, self.of(rule)));
        // The first one of the furthest stage.
        let found = known.rev().max_by_key(|(_, (stage, _))| *stage);
        match found {
            Some((rule, (_, title))) => (Some(rule.clone()), title),
            None => (None, "Could not be checked".into()),
        }
    }
}

fn stage_id(stage: i64) -> &'static str {
    let index = usize::try_from(stage - 1).unwrap_or(STAGES.len() - 1);
    STAGES.get(index).map_or("other", |(id, _)| id)
}

fn level_id(level: i64) -> &'static str {
    let index = usize::try_from(3 - level).unwrap_or(0);
    LEVELS.get(index).map_or("low", |(id, _)| id)
}

fn parse_level(level: &str) -> Outcome<i64> {
    let found = LEVELS.iter().position(|(id, _)| *id == level);
    let found = found.and_then(|index| i64::try_from(index).ok());
    found.map(|index| 3 - index).ok_or_else(|| {
        Refusal::Invalid(format!(
            "level \"{level}\": use critical, high, medium, or low"
        ))
    })
}

fn describe(found: StoredIncident) -> Incident {
    let StoredIncident {
        id,
        client,
        country,
        asn,
        level,
        stages: parts,
    } = found;
    let apps: BTreeSet<_> = parts.iter().map(|part| part.app.clone()).collect();
    let sum = |parts: &[&StoredStage], of: fn(&StoredStage) -> u64| -> u64 {
        parts.iter().map(|part| of(part)).sum()
    };
    let all: Vec<_> = parts.iter().collect();
    let first = |parts: &[&StoredStage]| parts.iter().map(|part| part.first).min().unwrap_or(0);
    let last = |parts: &[&StoredStage]| parts.iter().map(|part| part.last).max().unwrap_or(0);
    let stages = [PROBE, SIGN_IN, EXPLOIT, PLANT, LEAK, 0].iter();
    let stages = stages.filter_map(|stage| {
        let of_stage: Vec<_> = parts.iter().filter(|part| part.stage == *stage).collect();
        (!of_stage.is_empty()).then(|| IncidentStage {
            stage: stage_id(*stage).into(),
            first: first(&of_stage),
            last: last(&of_stage),
            events: sum(&of_stage, |part| part.events),
            not_blocked: sum(&of_stage, |part| part.passed),
        })
    });
    Incident {
        id,
        client,
        country,
        asn,
        first: first(&all),
        last: last(&all),
        level: level_id(level).into(),
        events: sum(&all, |part| part.events),
        not_blocked: sum(&all, |part| part.passed),
        stages: stages.collect(),
        apps: apps.into_iter().collect(),
    }
}

/// Puts events after each other that found the same thing in one step.
fn steps(meanings: &Meanings, moments: &[Moment]) -> Vec<IncidentStep> {
    let mut steps: Vec<IncidentStep> = Vec::new();
    let mut places: BTreeSet<&str> = BTreeSet::new();
    for moment in moments {
        let (rule, title) = meanings.main(moment);
        let stage = stage_id(moment.stage);
        let action = if moment.blocked { "blocked" } else { "flagged" };
        if let Some(step) = steps.last_mut()
            && step.stage == stage
            && step.app == moment.app
            && step.title == title
            && step.action == action
        {
            places.insert(&moment.place);
            step.last = moment.time;
            step.events += 1;
            step.pages = places.len() as u64;
            continue;
        }
        if steps.len() == STEPS {
            break;
        }
        places = BTreeSet::from([&*moment.place]);
        steps.push(IncidentStep {
            stage: stage.into(),
            first: moment.time,
            last: moment.time,
            app: moment.app.clone(),
            title,
            rule,
            action: action.into(),
            events: 1,
            method: moment.method.clone(),
            path: moment.path.clone(),
            pages: 1,
            event: moment.code.clone(),
        });
    }
    steps
}

impl Manager {
    /// Puts new events into incidents until `shutdown` becomes true. Events are stored without
    /// waiting for this, and what fails is tried again.
    pub(super) async fn group_events(&self, mut shutdown: watch::Receiver<bool>) {
        let mut failed = false;
        loop {
            let more = match self.group_some().await {
                Ok(more) => {
                    failed = false;
                    more
                }
                Err(error) => {
                    // Once, and not every second.
                    if !failed {
                        tracing::error!(%error, "events were not put into incidents");
                    }
                    failed = true;
                    false
                }
            };
            let pause = if more { Duration::ZERO } else { PASS };
            tokio::select! {
                () = tokio::time::sleep(pause) => {}
                _ = shutdown.wait_for(|stop| *stop) => return,
            }
        }
    }

    async fn group_some(&self) -> Outcome<bool> {
        let Some(store) = self.store.get() else {
            return Ok(false);
        };
        if !store.has_fresh_events().await? {
            return Ok(false);
        }
        let meanings = Meanings::new(&self.config().await);
        Ok(store.group_events(|rules| meanings.stage(rules)).await?)
    }

    /// Of these applications, or of all when `apps` is empty. The one in the query is not used.
    pub(crate) async fn incidents(
        &self,
        query: &IncidentQuery,
        apps: &[String],
    ) -> Outcome<Vec<Incident>> {
        let filter = IncidentFilter {
            id: None,
            apps: apps.to_vec(),
            client: query.client.as_ref().map(|client| client.trim().into()),
            level: query.level.as_deref().map_or(Ok(0), parse_level)?,
            since: hours_ago(query.since_hours.unwrap_or(WEEK_HOURS)),
            limit: query.limit.unwrap_or(50).clamp(1, 500),
        };
        let found = self.store()?.incidents(&filter).await?;
        Ok(found.into_iter().map(describe).collect())
    }

    pub(crate) async fn incident(&self, id: &str, apps: &[String]) -> Outcome<IncidentDetail> {
        let id = id.trim().to_ascii_uppercase();
        let filter = IncidentFilter {
            id: Some(id.clone()),
            apps: apps.to_vec(),
            limit: 1,
            ..IncidentFilter::default()
        };
        let store = self.store()?;
        let mut found = store.incidents(&filter).await?;
        // Also when it is only about applications that this person may not see.
        let found = found
            .pop()
            .ok_or_else(|| Refusal::NotFound(format!("there is no incident {id}")))?;
        let moments = store.moments(&id, apps, MOMENTS).await?;
        let steps = steps(&Meanings::new(&self.config().await), &moments);
        let incident = describe(found);
        let shown: u64 = steps.iter().map(|step| step.events).sum();
        Ok(IncidentDetail {
            left_out: incident.events.saturating_sub(shown),
            incident,
            steps,
        })
    }

    /// A report that can be given to others. `utc_offset` is in minutes.
    pub(crate) async fn incident_report(
        &self,
        id: &str,
        caller: &Caller,
        format: Format,
        utc_offset: i32,
    ) -> Outcome<Vec<u8>> {
        if !(-12 * 60..=14 * 60).contains(&utc_offset) {
            return Err(Refusal::Invalid(
                "utc_offset: minutes between -720 and 840".into(),
            ));
        }
        let detail = self.incident(id, &caller.apps).await?;
        let config = self.config().await;
        // Only what the person could also look up.
        let recording = caller.scopes.contains(&Scope::AppsRead).then(|| {
            let apps = config.apps.iter();
            apps.filter(|app| app.mode != ModeName::Block)
                .filter(|app| detail.incident.apps.contains(&app.name))
                .map(|app| app.name.clone())
                .collect()
        });
        let subject = Subject {
            detail,
            recording: recording.unwrap_or_default(),
            author: caller.name.clone(),
            made: now(),
            utc_offset: i64::from(utc_offset),
            kept_days: i64::from(config.storage.event_days),
        };
        // Up to 200 steps take a moment to lay out.
        tokio::task::spawn_blocking(move || report::write(&subject, format))
            .await
            .map_err(|error| Refusal::Unavailable(error.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::DAY;

    fn moment(time: i64, rule: &str, place: &str, blocked: bool) -> Moment {
        Moment {
            code: format!("RKT-{time}"),
            time,
            app: "shop".into(),
            blocked,
            method: "GET".into(),
            path: place.into(),
            place: place.into(),
            stage: of_built_in(rule).0,
            rules: vec![rule.into()],
        }
    }

    fn meanings(rules: &str) -> Meanings {
        let config = format!(
            "version: 1\nproxy: {{listen: ['127.0.0.1:80']}}\n\
             apps: [{{name: shop, domains: [a.test], upstreams: ['127.0.0.1:81']}}]\n\
             rules: [{rules}]"
        );
        Meanings::new(&Config::parse(&config).unwrap())
    }

    #[test]
    fn rules_have_a_stage() {
        let meanings = meanings(
            "{id: s, name: x, detector: sql_injection}, {id: w, name: x, detector: webshell},
             {id: l, name: x, detector: data_leak}, {id: e, name: x, detector: error_leak},
             {id: own, name: Mine, when: {field: path, contains: a}},
             {id: p, name: P, note: Profile PHP, when: {field: path, contains: a}},
             {id: c, name: P, note: CVE-2026-1, when: {field: path, contains: a}},
             {id: a-wp-upload-php, name: P, note: Profile WordPress,
              when: {field: path, contains: a}}",
        );
        for (rule, stage) in [
            ("s", EXPLOIT),
            ("w", PLANT),
            ("l", LEAK),
            ("e", 0),
            ("own", 0),
            ("p", PROBE),
            ("c", EXPLOIT),
            ("a-wp-upload-php", PLANT),
            ("bot:behavior", PROBE),
            ("login:form", SIGN_IN),
            ("crs:942100", EXPLOIT),
            ("crs:913100", PROBE),
            ("crs:920100", 0),
            ("deleted", 0),
        ] {
            assert_eq!(meanings.stage(&[rule.into()]), stage, "{rule}");
        }
        let all = ["own", "s", "bot:behavior"].map(String::from);
        assert_eq!(meanings.stage(&all), EXPLOIT);
        assert_eq!(meanings.of("own").1, "Mine");
    }

    #[test]
    fn steps_combine_what_is_the_same() {
        let moments = [
            moment(1, "bot:behavior", "/a", true),
            moment(2, "bot:behavior", "/b", true),
            moment(3, "bot:behavior", "/b", true),
            moment(4, "crs:942100", "/b", true),
            moment(5, "crs:942100", "/b", false),
        ];
        let steps = steps(&meanings(""), &moments);
        let short: Vec<_> = steps
            .iter()
            .map(|step| (&*step.title, step.events, step.pages, &*step.action))
            .collect();
        assert_eq!(
            short,
            [
                ("Scanning", 3, 2, "blocked"),
                ("SQL injection", 1, 1, "blocked"),
                ("SQL injection", 1, 1, "flagged"),
            ]
        );
        assert_eq!((steps[0].first, steps[0].last), (1, 3));
    }

    #[test]
    fn levels_and_stages_have_names() {
        for (level, name) in [(3, "critical"), (2, "high"), (1, "medium"), (0, "low")] {
            assert_eq!(level_id(level), name);
            assert_eq!(parse_level(name), Ok(level));
        }
        assert!(parse_level("urgent").is_err());
        assert_eq!(stage_id(0), "other");
        assert_eq!(stage_id(PROBE), "probe");
        assert_eq!(stage_id(LEAK), "leak");
        // Newer than any incident can be.
        assert!(hours_ago(WEEK_HOURS) <= now() - 7 * DAY);
    }
}
