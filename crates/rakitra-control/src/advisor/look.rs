// SPDX-License-Identifier: AGPL-3.0-only
//! Everything that a language model may ask (EZ-13). It is a fixed list that only reads.
//!
//! Each question is asked with the rights of the person who started it, which are looked up again
//! every time. What that person may not see is answered as if it did not exist.

use std::sync::Arc;

use rakitra_client::{EventQuery, Incident, IncidentQuery, StatisticsQuery, Totals, stage_name};
use serde::Deserialize;

use super::mask::{Cloak, Given, Kind, LINES, Masked, Safe, ids};
use super::ready::{Subject, Trial};
use super::tasks::{Seen, Tasks};
use super::{may_ask, may_chat};
use crate::Status;
use crate::access::{Caller, Scope};
use crate::manager::{RECENT, Refusal, diff};
use crate::store::{AuditFilter, GroupKey, HOUR, now};
use rakitra_rules::ModeName;

type Outcome<T> = Result<T, Refusal>;

const WEEK: u32 = 7 * 24;
const LONGEST_HOURS: u32 = 90 * 24;
/// Rows of each list in the statistics.
const TOP: usize = 5;
/// Events that are shown of one visitor.
const EVENTS_OF_VISITOR: usize = 10;
/// IDs in one message that are looked up. The others count as unknown.
const IDS: usize = 20;
/// Places where a rule found something that are shown in full.
const EXAMPLES: usize = 3;

const MODES: [&str; 3] = ["block", "detect", "off"];
const ACTIONS: [&str; 2] = ["blocked", "flagged"];
const LEVELS: [&str; 4] = ["critical", "high", "medium", "low"];
const METHODS: [&str; 9] = [
    "GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "CONNECT", "TRACE",
];
const VERDICTS: [&str; 2] = ["attack", "mistake"];
/// Settings that say how an application is protected. The others name servers and files.
const SETTINGS: [&str; 18] = [
    "mode",
    "threshold",
    "on_engine_error",
    "websocket",
    "health_check",
    "timeouts",
    "limits",
    "client_ip",
    "endpoints",
    "rate_limits",
    "login_protection",
    "challenge",
    "behavior",
    "waiting_room",
    "anti_replay",
    "dynamic",
    "api",
    "upstream_http2",
];

/// A question of the model. Names are the masked ones, such as `visitor 1`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "look", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Look {
    Applications {
        #[serde(default)]
        app: Option<String>,
    },
    Events {
        #[serde(default)]
        app: Option<String>,
        #[serde(default)]
        visitor: Option<String>,
        #[serde(default)]
        rule: Option<String>,
        /// `blocked` or `flagged`.
        #[serde(default)]
        action: Option<String>,
        #[serde(default)]
        hours: Option<u32>,
    },
    Event {
        event: String,
    },
    /// Attack chains.
    Incidents {
        #[serde(default)]
        app: Option<String>,
        #[serde(default)]
        visitor: Option<String>,
        #[serde(default)]
        hours: Option<u32>,
    },
    /// One of them, step by step.
    Incident {
        incident: String,
    },
    /// Events with the same rule, page, and field.
    Similar {
        event: String,
        /// Which of the rules of the event, counted from 1.
        #[serde(default = "first")]
        rule: usize,
    },
    Visitor {
        visitor: String,
    },
    Statistics {
        #[serde(default)]
        app: Option<String>,
        #[serde(default)]
        hours: Option<u32>,
    },
    /// "Blocked by mistake?"
    Mistakes {},
    Rules {},
    /// "Ready to block?"
    Readiness {},
    Exceptions {},
    /// Lists of addresses, countries and networks.
    Access {},
    Settings {
        app: String,
    },
    /// Versions of the configuration, or what changed in one of them.
    Changes {
        #[serde(default)]
        version: Option<i64>,
    },
    SecurityCheck {},
    AuditLog {
        #[serde(default)]
        hours: Option<u32>,
    },
    People {},
}

fn first() -> usize {
    1
}

impl Look {
    /// What the person who asks has to be allowed to do.
    pub fn scopes(&self) -> &'static [Scope] {
        match self {
            Self::Applications { .. } => &[Scope::AppsRead],
            Self::Events { .. }
            | Self::Event { .. }
            | Self::Incidents { .. }
            | Self::Incident { .. }
            | Self::Similar { .. }
            | Self::Visitor { .. }
            | Self::Statistics { .. }
            | Self::Mistakes {} => &[Scope::EventsRead],
            Self::Rules {} => &[Scope::RulesRead],
            Self::Readiness {} => &[Scope::AppsRead, Scope::RulesRead],
            Self::Exceptions {} => &[Scope::ExceptionsRead],
            Self::Access {} => &[Scope::AccessRead],
            Self::Settings { .. } | Self::Changes { .. } => &[Scope::ConfigRead],
            Self::SecurityCheck {} => &[Scope::DoctorRead],
            Self::AuditLog { .. } => &[Scope::AuditRead],
            Self::People {} => &[Scope::AccountsWrite],
        }
    }
}

/// An event under its masked name.
pub(super) struct Known {
    pub event: Safe,
    pub app: Safe,
    pub visitor: Option<Safe>,
    /// How many rules matched.
    pub rules: usize,
}

/// Why the questions are asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Purpose {
    /// A fixed question to the Advisor.
    Ask,
    /// A message in the AI chat. All that was looked at before is sent again, so the person must
    /// still be allowed to see all of it.
    Chat,
    /// An earlier answer is compared with what is the case now. Then nothing is sent, and people
    /// who may not ask can do it too.
    Read,
}

/// Where the questions of one conversation are answered.
pub(super) struct Desk {
    status: Arc<Status>,
    caller: Caller,
    cloak: Cloak,
    /// What the answers so far needed.
    scopes: Vec<Scope>,
    /// Applications that the answers so far may be about. `None` stands for all.
    apps: Option<Vec<String>>,
    seen: Seen,
    trial: Option<Trial>,
    purpose: Purpose,
}

impl Desk {
    pub async fn open(status: &Arc<Status>, caller: Caller) -> Outcome<Self> {
        let cloak = cloak(status, &caller).await?;
        Ok(Self {
            status: status.clone(),
            apps: Some(Vec::new()),
            scopes: Vec::new(),
            seen: Seen::default(),
            trial: None,
            purpose: Purpose::Ask,
            caller,
            cloak,
        })
    }

    /// To compare an earlier answer with what is the case now.
    pub async fn reading(status: &Arc<Status>, caller: Caller) -> Outcome<Self> {
        let desk = Self::open(status, caller).await?;
        Ok(Self {
            purpose: Purpose::Read,
            ..desk
        })
    }

    /// For a message in the chat. `given`, `scopes` and `apps` are those of the conversation so far,
    /// and the caller has to be allowed to see all of it.
    pub async fn chat(
        status: &Arc<Status>,
        caller: Caller,
        given: Vec<Given>,
        scopes: &[String],
        apps: Vec<String>,
    ) -> Outcome<Self> {
        let mut desk = Self::open(status, caller).await?;
        desk.purpose = Purpose::Chat;
        desk.cloak.restore(given);
        for name in scopes {
            let scope = Scope::for_token(name)
                .or_else(|| (name == Scope::AccountsWrite.name()).then_some(Scope::AccountsWrite));
            desk.scopes.push(scope.ok_or_else(|| {
                Refusal::Unavailable("this conversation was made by another version".into())
            })?);
        }
        // Also what the person writes can be about any application that they may see.
        desk.apps = (!desk.caller.apps.is_empty()).then_some(apps);
        desk.widen();
        Ok(desk)
    }

    /// What a person wrote, masked. IDs of events and incidents get their masked names, when the
    /// person may see them.
    pub async fn message(&mut self, text: &str) -> Outcome<Safe> {
        self.check(&[]).await?;
        let mut known = Vec::new();
        for id in ids(text).into_iter().take(IDS) {
            let alias = match id.starts_with("INC-") {
                true => self.incident_alias(&id).await,
                false => self.introduce(&id).await.map(|known| known.event),
            };
            let alias = match alias {
                Ok(alias) => Some(alias),
                Err(Refusal::NotFound(_) | Refusal::Forbidden(_)) => None,
                Err(other) => return Err(other),
            };
            known.push((id, alias));
        }
        let masked = self.cloak.message(text, &known);
        masked.ok_or_else(|| {
            Refusal::Invalid(
                "this text is encoded too often to be checked, so it is not sent".into(),
            )
        })
    }

    async fn incident_alias(&mut self, id: &str) -> Outcome<Safe> {
        self.check(&[Scope::EventsRead]).await?;
        let apps = self.caller.apps.clone();
        let found = self.status.manager.incident(id, &apps).await?;
        Ok(self.cloak.alias(Kind::Incident, &found.incident.id))
    }

    /// Text and facts of earlier messages, masked again with the names of this moment.
    pub fn cloak(&mut self) -> &mut Cloak {
        &mut self.cloak
    }

    pub fn given(&self) -> Vec<Given> {
        self.cloak.given()
    }

    /// Adds the applications of the caller to those that the answers may be about.
    fn widen(&mut self) {
        match &mut self.apps {
            Some(_) if self.caller.apps.is_empty() => self.apps = None,
            Some(apps) => {
                let new = self.caller.apps.iter().filter(|app| !apps.contains(app));
                let new: Vec<_> = new.cloned().collect();
                apps.extend(new);
            }
            None => {}
        }
    }

    pub fn caller(&self) -> &Caller {
        &self.caller
    }

    /// What someone needs to read everything that was looked at.
    pub fn scopes(&self) -> Vec<String> {
        self.scopes
            .iter()
            .map(|scope| scope.name().into())
            .collect()
    }

    /// All applications when empty.
    pub fn apps(&self) -> Vec<String> {
        self.apps.clone().unwrap_or_default()
    }

    /// What can be done about what was looked at so far, by this person.
    pub fn tasks(&self) -> Tasks {
        Tasks::new(&self.seen, |scope| self.caller.permit(scope).is_ok())
    }

    /// What was looked up with [`Self::ready`].
    pub fn trial(&self) -> Option<Trial> {
        self.trial.clone()
    }

    /// Whether this only records, and since when each rule is what it is now.
    pub async fn records(&mut self, subject: &Subject) -> Outcome<(Trial, Vec<i64>)> {
        self.check(&[Scope::AppsRead, Scope::RulesRead, Scope::EventsRead])
            .await?;
        let mut list = self.status.manager.trials().await?;
        #[cfg(test)]
        if let Some(planted) = self.status.advisor.planted() {
            let since = now() - 30 * crate::store::DAY;
            list = planted
                .readiness
                .into_iter()
                .map(|item| (item, since))
                .collect();
        }
        let config = self.status.manager.config().await;
        // Where the application itself only records, a rule cannot start to block alone.
        let blocks = |name: &str| {
            let mut apps = config.apps.iter();
            apps.any(|app| app.name == name && app.mode == ModeName::Block)
        };
        list.retain(|(item, _)| {
            self.caller.sees(&item.app)
                && match subject {
                    Subject::Rule(rule) => item.rule == *rule && blocks(&item.app),
                    Subject::App(app) => item.app == *app && !blocks(app),
                }
        });
        if list.is_empty() {
            return Err(Refusal::NotFound(format!(
                "\"{}\" is not something that only records",
                subject.name()
            )));
        }
        let (items, since) = list.into_iter().unzip();
        let trial = Trial {
            subject: subject.clone(),
            items,
            found: Vec::new(),
        };
        Ok((trial, since))
    }

    /// What a rule found while it only recorded, with a few examples.
    pub async fn ready(&mut self, subject: &Subject) -> Outcome<Vec<Masked>> {
        let (mut trial, since) = self.records(subject).await?;
        let store = self.status.manager.store()?;
        for (item, since) in trial.items.iter().zip(since) {
            let found = store.found(&item.app, &item.rule, since).await?;
            trial.found.extend(found);
        }
        trial
            .found
            .sort_by_key(|group| std::cmp::Reverse((group.visitors, group.events)));
        let title = "What only records now, and whether there is enough to judge";
        let mut sheet = Masked::new(Safe::fixed(title));
        for item in trial.items.iter().take(LINES) {
            sheet.row([
                self.cloak.app(&item.app),
                self.cloak.rule(&item.rule),
                self.cloak.text(&item.name).before("called: "),
                Cloak::word(&item.state, &["ready", "review", "waiting"]),
                self.cloak.text(&item.why),
                counted(item.requests, item.events, " requests, events: "),
            ]);
        }
        sheet.more(trial.items.len().saturating_sub(LINES));
        let mut sheets = vec![sheet];
        let title = "What it found, the most visitors first";
        let mut sheet = Masked::new(Safe::fixed(title));
        for group in trial.found.iter().take(LINES) {
            let verdict = group.verdict.as_deref();
            sheet.row([
                self.cloak.app(&group.key.app),
                self.cloak.rule(&group.key.rule),
                Cloak::word(&group.key.method, &METHODS),
                self.cloak.path(&group.key.place),
                self.cloak.place(&group.key.location),
                counted(group.events, group.passed, " events, not stopped: "),
                Safe::number(group.visitors).before("visitors: "),
                Safe::time(group.last).before("last at "),
                verdict
                    .map_or(Safe::fixed("nobody"), |word| Cloak::word(word, &VERDICTS))
                    .before("judged by a person as: "),
                self.cloak
                    .alias(Kind::Event, &group.example)
                    .before("for example "),
            ]);
        }
        sheet.more(trial.found.len().saturating_sub(LINES));
        sheets.push(sheet.or("Nothing"));
        let mut shown = Vec::new();
        for group in trial.found.iter().take(EXAMPLES) {
            let event = self.status.manager.stored_event(&group.example).await?;
            let hit = (&group.key.rule, &group.key.location);
            let mut hits = event.hits.iter();
            let place = hits.position(|(rule, location)| (rule, location) == hit);
            let alias = self.introduce(&event.code).await?.event;
            let alias = alias.as_str().to_owned();
            if !shown.contains(&event.code) {
                sheets.push(self.event(&alias).await?);
                shown.push(event.code);
            }
            if let Some(place) = place {
                sheets.push(self.similar(&alias, place + 1).await?);
            }
        }
        self.trial = Some(trial);
        Ok(sheets)
    }

    /// The tasks as a model gets them. It answers with their numbers.
    pub fn list(&mut self, tasks: &Tasks) -> Masked {
        let title = "What can be done now, and how urgent it is";
        let mut sheet = Masked::new(Safe::fixed(title));
        for (task, position) in tasks.list.iter().zip(1..).take(LINES) {
            let mut row = vec![
                Safe::number(position).before("task "),
                Safe::fixed(task.rank.words()),
                Safe::fixed(task.action),
            ];
            row.extend(task.count.map(|count| number(count).before("how many: ")));
            row.push(match task.apps.is_empty() {
                true => Safe::fixed("whole server"),
                false => {
                    let apps = task.apps.iter().take(TOP);
                    let apps: Vec<_> = apps.map(|app| self.cloak.app(app)).collect();
                    Safe::join(apps, ", ")
                }
            });
            let finding = task.finding.as_deref();
            row.extend(finding.map(|title| self.cloak.text(title).before("found: ")));
            sheet.row(row);
        }
        sheet.more(tasks.list.len().saturating_sub(LINES));
        sheet.or("Nothing")
    }

    /// Whether the person may still ask.
    pub async fn still_allowed(&mut self) -> Outcome<()> {
        self.check(&[]).await
    }

    /// Who is who, for the person who asks.
    pub fn names(&self) -> Vec<rakitra_client::KnownAs> {
        self.cloak.names()
    }

    /// Looks up again what the person may do. That can change while a question is answered.
    async fn check(&mut self, scopes: &[Scope]) -> Outcome<()> {
        self.caller = self.status.accounts.again(&self.caller).await?;
        let config = self.status.manager.config().await.advisor;
        match self.purpose {
            Purpose::Ask => may_ask(&self.caller, &config)?,
            Purpose::Chat => {
                may_chat(&self.caller, &config)?;
                for scope in &self.scopes {
                    self.caller.permit(*scope)?;
                }
                let sees = match &self.apps {
                    None => self.caller.apps.is_empty(),
                    Some(apps) => apps.iter().all(|app| self.caller.sees(app)),
                };
                if !sees {
                    return Err(Refusal::Forbidden(
                        "this conversation used applications that you may no longer see".into(),
                    ));
                }
            }
            Purpose::Read => {}
        }
        for scope in scopes {
            self.caller.permit(*scope)?;
        }
        let next = cloak(&self.status, &self.caller).await?;
        self.cloak.renew(next);
        for scope in scopes {
            if !self.scopes.contains(scope) {
                self.scopes.push(*scope);
            }
        }
        if !scopes.is_empty() {
            self.widen();
        }
        Ok(())
    }

    /// Gives an event a masked name, so that questions can be about it.
    pub async fn introduce(&mut self, code: &str) -> Outcome<Known> {
        self.check(&[Scope::EventsRead]).await?;
        let event = self.status.manager.stored_event(code).await?;
        if !self.caller.sees(&event.app) {
            return Err(Refusal::NotFound(format!(
                "there is no event {}",
                code.trim().to_ascii_uppercase()
            )));
        }
        Ok(Known {
            event: self.cloak.alias(Kind::Event, &event.code),
            app: self.cloak.app(&event.app),
            visitor: event
                .client
                .as_deref()
                .map(|ip| self.cloak.visitor(Some(ip))),
            rules: event.hits.len(),
        })
    }

    pub async fn look(&mut self, look: &Look) -> Outcome<Masked> {
        self.check(look.scopes()).await?;
        match look {
            Look::Applications { app } => self.applications(app.as_deref()).await,
            Look::Events {
                app,
                visitor,
                rule,
                action,
                hours,
            } => {
                let query = EventQuery {
                    app: self.app(app.as_deref())?,
                    client: match visitor {
                        Some(visitor) => Some(self.resolve(Kind::Visitor, visitor)?),
                        None => None,
                    },
                    rule: rule.as_deref().map(|rule| self.rule(rule)),
                    action: action.clone(),
                    since_hours: Some(period(*hours)),
                    limit: u32::try_from(LINES).ok(),
                    ..EventQuery::default()
                };
                self.events(&query).await
            }
            Look::Event { event } => self.event(event).await,
            Look::Incidents {
                app,
                visitor,
                hours,
            } => {
                let query = IncidentQuery {
                    app: self.app(app.as_deref())?,
                    client: match visitor {
                        Some(visitor) => Some(self.resolve(Kind::Visitor, visitor)?),
                        None => None,
                    },
                    since_hours: Some(period(*hours)),
                    limit: u32::try_from(LINES).ok(),
                    ..IncidentQuery::default()
                };
                self.incidents(&query).await
            }
            Look::Incident { incident } => self.incident(incident).await,
            Look::Similar { event, rule } => self.similar(event, *rule).await,
            Look::Visitor { visitor } => self.visitor(visitor).await,
            Look::Statistics { app, hours } => self.statistics(app.as_deref(), *hours).await,
            Look::Mistakes {} => self.mistakes().await,
            Look::Rules {} => self.rules().await,
            Look::Readiness {} => self.readiness().await,
            Look::Exceptions {} => self.exceptions().await,
            Look::Access {} => self.access().await,
            Look::Settings { app } => self.settings(app).await,
            Look::Changes { version } => self.changes(*version).await,
            Look::SecurityCheck {} => self.security_check().await,
            Look::AuditLog { hours } => self.audit_log(*hours).await,
            Look::People {} => self.people().await,
        }
    }

    fn resolve(&self, kind: Kind, alias: &str) -> Outcome<String> {
        let found = self.cloak.resolve(kind, alias);
        found.ok_or_else(|| missing(kind))
    }

    /// The application that a question is about, if the person may still see it.
    fn app(&self, alias: Option<&str>) -> Outcome<Option<String>> {
        let Some(alias) = alias else { return Ok(None) };
        let app = self.resolve(Kind::App, alias)?;
        if !self.caller.sees(&app) {
            return Err(missing(Kind::App));
        }
        Ok(Some(app))
    }

    /// The names of built-in rules are not masked. Others that are unknown match nothing.
    fn rule(&self, alias: &str) -> String {
        let found = self.cloak.resolve(Kind::Rule, alias);
        found.unwrap_or_else(|| alias.into())
    }

    async fn stored(&self, alias: &str) -> Outcome<crate::store::Event> {
        let code = self.resolve(Kind::Event, alias)?;
        let event = self.status.manager.stored_event(&code).await;
        match event {
            Ok(event) if self.caller.sees(&event.app) => Ok(event),
            Ok(_) | Err(Refusal::NotFound(_)) => Err(missing(Kind::Event)),
            Err(other) => Err(other),
        }
    }

    async fn applications(&mut self, alias: Option<&str>) -> Outcome<Masked> {
        let only = self.app(alias)?;
        let mut apps = self.status.manager.apps_with_pauses().await;
        #[cfg(test)]
        if let Some(planted) = self.status.advisor.planted() {
            apps = planted.apps;
        }
        apps.retain(|app| {
            self.caller.sees(&app.name) && only.as_ref().is_none_or(|only| *only == app.name)
        });
        self.seen.apps.clone_from(&apps);
        let mut sheet = Masked::new(Safe::fixed("Applications and their state"));
        for app in apps.iter().take(LINES) {
            let healthy = app.upstreams.iter().filter(|server| server.healthy);
            let mut row = vec![
                self.cloak.app(&app.name),
                match app.mode.as_str() {
                    "block" => Safe::fixed("blocks attacks"),
                    "detect" => Safe::fixed("only records attacks, blocks nothing"),
                    _ => Safe::fixed("protection is off"),
                },
                number(healthy.count())
                    .before("healthy servers: ")
                    .after(" of ")
                    .and(number(app.upstreams.len())),
                Safe::number(app.blocked).after(" blocked in 24 hours"),
            ];
            row.extend(
                app.paused_until
                    .map(|time| Safe::time(time).before("protection comes back at ")),
            );
            row.push(match &app.certificate {
                None => Safe::fixed("no HTTPS"),
                Some(certificate) => match certificate.days_left {
                    Some(days) if days >= 0 => {
                        let days = Safe::number(u64::try_from(days).unwrap_or(0));
                        days.before("HTTPS, the certificate ends in ")
                            .after(" days")
                    }
                    Some(_) => Safe::fixed("HTTPS, the certificate has ended"),
                    None => Safe::fixed("HTTPS, there is no certificate yet"),
                },
            });
            sheet.row(row);
        }
        sheet.more(apps.len().saturating_sub(LINES));
        Ok(sheet.or("There are none"))
    }

    async fn events(&mut self, query: &EventQuery) -> Outcome<Masked> {
        let apps = self.caller.chosen_apps(query.app.as_ref())?;
        let events = self.status.manager.events(query, &apps).await?;
        let mut sheet = Masked::new(Safe::fixed("Events, the newest first"));
        for event in &events {
            let row = self.event_row(event);
            sheet.row(row);
        }
        Ok(sheet.or("There are none"))
    }

    fn event_row(&mut self, event: &rakitra_client::Event) -> Vec<Safe> {
        let mut row = vec![
            self.cloak.alias(Kind::Event, &event.id),
            Safe::time(event.time),
            self.cloak.app(&event.app),
            Cloak::word(&event.action, &ACTIONS),
            Cloak::word(&event.method, &METHODS),
            self.cloak.path(&event.path),
            self.cloak.visitor(event.client.as_deref()),
        ];
        row.extend(Cloak::country(event.country.as_deref()));
        for hit in event.rules.iter().take(TOP) {
            let rule = self.cloak.rule(&hit.rule);
            let place = self.cloak.place(&hit.location);
            row.push(Safe::join([rule, place], " in "));
        }
        row
    }

    async fn incidents(&mut self, query: &IncidentQuery) -> Outcome<Masked> {
        let apps = self.caller.chosen_apps(query.app.as_ref())?;
        let list = self.status.manager.incidents(query, &apps).await?;
        let title = "Incidents: events of one visitor that belong together";
        let mut sheet = Masked::new(Safe::fixed(title));
        for item in &list {
            let mut row = vec![
                self.cloak.alias(Kind::Incident, &item.id),
                Cloak::word(&item.level, &LEVELS).before("severity "),
                Safe::time(item.first).before("from "),
                Safe::time(item.last).before("to "),
                self.cloak.visitor(Some(&item.client)),
            ];
            row.extend(Cloak::country(item.country.as_deref()));
            row.push(self.apps_of(item));
            row.push(counted(
                item.events,
                item.not_blocked,
                " events, not blocked: ",
            ));
            row.push(stages_of(item).before("stages: "));
            sheet.row(row);
        }
        Ok(sheet.or("There are none"))
    }

    fn apps_of(&mut self, incident: &Incident) -> Safe {
        let apps = incident.apps.iter().take(TOP);
        let apps: Vec<_> = apps.map(|app| self.cloak.app(app)).collect();
        Safe::join(apps, ", ")
    }

    async fn incident(&mut self, alias: &str) -> Outcome<Masked> {
        let id = self.resolve(Kind::Incident, alias)?;
        let apps = self.caller.apps.clone();
        let detail = match self.status.manager.incident(&id, &apps).await {
            Err(Refusal::NotFound(_)) => return Err(missing(Kind::Incident)),
            other => other?,
        };
        let item = &detail.incident;
        let name = self.cloak.alias(Kind::Incident, &item.id);
        let mut sheet = Masked::new(name.before("Steps of "));
        sheet.line("Severity", Cloak::word(&item.level, &LEVELS));
        sheet.line("Visitor", self.cloak.visitor(Some(&item.client)));
        if item.client.contains('/') {
            sheet.note("This visitor is a network. Look at an event to see a single one");
        }
        sheet.maybe("Country", Cloak::country(item.country.as_deref()));
        let apps = self.apps_of(item);
        sheet.line("Applications", apps);
        let times = [Safe::time(item.first), Safe::time(item.last)];
        sheet.line("From, to", Safe::join(times, ", "));
        sheet.line("Events", Safe::number(item.events));
        sheet.line("Of these, not blocked", Safe::number(item.not_blocked));
        sheet.line("Stages", stages_of(item));
        // The title and the last line take some of them.
        let shown = LINES.saturating_sub(10);
        for step in detail.steps.iter().take(shown) {
            let mut row = vec![
                Safe::time(step.first),
                Safe::fixed(stage_name(&step.stage)),
                self.cloak.text(&step.title),
            ];
            let rule = step.rule.as_deref();
            row.extend(rule.map(|rule| self.cloak.rule(rule)));
            row.extend([
                Cloak::word(&step.action, &ACTIONS),
                Safe::number(step.events).before("events: "),
                self.cloak.app(&step.app),
                Cloak::word(&step.method, &METHODS),
                self.cloak.path(&step.path),
            ]);
            if step.pages > 1 {
                row.push(Safe::number(step.pages).before("different pages: "));
            }
            let event = self.cloak.alias(Kind::Event, &step.event);
            row.push(event.before("first is "));
            sheet.row(row);
        }
        if detail.steps.len() > shown {
            let rest = number(detail.steps.len() - shown);
            sheet.line("Steps after these, which are left out", rest);
        }
        if detail.left_out > 0 {
            sheet.line("Events without a step", Safe::number(detail.left_out));
        }
        Ok(sheet)
    }

    async fn event(&mut self, alias: &str) -> Outcome<Masked> {
        let code = self.stored(alias).await?.code;
        let detail = self.status.manager.event(&code).await?;
        let event = &detail.event;
        let cloak = &mut self.cloak;
        let name = cloak.alias(Kind::Event, &event.id);
        let mut sheet = Masked::new(name.before("The request of "));
        sheet.line("Time", Safe::time(event.time));
        sheet.line("Application", cloak.app(&event.app));
        sheet.line("Result", Cloak::word(&event.action, &ACTIONS));
        let status = event.status.map(|status| Safe::number(status.into()));
        sheet.maybe("Status that the visitor got", status);
        sheet.line("Visitor", cloak.visitor(event.client.as_deref()));
        sheet.maybe("Country", Cloak::country(event.country.as_deref()));
        sheet.line("Method", Cloak::word(&event.method, &METHODS));
        sheet.line("Path", cloak.path(&event.path));
        let score = [event.score, event.threshold].map(|score| Safe::number(score.into()));
        sheet.line(
            "Score, and from which score it blocks",
            Safe::join(score, " of "),
        );
        for reason in detail.reasons.iter().take(EVENTS_OF_VISITOR) {
            let mut row = vec![cloak.rule(&reason.rule), cloak.finding(reason)];
            // Says what a rule is for that someone made.
            let name = reason.name.as_deref();
            row.extend(name.map(|name| cloak.text(name).before("called: ")));
            row.extend(cloak.marked(reason).map(|value| value.before("value: ")));
            sheet.line("Rule", Safe::join(row, " · "));
        }
        let error = event.error.as_deref();
        sheet.maybe("Error", error.map(|error| cloak.text(error)));
        match &detail.request {
            Some(request) => cloak.request(request, &mut sheet),
            None => sheet.note("The request was not recorded, or was deleted"),
        }
        Ok(sheet)
    }

    async fn similar(&mut self, alias: &str, rule: usize) -> Outcome<Masked> {
        let event = self.stored(alias).await?;
        let hit = rule.checked_sub(1).and_then(|index| event.hits.get(index));
        let Some((rule, location)) = hit else {
            return Err(Refusal::NotFound("this event has no such rule".into()));
        };
        let key = GroupKey {
            app: event.app.clone(),
            method: event.method.clone(),
            place: event.place.clone(),
            rule: rule.clone(),
            location: location.clone(),
        };
        let since = event.time.min(now()) - RECENT;
        let found = self.status.manager.store()?.similar(&key, since).await?;
        let sample = self.sample().await;
        let cloak = &mut self.cloak;
        let place = [
            cloak.rule(rule),
            cloak.place(location),
            cloak.path(&key.place),
        ];
        let place = Safe::join(place, ", ");
        let mut sheet = Masked::new(place.before("Similar events: "));
        sheet.line("Since", Safe::time(since));
        sheet.line("Events, with this one", Safe::number(found.events));
        sheet.line("Different visitors", Safe::number(found.visitors));
        sheet.line("Days with such events", Safe::number(found.days));
        sheet.maybe("First", found.first.map(Safe::time));
        sheet.maybe("Last", found.last.map(Safe::time));
        sheet.line(
            "Visitors among them that also triggered other rules",
            Safe::number(found.others),
        );
        sheet.line(
            "Normal requests of these visitors that were recorded",
            Safe::number(found.ordinary).and(sample),
        );
        let verdict = found.verdict.as_deref();
        sheet.line(
            "What a person decided about them before",
            verdict.map_or(Safe::fixed("nothing"), |word| Cloak::word(word, &VERDICTS)),
        );
        Ok(sheet)
    }

    /// Without this, few recorded requests would look like few requests.
    async fn sample(&self) -> Safe {
        let config = self.status.manager.config().await;
        let percent = config.storage.recording.sample_percent;
        Safe::number(percent.into())
            .before(" (about ")
            .after(" of 100 normal requests are recorded)")
    }

    async fn visitor(&mut self, alias: &str) -> Outcome<Masked> {
        let ip = self.resolve(Kind::Visitor, alias)?;
        let apps = self.caller.apps.clone();
        let since = now() - RECENT;
        let found = self.status.manager.store()?;
        let found = found.visitor(&ip, &apps, since).await?;
        let query = EventQuery {
            client: Some(ip.clone()),
            limit: u32::try_from(EVENTS_OF_VISITOR).ok(),
            ..EventQuery::default()
        };
        let events = self.status.manager.events(&query, &apps).await?;
        let sample = self.sample().await;
        let name = self.cloak.visitor(Some(&ip));
        let mut sheet = Masked::new(name.before("Other requests of "));
        sheet.line("Events in 7 days", Safe::number(found.events));
        sheet.line("Of these, blocked", Safe::number(found.blocked));
        sheet.line(
            "Normal requests that were recorded",
            Safe::number(found.ordinary).and(sample),
        );
        for (rule, count) in &found.rules {
            let rule = self.cloak.rule(rule);
            sheet.line("Rule", rule.after(", events: ").and(Safe::number(*count)));
        }
        for event in &events {
            let row = self.event_row(event);
            sheet.row(row);
        }
        Ok(sheet)
    }

    async fn statistics(&mut self, alias: Option<&str>, hours: Option<u32>) -> Outcome<Masked> {
        let app = self.app(alias)?;
        let apps = self.caller.chosen_apps(app.as_ref())?;
        let query = StatisticsQuery {
            app,
            hours: Some(period(hours)),
            ..StatisticsQuery::default()
        };
        let found = self.status.manager.statistics(&query, &apps).await?;
        let cloak = &mut self.cloak;
        let mut sheet = Masked::new(Safe::fixed("Statistics"));
        sheet.line("Since", Safe::time(found.since));
        sheet.line("Requests", describe(&found.totals));
        let previous = found.previous.as_ref().map(describe);
        sheet.maybe("In the period before", previous);
        for app in found.apps.iter().take(TOP) {
            let name = cloak.app(&app.app);
            let counts = counted(app.requests, app.blocked, " requests, ");
            sheet.row([name, counts]);
        }
        for item in found.categories.iter().take(TOP) {
            let name = cloak.text(&item.name);
            sheet.line(
                "Kind",
                Safe::join([name, happened(item.events, item.blocked)], ", "),
            );
        }
        for item in found.countries.iter().take(TOP) {
            if let Some(country) = Cloak::country(Some(&item.name)) {
                let row = [country, happened(item.events, item.blocked)];
                sheet.line("Country", Safe::join(row, ", "));
            }
        }
        for item in found.clients.iter().take(TOP) {
            let row = [
                cloak.visitor(Some(&item.ip)),
                happened(item.events, item.blocked),
            ];
            sheet.line("Visitor", Safe::join(row, ", "));
        }
        for item in found.paths.iter().take(TOP) {
            let row = [
                cloak.app(&item.app),
                cloak.path(&item.path),
                happened(item.events, item.blocked),
            ];
            sheet.line("Page", Safe::join(row, ", "));
        }
        for item in found.rules.iter().take(TOP) {
            let row = [cloak.rule(&item.id), happened(item.events, item.blocked)];
            sheet.line("Rule", Safe::join(row, ", "));
        }
        Ok(sheet)
    }

    async fn mistakes(&mut self) -> Outcome<Masked> {
        let mut list = self.status.manager.false_positives().await?;
        #[cfg(test)]
        if let Some(planted) = self.status.advisor.planted() {
            list = planted.mistakes;
        }
        list.retain(|item| self.caller.sees(&item.app));
        self.seen.mistakes.clone_from(&list);
        let mut sheet = Masked::new(Safe::fixed("Groups of events that may be mistakes"));
        for item in list.iter().take(LINES) {
            sheet.row([
                self.cloak.app(&item.app),
                Cloak::word(&item.method, &METHODS),
                self.cloak.path(&item.path),
                self.cloak.rule(&item.rule),
                self.cloak.place(&item.location),
                counted(item.events, item.clients, " events, visitors: "),
                Safe::time(item.last).before("last at "),
                self.cloak.text(&item.why),
                self.cloak
                    .alias(Kind::Event, &item.example)
                    .before("for example "),
            ]);
        }
        sheet.more(list.len().saturating_sub(LINES));
        Ok(sheet.or("There are none"))
    }

    async fn rules(&mut self) -> Outcome<Masked> {
        let list = self.status.manager.rules(&self.caller.apps).await?;
        let mut sheet = Masked::new(Safe::fixed("Rules"));
        for rule in list.iter().take(LINES) {
            let mut row = vec![
                self.cloak.rule(&rule.id),
                self.cloak.text(&rule.name),
                Cloak::word(&rule.mode.to_string(), &MODES),
                Safe::number(rule.score.into()).before("score "),
            ];
            let apps = rule.apps.iter().filter(|app| self.caller.sees(app));
            let apps: Vec<_> = apps.map(|app| self.cloak.app(app)).collect();
            row.push(match rule.apps.is_empty() {
                true => Safe::fixed("all applications"),
                false => Safe::join(apps, ", ").before("only "),
            });
            row.extend(
                rule.hits
                    .map(|hits| Safe::number(hits).before("events in 7 days: ")),
            );
            if rule.ended {
                row.push(Safe::fixed("has ended"));
            }
            sheet.row(row);
        }
        sheet.more(list.len().saturating_sub(LINES));
        Ok(sheet.or("There are none"))
    }

    async fn readiness(&mut self) -> Outcome<Masked> {
        let mut list = self.status.manager.readiness().await?;
        #[cfg(test)]
        if let Some(planted) = self.status.advisor.planted() {
            list = planted.readiness;
        }
        list.retain(|item| self.caller.sees(&item.app));
        self.seen.readiness.clone_from(&list);
        let title = "Rules that only record, and whether they are ready to block";
        let mut sheet = Masked::new(Safe::fixed(title));
        for item in list.iter().take(LINES) {
            sheet.row([
                self.cloak.app(&item.app),
                self.cloak.rule(&item.rule),
                Cloak::word(&item.state, &["ready", "review", "waiting"]),
                self.cloak.text(&item.why),
                counted(item.requests, item.events, " requests, events: "),
            ]);
        }
        sheet.more(list.len().saturating_sub(LINES));
        Ok(sheet.or("There are none"))
    }

    async fn exceptions(&mut self) -> Outcome<Masked> {
        let mut list = self.status.manager.exceptions().await?;
        list.retain(|item| self.caller.sees(&item.app));
        // Those that still work, the first to end at the top.
        list.sort_by_key(|item| (item.state != "active", item.expires));
        let mut sheet = Masked::new(Safe::fixed("Exceptions, the first to end at the top"));
        for item in list.iter().take(LINES) {
            let mut row = vec![
                Cloak::word(&item.state, &["active", "expired", "revoked"]),
                self.cloak.app(&item.app),
                self.cloak.path(&item.path),
            ];
            row.extend(
                item.rules
                    .iter()
                    .take(TOP)
                    .map(|rule| self.cloak.rule(rule)),
            );
            row.push(match &item.location {
                Some(location) => self.cloak.place(location),
                None => Safe::fixed("the whole request"),
            });
            row.extend([
                Safe::time(item.expires).before("ends "),
                Safe::number(item.used).before("used "),
                self.cloak.person(&item.owner).before("made by "),
                self.cloak.text(&item.reason).before("reason: "),
            ]);
            sheet.row(row);
        }
        sheet.more(list.len().saturating_sub(LINES));
        Ok(sheet.or("There are none"))
    }

    async fn access(&mut self) -> Outcome<Masked> {
        let list = self.status.manager.access(&self.caller.apps).await?.entries;
        let mut sheet = Masked::new(Safe::fixed("Lists of IPs, countries, and networks"));
        for item in list.iter().take(LINES) {
            let value = match item.kind.as_str() {
                "country" => Cloak::country(Some(&item.value)),
                "ip" if item.value.parse::<std::net::IpAddr>().is_ok() => {
                    Some(self.cloak.visitor(Some(&item.value)))
                }
                "ip" => Some(Safe::fixed("a range of IPs")),
                _ => Some(Safe::fixed("a network")),
            };
            let mut row = vec![
                Cloak::word(&item.list, &["allow", "deny", "only"]),
                value.unwrap_or(Safe::fixed("other")),
                match &item.app {
                    Some(app) => self.cloak.app(app),
                    None => Safe::fixed("all applications"),
                },
                self.cloak.text(&item.reason).before("reason: "),
            ];
            row.extend(item.expires.map(|time| Safe::time(time).before("ends ")));
            row.extend(item.used.map(|used| Safe::number(used).before("used ")));
            sheet.row(row);
        }
        sheet.more(list.len().saturating_sub(LINES));
        Ok(sheet.or("They are empty"))
    }

    async fn settings(&mut self, alias: &str) -> Outcome<Masked> {
        // They would be those of another server.
        #[cfg(test)]
        if self.status.advisor.planted().is_some() {
            return Err(missing(Kind::App));
        }
        let app = self.app(Some(alias))?.ok_or_else(|| missing(Kind::App))?;
        let detail = match self.status.manager.app(&app).await {
            Err(Refusal::NotFound(_)) => return Err(missing(Kind::App)),
            other => other?,
        };
        let name = self.cloak.app(&app);
        let mut sheet = Masked::new(name.before("Settings of "));
        let settings = &detail.settings;
        let present = |present: bool| Safe::fixed(if present { "yes" } else { "no" });
        sheet.line("Domains", number(settings.domains.len()));
        sheet.line("Servers", number(settings.upstreams.len()));
        sheet.line("HTTPS", present(settings.tls.is_some()));
        sheet.line(
            "Asks visitors to sign in first",
            present(settings.gate.is_some()),
        );
        let mut values = serde_json::to_value(settings)
            .map_err(|error| Refusal::Unavailable(error.to_string()))?;
        if let Some(values) = values.as_object_mut() {
            values.retain(|key, _| SETTINGS.contains(&key.as_str()));
        }
        self.cloak.settings(&values, &mut sheet);
        Ok(sheet)
    }

    async fn changes(&mut self, version: Option<i64>) -> Outcome<Masked> {
        let manager = &self.status.manager;
        let list = manager.versions().await?;
        let Some(wanted) = version else {
            let mut sheet = Masked::new(Safe::fixed("Versions of the configuration"));
            for item in list.iter().take(LINES) {
                sheet.row([
                    version_name(item.id),
                    Safe::time(item.time),
                    self.cloak.person(&item.actor),
                    self.cloak.text(&item.note),
                ]);
            }
            sheet.more(list.len().saturating_sub(LINES));
            return Ok(sheet.or("There are none"));
        };
        if !list.iter().any(|item| item.id == wanted) {
            return Err(Refusal::NotFound("there is no such version".into()));
        }
        let before = list
            .iter()
            .map(|item| item.id)
            .filter(|id| *id < wanted)
            .max();
        let new = manager.version(wanted).await?.yaml;
        let old = match before {
            Some(before) => manager.version(before).await?.yaml,
            None => new.clone(),
        };
        let title = version_name(wanted).before("What changed in ");
        let mut sheet = Masked::new(title);
        self.cloak.changes(&diff(&old, &new), &mut sheet);
        Ok(sheet.or("Nothing, or there is no version before it"))
    }

    async fn security_check(&mut self) -> Outcome<Masked> {
        #[cfg(test)]
        let planted = self
            .status
            .advisor
            .planted()
            .map(|planted| planted.findings);
        #[cfg(not(test))]
        let planted = None;
        let findings = match planted {
            Some(findings) => findings,
            None => self.status.manager.doctor().await,
        };
        self.seen.findings.clone_from(&findings);
        let mut sheet = Masked::new(Safe::fixed("Security check"));
        for item in findings.iter().take(LINES) {
            let mut row = vec![
                Cloak::word(&item.level, &["critical", "medium", "info", "ok"]),
                match &item.app {
                    Some(app) => self.cloak.app(app),
                    None => Safe::fixed("whole server"),
                },
            ];
            let texts = [&item.title, &item.evidence, &item.impact, &item.fix];
            let texts = texts.into_iter().filter(|text| !text.is_empty());
            row.extend(texts.map(|text| self.cloak.text(text)));
            sheet.row(row);
        }
        sheet.more(findings.len().saturating_sub(LINES));
        Ok(sheet.or("Nothing was found"))
    }

    async fn audit_log(&mut self, hours: Option<u32>) -> Outcome<Masked> {
        let filter = AuditFilter {
            since: now() - i64::from(period(hours)) * HOUR,
            limit: u32::try_from(LINES).unwrap_or(1),
            ..AuditFilter::default()
        };
        let list = self.status.manager.audit_entries(&filter).await?;
        let mut sheet = Masked::new(Safe::fixed("Audit log, the newest first"));
        for item in &list {
            let mut row = vec![
                Safe::time(item.time),
                self.cloak.person(&item.actor),
                Cloak::word(&item.interface, &["web", "cli", "tui", "api", "system"]),
                self.cloak.text(&item.action),
                Cloak::word(&item.result, &["ok", "refused", "denied"]),
            ];
            let texts = [&item.object, &item.detail].into_iter();
            let texts = texts.filter(|text| !text.is_empty());
            row.extend(texts.map(|text| self.cloak.text(text)));
            sheet.row(row);
        }
        Ok(sheet.or("Nothing happened"))
    }

    async fn people(&mut self) -> Outcome<Masked> {
        let list = self.status.accounts.users().await?;
        let mut sheet = Masked::new(Safe::fixed("People who can sign in"));
        for item in list.iter().take(LINES) {
            let apps = item.apps.iter().map(|app| self.cloak.app(app));
            let apps: Vec<_> = apps.collect();
            sheet.row([
                self.cloak.person(&item.email),
                Cloak::word(&item.role, &["viewer", "operator", "admin"]),
                Cloak::word(&item.state, &["active", "reset", "disabled"]),
                match apps.is_empty() {
                    true => Safe::fixed("all applications"),
                    false => Safe::join(apps, ", ").before("only "),
                },
                match item.last_login {
                    Some(time) => Safe::time(time).before("last sign-in "),
                    None => Safe::fixed("never signed in"),
                },
            ]);
        }
        sheet.more(list.len().saturating_sub(LINES));
        Ok(sheet.or("There are none"))
    }
}

/// What has to be masked at this moment.
async fn cloak(status: &Status, caller: &Caller) -> Outcome<Cloak> {
    let config = status.manager.config().await;
    let users = status.accounts.users().await?;
    let people: Vec<_> = users
        .into_iter()
        .map(|user| (user.name, user.email))
        .collect();
    let cloak = Cloak::new(&config, &people, |app| caller.sees(app));
    if !cloak.is_ready() {
        return Err(Refusal::Unavailable(
            "the names to mask could not be prepared, so nothing can be shown".into(),
        ));
    }
    Ok(cloak)
}

/// The same for what does not exist and for what may not be seen.
fn missing(kind: Kind) -> Refusal {
    Refusal::NotFound(format!("there is no such {}", kind.word()))
}

fn stages_of(incident: &Incident) -> Safe {
    let stages = incident.stages.iter();
    Safe::join(
        stages.map(|stage| Safe::fixed(stage_name(&stage.stage))),
        ", ",
    )
}

fn period(hours: Option<u32>) -> u32 {
    hours.unwrap_or(WEEK).clamp(1, LONGEST_HOURS)
}

fn number(count: usize) -> Safe {
    Safe::number(u64::try_from(count).unwrap_or(u64::MAX))
}

fn version_name(id: i64) -> Safe {
    Safe::number(u64::try_from(id).unwrap_or(0)).before("version ")
}

fn counted(first: u64, second: u64, between: &'static str) -> Safe {
    Safe::number(first).after(between).and(Safe::number(second))
}

fn happened(events: u64, blocked: u64) -> Safe {
    counted(events, blocked, " events, blocked: ")
}

fn describe(totals: &Totals) -> Safe {
    let parts = [
        Safe::number(totals.requests),
        Safe::number(totals.blocked).before("blocked "),
        Safe::number(totals.flagged).before("recorded as attack "),
        Safe::number(totals.client_errors).before("refused by the application "),
        Safe::number(totals.server_errors).before("server errors "),
    ];
    Safe::join(parts, ", ")
}
