// SPDX-License-Identifier: AGPL-3.0-only
//! What a report says. It is written for people who know their website and not the words of
//! security: short sentences, what happened first, and what to do about it.
//!
//! Every number comes from stored events. Where the WAF cannot know something, the text says so.

use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};
use rakitra_client::{Incident, IncidentStage, IncidentStep, STAGES};

use super::{Block, Column, Document, Language, Line, Link, Look, State, Subject};

/// Writes times for one place in the world, in one language.
struct Clock<'a> {
    zone: &'a TimeZone,
    language: Language,
}

impl Clock<'_> {
    fn local(&self, time: i64) -> ZonedDateTime {
        let time = Timestamp::from_millisecond(time).unwrap_or(Timestamp::UNIX_EPOCH);
        time.to_zoned_datetime(self.zone.clone())
    }

    fn day_as(&self, form: &str, time: i64) -> String {
        let time = self.local(time);
        let month = self.language.say(&format!("month.{}", time.month()));
        let (day, year) = (time.day().to_string(), time.year().to_string());
        let values = [("day", &*day), ("month", month), ("year", &year)];
        self.language.fill(form, &values)
    }

    /// `29 December 2026`
    fn day(&self, time: i64) -> String {
        self.day_as("day", time)
    }

    /// `10:02`
    fn hour(&self, time: i64) -> String {
        self.local(time).strftime("%H:%M").to_string()
    }

    /// `10:02:11`
    fn second(&self, time: i64) -> String {
        self.local(time).strftime("%H:%M:%S").to_string()
    }

    fn moment(&self, day: &str, time: i64) -> String {
        let hour = self.hour(time);
        self.language
            .fill("moment", &[("day", day), ("hour", &hour)])
    }

    fn full(&self, time: i64) -> String {
        self.moment(&self.day(time), time)
    }

    fn same_day(&self, one: i64, other: i64) -> bool {
        self.local(one).date() == self.local(other).date()
    }

    /// `Asia/Jakarta (UTC+07:00)`, as it was at this time.
    fn zone(&self, time: i64) -> String {
        let time = self.local(time);
        if time.offset().is_zero() && self.zone.iana_name().is_none_or(|name| name == "UTC") {
            return "UTC".into();
        }
        let offset = time.strftime("UTC%:z").to_string();
        match self.zone.iana_name() {
            Some(name) => format!("{name} ({offset})"),
            None => offset,
        }
    }

    /// `at 10:02`, or `between 10:02 and 10:09`.
    fn span(&self, first: i64, last: i64) -> String {
        let (from, to) = if self.same_day(first, last) {
            (self.hour(first), self.hour(last))
        } else {
            (self.full(first), self.full(last))
        };
        if from == to {
            self.language.fill("span.at", &[("from", &from)])
        } else {
            let values = [("from", &*from), ("to", &to)];
            self.language.fill("span.between", &values)
        }
    }
}

/// What a finding means, by its English name.
fn meaning(title: &str) -> &'static str {
    match title {
        "SQL injection" => "means.sql",
        "XSS" => "means.xss",
        "Command injection" | "PHP injection" | "Code injection" => "means.command",
        "Path traversal" => "means.path",
        "Remote file inclusion" => "means.include",
        "SSRF" => "means.ssrf",
        "Webshell" => "means.webshell",
        "Upload" => "means.upload",
        "XXE" => "means.xxe",
        "LDAP injection" => "means.ldap",
        "XPath injection" => "means.xpath",
        "CRLF injection" => "means.crlf",
        "Session fixation" => "means.session",
        "Data leak" => "means.data",
        "Error leak" => "means.error",
        "Broken body" => "means.body",
        "Scanning" | "Scanner" => "means.scan",
        "Repeated request" => "means.repeat",
        "Too many sign-in attempts" => "means.sign_in",
        "Too many requests" => "means.rate",
        "Request too large" => "means.size",
        "Country not allowed"
        | "Network not allowed"
        | "Not on the allow list"
        | "IP on the deny list" => "means.place",
        "Known bad address" => "means.threat",
        "GraphQL limit" => "means.graphql",
        "Unknown gRPC method" | "Not on the API list" => "means.api",
        "Could not be checked" => "means.failed",
        _ => "means.other",
    }
}

fn stage<'a>(incident: &'a Incident, id: &str) -> Option<&'a IncidentStage> {
    incident.stages.iter().find(|stage| stage.stage == id)
}

/// The stage of the chain that the visitor reached.
fn furthest(incident: &Incident) -> Option<&IncidentStage> {
    let mut stages = incident.stages.iter();
    stages.rfind(|stage| stage.stage != "other")
}

fn facts(subject: &Subject, clock: &Clock) -> Block {
    let language = subject.language;
    let incident = &subject.detail.incident;
    let country = incident.country.as_deref();
    let mut visitor = Line::default().code(&incident.client);
    if let Some(name) = country.and_then(|code| language.country(code)) {
        visitor = visitor.plain(&format!("{}{name}", language.say("list.comma")));
    }
    if let Some(asn) = incident.asn {
        let network = language.fill("facts.network", &[("number", &asn.to_string())]);
        visitor = visitor.plain(&format!("{}{network}", language.say("list.comma")));
    }
    let passed = incident.not_blocked.to_string();
    let total = match incident.not_blocked {
        0 => language.count("total.blocked", incident.events, &[]),
        _ => language.count("total.passed", incident.events, &[("passed", &passed)]),
    };
    let made = clock.full(subject.made);
    let made = language.fill(
        "facts.made.by",
        &[("time", &made), ("author", &subject.author)],
    );
    Block::Facts(vec![
        (language.say("facts.visitor"), visitor),
        (
            language.say("facts.apps"),
            language.list(&incident.apps).into(),
        ),
        (
            language.say("facts.started"),
            clock.full(incident.first).into(),
        ),
        (
            language.say("facts.ended"),
            clock.full(incident.last).into(),
        ),
        (language.say("facts.requests"), total.into()),
        (
            language.say("facts.zone"),
            clock.zone(incident.first).into(),
        ),
        (language.say("facts.made"), made.into()),
    ])
}

fn chain(incident: &Incident, language: Language) -> Block {
    let links = STAGES.iter().filter(|(id, _)| *id != "other");
    let links = links.map(|(id, _)| {
        let seen = stage(incident, id);
        Link {
            name: language.say(&format!("chain.{id}")),
            requests: seen.map_or(0, |stage| stage.events),
            state: match seen {
                None => State::NotSeen,
                Some(stage) if stage.not_blocked == 0 => State::Blocked,
                Some(stage) => State::NotBlocked(stage.not_blocked),
            },
        }
    });
    Block::Chain(links.collect())
}

fn who_and_when(incident: &Incident, clock: &Clock) -> String {
    let language = clock.language;
    let country = incident.country.as_deref();
    let visitor = match country.and_then(|code| language.country(code)) {
        Some(name) => language.fill("who.visitor.from", &[("country", name)]),
        None => language.say("who.visitor").into(),
    };
    let what = language.count("who.what", incident.events, &[]);
    let apps = match u64::try_from(incident.apps.len()) {
        Ok(count @ 4..) => language.count("who.apps", count, &[]),
        _ => language.list(&incident.apps),
    };
    let common = [("visitor", &*visitor), ("what", &what), ("apps", &apps)];
    if clock.same_day(incident.first, incident.last) {
        let day = clock.day(incident.first);
        let span = clock.span(incident.first, incident.last);
        let values = [&common[..], &[("day", &day), ("span", &span)]].concat();
        language.fill("who.day", &values)
    } else {
        let (from, to) = (clock.full(incident.first), clock.full(incident.last));
        let values = [&common[..], &[("from", &from), ("to", &to)]].concat();
        language.fill("who.days", &values)
    }
}

fn result(events: u64, not_blocked: u64, language: Language) -> String {
    let name = match (events, not_blocked) {
        (1, 0) => "result.one.blocked",
        (1, _) => "result.one.passed",
        (_, 0) => "result.all.blocked",
        (all, passed) if all == passed => "result.all.passed",
        (all, passed) => {
            let blocked = (all - passed).to_string();
            return language.count("result.some", passed, &[("blocked", &blocked)]);
        }
    };
    language.say(name).into()
}

/// How far the visitor got, and what that means for the reader.
fn how_far(incident: &Incident, steps: &[IncidentStep], language: Language) -> String {
    let Some(last) = furthest(incident) else {
        return language.say("far.none").into();
    };
    let end = if last.not_blocked > 0 {
        "passed"
    } else {
        "blocked"
    };
    match &*last.stage {
        "exploit" => {
            let mut found: Vec<String> = Vec::new();
            for step in steps.iter().filter(|step| step.stage == "exploit") {
                let title = language.title(&step.title);
                if !found.iter().any(|known| known == title) {
                    found.push(title.into());
                }
            }
            found.truncate(3);
            let kinds = if found.is_empty() {
                String::new()
            } else {
                language.fill("far.kinds", &[("list", &language.list(&found))])
            };
            language.fill(&format!("far.exploit.{end}"), &[("kinds", &kinds)])
        }
        stage @ ("leak" | "plant" | "sign_in") => {
            language.say(&format!("far.{stage}.{end}")).into()
        }
        _ => language.say("far.probe").into(),
    }
}

fn counted(stage: &IncidentStage, clock: &Clock) -> String {
    let language = clock.language;
    let result = match (stage.events, stage.not_blocked) {
        (1, 0) => language.say("counted.one.blocked").into(),
        (1, _) => language.say("counted.one.passed").into(),
        (_, 0) => language.say("counted.all.blocked").into(),
        (all, passed) if all == passed => language.say("counted.all.passed").into(),
        (_, passed) => language.count("counted.some", passed, &[]),
    };
    let span = clock.span(stage.first, stage.last);
    let count = language.count("counted", stage.events, &[("span", &span)]);
    format!("{count}{}{result}", language.say("gap"))
}

fn columns(language: Language, columns: &[(&str, u16)]) -> Vec<Column> {
    let columns = columns.iter().map(|(name, share)| Column {
        name: language.say(&format!("column.{name}")),
        share: *share,
    });
    columns.collect()
}

/// What was found, with what it means. The most frequent comes first.
fn findings(steps: &[IncidentStep], language: Language) -> Block {
    let mut found: Vec<(&str, u64, u64)> = Vec::new();
    for step in steps {
        let passed = if step.action == "blocked" {
            0
        } else {
            step.events
        };
        match found.iter_mut().find(|(title, ..)| *title == step.title) {
            Some((_, events, not_blocked)) => {
                *events += step.events;
                *not_blocked += passed;
            }
            None => found.push((&step.title, step.events, passed)),
        }
    }
    found.sort_by_key(|(_, events, _)| std::cmp::Reverse(*events));
    let rows = found.into_iter().map(|(title, events, passed)| {
        vec![
            Line::default().strong(language.title(title)),
            language.say(meaning(title)).into(),
            events.to_string().into(),
            passed.to_string().into(),
        ]
    });
    Block::Table {
        columns: columns(
            language,
            &[
                ("found", 25),
                ("means", 47),
                ("requests", 13),
                ("passed", 15),
            ],
        ),
        rows: rows.collect(),
    }
}

fn timeline(incident: &Incident, steps: &[IncidentStep], clock: &Clock) -> Block {
    let language = clock.language;
    let one_day = clock.same_day(incident.first, incident.last);
    let several = incident.apps.len() > 1;
    let rows = steps.iter().map(|step| {
        let time = if one_day {
            clock.second(step.first)
        } else {
            // Without the year, which is at the top.
            clock.moment(&clock.day_as("day.short", step.first), step.first)
        };
        let mut found = Line::default().plain(language.title(&step.title));
        if step.events > 1 {
            let count = match step.pages {
                1 => language.count("step.requests", step.events, &[]),
                pages => {
                    let pages = pages.to_string();
                    language.count("step.pages", step.events, &[("pages", &pages)])
                }
            };
            found = found.plain(&format!("{}{count}", language.say("gap")));
        }
        let mut request = Line::default();
        if several {
            request = request.plain(&format!("{}: ", step.app));
        }
        let result = if step.action == "blocked" {
            Line::from(language.say("step.blocked"))
        } else {
            Line::default().strong(language.say("step.passed"))
        };
        vec![
            time.into(),
            found,
            request.code(&format!("{} {}", step.method, step.path)),
            result,
            Line::default().code(&step.event),
        ]
    });
    Block::Table {
        columns: columns(
            language,
            &[
                ("time", 13),
                ("found", 24),
                ("first", 28),
                ("result", 15),
                ("event", 20),
            ],
        ),
        rows: rows.collect(),
    }
}

fn next(subject: &Subject, clock: &Clock) -> Vec<Line> {
    let language = subject.language;
    let incident = &subject.detail.incident;
    let passed = |id| stage(incident, id).filter(|stage| stage.not_blocked > 0);
    // Only where something of that stage was let through.
    let apps = |id: &str| {
        let mut apps: Vec<String> = Vec::new();
        for step in &subject.detail.steps {
            if step.stage == id && step.action != "blocked" && !apps.contains(&step.app) {
                apps.push(step.app.clone());
            }
        }
        // The steps may be missing, when there are too many.
        language.list(if apps.is_empty() {
            &incident.apps
        } else {
            &apps
        })
    };
    let client = [("client", &*incident.client, Look::Code)];
    let mut steps: Vec<Line> = Vec::new();
    if passed("plant").is_some() {
        steps.push(
            language
                .fill("next.plant", &[("apps", &apps("plant"))])
                .into(),
        );
    }
    if passed("leak").is_some() {
        steps.push(language.say("next.leak").into());
    }
    if let Some(stage) = passed("exploit") {
        let time = clock.full(stage.first);
        let values = [("apps", &*apps("exploit")), ("time", &time)];
        steps.push(language.fill("next.exploit", &values).into());
    }
    if passed("sign_in").is_some() {
        steps.push(language.line("next.sign_in", &client));
    }
    if !subject.recording.is_empty() {
        let count = u64::try_from(subject.recording.len()).unwrap_or(u64::MAX);
        let apps = language.list(&subject.recording);
        let text = language.count("next.recording", count, &[("apps", &apps)]);
        steps.push(text.into());
    } else if incident.not_blocked > 0 {
        steps.push(language.say("next.passed").into());
    }
    if incident.level != "low" {
        steps.push(language.line("next.block", &client));
    }
    if incident.level == "low" && incident.not_blocked == 0 {
        steps.push(language.say("next.nothing").into());
    }
    let days = u64::try_from(subject.kept_days).unwrap_or_default();
    steps.push(language.count("next.keep", days, &[]).into());
    steps
}

fn limits(left_out: u64, language: Language) -> Vec<Block> {
    let mut texts: Vec<Line> = vec![
        language.say("limits.inside").into(),
        language.say("limits.ip").into(),
    ];
    if left_out > 0 {
        texts.push(language.count("limits.missing", left_out, &[]).into());
    }
    texts.into_iter().map(Block::Text).collect()
}

pub(super) fn tell(subject: &Subject) -> Document {
    let language = subject.language;
    let incident = &subject.detail.incident;
    let steps = &subject.detail.steps;
    let clock = Clock {
        zone: &subject.zone,
        language,
    };
    let gap = language.say("gap");
    let head = |name: &str| Block::Heading(language.say(&format!("head.{name}")));
    let summary = format!(
        "{}{gap}{}",
        who_and_when(incident, &clock),
        result(incident.events, incident.not_blocked, language)
    );
    let mut blocks = vec![
        facts(subject, &clock),
        head("summary"),
        Block::Text(summary.into()),
        Block::Text(how_far(incident, steps, language).into()),
        chain(incident, language),
        head("next"),
        Block::Steps(next(subject, &clock)),
        head("happened"),
    ];
    for stage in &incident.stages {
        let id = match &*stage.stage {
            id @ ("probe" | "sign_in" | "exploit" | "plant" | "leak") => id,
            _ => "other",
        };
        let about = language.say(&format!("stage.{id}.about"));
        blocks.push(Block::Subheading(language.say(&format!("stage.{id}"))));
        let text = format!("{about}{gap}{}", counted(stage, &clock));
        blocks.push(Block::Text(text.into()));
    }
    if !steps.is_empty() {
        blocks.push(head("found"));
        blocks.push(findings(steps, language));
        blocks.push(head("timeline"));
        blocks.push(timeline(incident, steps, &clock));
    }
    blocks.push(head("limits"));
    blocks.extend(limits(subject.detail.left_out, language));
    Document {
        language,
        id: incident.id.clone(),
        level: incident.level.clone(),
        blocks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_times_for_a_place() {
        // 2026-12-27 02:14:09 UTC
        let time = 1_798_337_649_000;
        let place = |name: &str| TimeZone::get(name).unwrap();
        let clock = |zone, language| Clock { zone, language };
        let (jakarta, sao_paulo) = (place("Asia/Jakarta"), place("America/Sao_Paulo"));
        let here = clock(&jakarta, Language::English);
        assert_eq!(here.full(time), "27 December 2026, 09:14");
        assert_eq!(here.second(time), "09:14:09");
        assert_eq!(here.zone(time), "Asia/Jakarta (UTC+07:00)");
        assert_eq!(here.span(time, time + 1000), "at 09:14");
        let later = here.span(time, time + 5 * 60_000);
        assert_eq!(later, "between 09:14 and 09:19");
        let there = clock(&sao_paulo, Language::Chinese);
        assert_eq!(there.full(time), "2026年12月26日 23:14");
        assert_eq!(clock(&TimeZone::UTC, Language::Hindi).zone(time), "UTC");
    }
}
