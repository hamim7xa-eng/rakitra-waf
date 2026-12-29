// SPDX-License-Identifier: AGPL-3.0-only
//! What a report says. It is written for people who know their website and not the words of
//! security: short sentences, what happened first, and what to do about it.
//!
//! Every number comes from stored events. Where the WAF cannot know something, the text says so.

use rakitra_client::{Incident, IncidentStage, IncidentStep, STAGES, civil_date};

use super::{Block, Column, Document, Line, Link, State, Subject};

const MINUTE: i64 = 60_000;
const DAY: i64 = 24 * 60 * MINUTE;
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Writes times for one place in the world.
struct Clock(i64);

impl Clock {
    fn local(&self, time: i64) -> i64 {
        time + self.0 * MINUTE
    }

    /// `29 December 2026`
    fn day(&self, time: i64) -> String {
        let (year, month, day) = civil_date(self.local(time));
        let month = usize::try_from(month - 1).ok();
        let month = month.and_then(|index| MONTHS.get(index)).unwrap_or(&"");
        format!("{day} {month} {year}")
    }

    /// `10:02`
    fn hour(&self, time: i64) -> String {
        let minutes = self.local(time).rem_euclid(DAY) / MINUTE;
        format!("{:02}:{:02}", minutes / 60, minutes % 60)
    }

    /// `10:02:11`
    fn second(&self, time: i64) -> String {
        let seconds = self.local(time).rem_euclid(MINUTE) / 1000;
        format!("{}:{seconds:02}", self.hour(time))
    }

    fn full(&self, time: i64) -> String {
        format!("{}, {}", self.day(time), self.hour(time))
    }

    fn same_day(&self, one: i64, other: i64) -> bool {
        self.local(one).div_euclid(DAY) == self.local(other).div_euclid(DAY)
    }

    /// `UTC+07:00`
    fn zone(&self) -> String {
        if self.0 == 0 {
            return "UTC".into();
        }
        let sign = if self.0 < 0 { '-' } else { '+' };
        let minutes = self.0.abs();
        format!("UTC{sign}{:02}:{:02}", minutes / 60, minutes % 60)
    }

    /// `at 10:02`, or `between 10:02 and 10:09`.
    fn span(&self, first: i64, last: i64) -> String {
        let (from, to) = if self.same_day(first, last) {
            (self.hour(first), self.hour(last))
        } else {
            (self.full(first), self.full(last))
        };
        if from == to {
            format!("at {from}")
        } else {
            format!("between {from} and {to}")
        }
    }
}

/// `a, b, and c`
fn list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [one, two] => format!("{one} and {two}"),
        [first @ .., last] => format!("{}, and {last}", first.join(", ")),
    }
}

/// `1 request`, or `12 requests`.
fn requests(count: u64) -> String {
    match count {
        1 => "1 request".into(),
        count => format!("{count} requests"),
    }
}

fn country(code: &str) -> Option<&'static str> {
    include_str!("countries.txt")
        .lines()
        .filter_map(|line| line.split_once(' '))
        .find(|(known, _)| *known == code)
        .map(|(_, name)| name)
}

/// What a finding means, by the name that people see.
fn meaning(title: &str) -> &'static str {
    match title {
        "SQL injection" => "Tries to read or change your database through a form or link.",
        "XSS" => "Tries to run a script in the browser of your other visitors.",
        "Command injection" | "PHP injection" | "Code injection" => {
            "Tries to run commands on your server."
        }
        "Path traversal" => "Tries to read files outside your website, such as passwords.",
        "Remote file inclusion" => "Tries to make your application run a file from elsewhere.",
        "SSRF" => "Tries to reach your internal network through your application.",
        "Webshell" => "Uploads or opens a program that takes over a server.",
        "Upload" => "Uploads a type of file that is not allowed.",
        "XXE" => "Sends XML that makes your server read its own files.",
        "LDAP injection" => "Tries to change a search in your user directory.",
        "XPath injection" => "Tries to change a search in data stored as XML.",
        "CRLF injection" => "Tries to add false headers to an answer of your server.",
        "Session fixation" => "Tries to make someone use a session that the attacker knows.",
        "Data leak" => "An answer contained something that looks like a key or password.",
        "Error leak" => "An answer showed internal error details.",
        "Broken body" => "Sent data that breaks its own format, which can hide an attack.",
        "Scanning" | "Scanner" => "Asks for many pages in a row to find weak spots.",
        "Repeated request" => "Sent a request again that may only be used once.",
        "Too many sign-in attempts" => "Tried to sign in more often than you allow.",
        "Too many requests" => "Sent more requests than you allow.",
        "Request too large" => "Sent more data than you allow.",
        "Country not allowed"
        | "Network not allowed"
        | "Not on the allow list"
        | "IP on the deny list" => "Came from a place that you do not let in.",
        "Known bad address" => "The IP is on a list of dangerous addresses.",
        "GraphQL limit" => "Sent a query that asks for more than you allow.",
        "Unknown gRPC method" | "Not on the API list" => {
            "Used something that is not part of your API."
        }
        "Could not be checked" => "The inspection failed for this request.",
        _ => "Matched a rule for something that visitors have no business with.",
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
    let incident = &subject.detail.incident;
    let mut visitor = Line::default().code(&incident.client);
    if let Some(name) = incident.country.as_deref().and_then(country) {
        visitor = visitor.plain(&format!(", {name}"));
    }
    if let Some(asn) = incident.asn {
        visitor = visitor.plain(&format!(", network AS{asn}"));
    }
    let total = match incident.not_blocked {
        0 => format!("{}, all blocked", incident.events),
        count => format!("{}, of which {count} not blocked", incident.events),
    };
    Block::Facts(vec![
        ("Visitor", visitor),
        ("Applications", list(&incident.apps).into()),
        ("Started", clock.full(incident.first).into()),
        ("Ended", clock.full(incident.last).into()),
        ("Suspicious requests", total.into()),
        ("Time zone", clock.zone().into()),
        (
            "Report made",
            format!("{} by {}", clock.full(subject.made), subject.author).into(),
        ),
    ])
}

fn chain(incident: &Incident) -> Block {
    let links = STAGES.iter().filter(|(id, _)| *id != "other");
    let links = links.map(|(id, name)| {
        let seen = stage(incident, id);
        Link {
            name,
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
    let from = incident.country.as_deref().and_then(country);
    let visitor = from.map_or("a visitor".into(), |name| format!("a visitor from {name}"));
    let what = if incident.events == 1 {
        "one suspicious request".into()
    } else {
        format!("{} suspicious requests", incident.events)
    };
    let apps = if incident.apps.len() > 3 {
        format!("{} applications", incident.apps.len())
    } else {
        list(&incident.apps)
    };
    let span = clock.span(incident.first, incident.last);
    if clock.same_day(incident.first, incident.last) {
        let day = clock.day(incident.first);
        format!("On {day}, {visitor} sent {what} to {apps} {span}.")
    } else {
        // The days are in the span.
        let mut start = span;
        if let Some(letter) = start.get_mut(..1) {
            letter.make_ascii_uppercase();
        }
        format!("{start}, {visitor} sent {what} to {apps}.")
    }
}

fn result(events: u64, not_blocked: u64) -> String {
    match (events, not_blocked) {
        (1, 0) => "Rakitra WAF blocked it.".into(),
        (1, _) => "Rakitra WAF recorded it but let it through.".into(),
        (_, 0) => "Rakitra WAF blocked all of them.".into(),
        (all, passed) if all == passed => {
            "Rakitra WAF recorded them but let all of them through.".into()
        }
        (all, 1) => format!(
            "Rakitra WAF blocked {} of them. It recorded the other one but let it through.",
            all - 1
        ),
        (all, passed) => format!(
            "Rakitra WAF blocked {} of them. It recorded the other {passed} but let them through.",
            all - passed
        ),
    }
}

/// How far the visitor got, and what that means for the reader.
fn how_far(incident: &Incident, steps: &[IncidentStep]) -> String {
    let Some(last) = furthest(incident) else {
        return "The requests broke limits, lists, or rules that you set yourself. Nothing in them \
                points to an attack in several stages."
            .into();
    };
    let passed = last.not_blocked > 0;
    match (&*last.stage, passed) {
        ("leak", true) => {
            "The most serious finding is an answer of the application with something that looks \
             like a key or password. That answer reached the visitor."
        }
        ("leak", false) => {
            "The most serious finding is an answer of the application with something that looks \
             like a key or password. Rakitra WAF held that answer back."
        }
        ("plant", true) => {
            "The most serious requests tried to put a program on the server or to open one. Not \
             all of them were blocked, so the server has to be checked."
        }
        ("plant", false) => {
            "The most serious requests tried to put a program on the server or to open one. All of \
             those were blocked."
        }
        ("exploit", passed) => {
            let mut found: Vec<String> = Vec::new();
            for step in steps.iter().filter(|step| step.stage == "exploit") {
                if !found.contains(&step.title) {
                    found.push(step.title.clone());
                }
            }
            found.truncate(3);
            let kinds = if found.is_empty() {
                String::new()
            } else {
                format!(", with {}", list(&found))
            };
            let end = if passed {
                "Not all of them were blocked, so the application has to be checked."
            } else {
                "None of those got through."
            };
            return format!("The most serious requests attacked the application{kinds}. {end}");
        }
        ("sign_in", true) => {
            "The visitor tried to sign in many times or repeated earlier requests, and not all of \
             that was blocked. There was no attack on the application itself."
        }
        ("sign_in", false) => {
            "The visitor tried to sign in many times or repeated earlier requests. There was no \
             attack on the application itself."
        }
        _ => {
            "The visitor was looking for weak spots. There was no attack on the application after \
             that."
        }
    }
    .into()
}

fn about_stage(id: &str) -> (&'static str, &'static str) {
    match id {
        "probe" => (
            "Looking around",
            "The visitor asked for pages and files that ordinary visitors do not open. Attackers \
             do this to find out what runs on a server.",
        ),
        "sign_in" => (
            "Trying to sign in",
            "The visitor tried to sign in too often, or sent an earlier request again. This is how \
             attackers guess passwords and reuse old sessions.",
        ),
        "exploit" => (
            "Attacking the application",
            "The visitor sent input that is meant to make the application do something it should \
             not do, such as giving away data.",
        ),
        "plant" => (
            "Planting a program",
            "The visitor tried to upload or open a file that could run on the server. An attacker \
             uses such a program to come back later.",
        ),
        "leak" => (
            "Leaking data",
            "The application answered with something that looks like a key or password. The \
             visitor may have caused this, or the page may always show it.",
        ),
        _ => (
            "Other requests",
            "These requests broke a limit, a list, or a rule of your own. They are listed because \
             the same visitor sent them in the same period.",
        ),
    }
}

fn counted(stage: &IncidentStage, clock: &Clock) -> String {
    let result = match (stage.events, stage.not_blocked) {
        (1, 0) => "It was blocked.".into(),
        (1, _) => "It was not blocked.".into(),
        (_, 0) => "All were blocked.".into(),
        (all, passed) if all == passed => "None were blocked.".into(),
        (_, passed) => format!("{passed} of them got through."),
    };
    format!(
        "There {} {} {}. {result}",
        if stage.events == 1 { "was" } else { "were" },
        requests(stage.events),
        clock.span(stage.first, stage.last),
    )
}

/// What was found, with what it means. The most frequent comes first.
fn findings(steps: &[IncidentStep]) -> Block {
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
            Line::default().strong(title),
            meaning(title).into(),
            events.to_string().into(),
            passed.to_string().into(),
        ]
    });
    Block::Table {
        columns: vec![
            Column {
                name: "What was found",
                share: 25,
            },
            Column {
                name: "What it means",
                share: 47,
            },
            Column {
                name: "Requests",
                share: 13,
            },
            Column {
                name: "Not blocked",
                share: 15,
            },
        ],
        rows: rows.collect(),
    }
}

fn timeline(incident: &Incident, steps: &[IncidentStep], clock: &Clock) -> Block {
    let one_day = clock.same_day(incident.first, incident.last);
    let several = incident.apps.len() > 1;
    let rows = steps.iter().map(|step| {
        let time = if one_day {
            clock.second(step.first)
        } else {
            let day = clock.day(step.first);
            // Without the year, which is at the top.
            let day = day.rsplit_once(' ').map_or("", |(day, _)| day);
            format!("{day}, {}", clock.hour(step.first))
        };
        let mut found = Line::default().plain(&step.title);
        if step.events > 1 {
            found = found.plain(&match step.pages {
                1 => format!(" ({})", requests(step.events)),
                pages => format!(" ({} to {pages} pages)", requests(step.events)),
            });
        }
        let mut request = Line::default();
        if several {
            request = request.plain(&format!("{}: ", step.app));
        }
        let result = if step.action == "blocked" {
            Line::from("Blocked")
        } else {
            Line::default().strong("Not blocked")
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
        columns: vec![
            Column {
                name: "Time",
                share: 13,
            },
            Column {
                name: "What was found",
                share: 24,
            },
            Column {
                name: "First request",
                share: 28,
            },
            Column {
                name: "Result",
                share: 15,
            },
            Column {
                name: "Event",
                share: 20,
            },
        ],
        rows: rows.collect(),
    }
}

fn next(subject: &Subject, clock: &Clock) -> Vec<Line> {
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
        list(if apps.is_empty() {
            &incident.apps
        } else {
            &apps
        })
    };
    let mut steps: Vec<Line> = Vec::new();
    if passed("plant").is_some() {
        steps.push(
            format!(
                "Look for new or changed files on the server of {}, first of all in the upload \
                 folders. Remove what nobody on your team put there.",
                apps("plant")
            )
            .into(),
        );
    }
    if passed("leak").is_some() {
        steps.push(
            "Replace the key or password that the application showed. Then find out why that page \
             shows it. The timeline has the address of the page."
                .into(),
        );
    }
    if let Some(stage) = passed("exploit") {
        steps.push(
            format!(
                "Open the logs of {} from {} on, and look up the requests that say \"Not \
                 blocked\" in the timeline. Errors, unknown accounts, and changed data are signs \
                 that an attack worked.",
                apps("exploit"),
                clock.full(stage.first)
            )
            .into(),
        );
    }
    if passed("sign_in").is_some() {
        steps.push(
            Line::from("Check whether someone signed in from ")
                .code(&incident.client)
                .plain(". If so, change the password of that account and end its sessions."),
        );
    }
    if !subject.recording.is_empty() {
        let (verb, them) = if subject.recording.len() == 1 {
            ("does", "it")
        } else {
            ("do", "them")
        };
        steps.push(
            format!(
                "At the moment, {} {verb} not block attacks. Open \"Ready to block?\" in Rakitra \
                 WAF, and switch {them} to Protect when real visitors are not affected.",
                list(&subject.recording)
            )
            .into(),
        );
    } else if incident.not_blocked > 0 {
        steps.push(
            "Open the events that were not blocked in Rakitra WAF. The rule may only record, or \
             the score stayed below the limit of the application."
                .into(),
        );
    }
    if incident.level != "low" {
        steps.push(Line::from("Block ").code(&incident.client).plain(
            " for a few days under \"IPs and countries\", if nobody on your team knows this \
                 visitor. Other people may use the same IP, so choose an end date.",
        ));
    }
    if incident.level == "low" && incident.not_blocked == 0 {
        steps.push("You do not have to do anything. Everything was blocked.".into());
    }
    steps.push(
        format!(
            "Keep this report if you may need it later. Rakitra WAF deletes the events after {} \
             days.",
            subject.kept_days
        )
        .into(),
    );
    steps
}

fn limits(left_out: u64) -> Vec<Block> {
    let mut texts = vec![
        "Rakitra WAF only sees web requests. It cannot see what happens inside the server, so \
         \"not blocked\" does not mean that an attack worked."
            .to_owned(),
        "Requests are put together when they come from the same IP with at most 30 minutes between \
         them. Several people can share an IP, and one attacker can use many."
            .to_owned(),
    ];
    if left_out > 0 {
        let (count, them) = match left_out {
            1 => ("1 event is".to_owned(), "it"),
            count => (format!("{count} events are"), "them"),
        };
        texts.push(format!(
            "{count} missing from the tables, because there were too many or they were deleted \
             already. The totals at the top include {them}."
        ));
    }
    texts
        .into_iter()
        .map(|text| Block::Text(text.into()))
        .collect()
}

pub(super) fn tell(subject: &Subject) -> Document {
    let incident = &subject.detail.incident;
    let steps = &subject.detail.steps;
    let clock = Clock(subject.utc_offset);
    let summary = format!(
        "{} {}",
        who_and_when(incident, &clock),
        result(incident.events, incident.not_blocked)
    );
    let mut blocks = vec![
        facts(subject, &clock),
        Block::Heading("Summary"),
        Block::Text(summary.into()),
        Block::Text(how_far(incident, steps).into()),
        chain(incident),
        Block::Heading("What to do now"),
        Block::Steps(next(subject, &clock)),
        Block::Heading("What happened"),
    ];
    for stage in &incident.stages {
        let (name, about) = about_stage(&stage.stage);
        blocks.push(Block::Subheading(name));
        blocks.push(Block::Text(
            format!("{about} {}", counted(stage, &clock)).into(),
        ));
    }
    if !steps.is_empty() {
        blocks.push(Block::Heading("What was found"));
        blocks.push(findings(steps));
        blocks.push(Block::Heading("Timeline"));
        blocks.push(timeline(incident, steps, &clock));
    }
    blocks.push(Block::Heading("What this report cannot tell you"));
    blocks.extend(limits(subject.detail.left_out));
    Document {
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
        let clock = Clock(7 * 60);
        assert_eq!(clock.full(time), "27 December 2026, 09:14");
        assert_eq!(clock.second(time), "09:14:09");
        assert_eq!(clock.zone(), "UTC+07:00");
        assert_eq!(Clock(-210).zone(), "UTC-03:30");
        assert_eq!(Clock(-180).full(time), "26 December 2026, 23:14");
        assert_eq!(clock.span(time, time + 1000), "at 09:14");
        let later = clock.span(time, time + 5 * MINUTE);
        assert_eq!(later, "between 09:14 and 09:19");
    }

    #[test]
    fn writes_lists_and_countries() {
        let names = ["a", "b", "c"].map(String::from);
        assert_eq!(list(&names), "a, b, and c");
        assert_eq!(list(&names[..2]), "a and b");
        assert_eq!(country("ID"), Some("Indonesia"));
        assert_eq!(country("XX"), None);
    }
}
