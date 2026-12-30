// SPDX-License-Identifier: AGPL-3.0-only
//! The only way for data to get to a language model (EZ-13).
//!
//! [`Safe`] and [`Masked`] can only be made in this file, so code that forgets to mask does not
//! compile. What is not known to be harmless is replaced by what kind of thing it is.

use std::collections::{BTreeSet, HashMap};
use std::net::IpAddr;
use std::ops::Range;
use std::sync::LazyLock;

use rakitra_client::{Fact, KnownAs, Reason, RecordedRequest};
use rakitra_engine::decode::{base64_text, normalize, unescape};
use rakitra_engine::{Client, Inspection, Limits, MASKED, Masker, Request, Source};
use rakitra_rules::{Config, UpstreamAddress};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::manager::{CONTEXT, date};

/// Longest text that is sent as one value.
const TEXT_LENGTH: usize = 300;
/// The part of a longer text that is looked at.
const READ_LENGTH: usize = 8 * 1024;
/// Most lines about one thing.
pub(super) const LINES: usize = 40;
/// Most values that are listed of one request.
const FIELDS: usize = 30;
/// Words that are left out where a text was cut.
const WORDS_AT_CUT: usize = 3;
/// Layers of encoding that are undone.
const ROUNDS: usize = 4;
/// Digits in the path that may be the number of a customer.
const PATH_DIGITS: usize = 5;
/// Shorter names of applications and people say nothing, and occur in every text.
const NAME_LENGTH: usize = 3;

const HIDDEN: &str = "[hidden]";
/// Headers whose value says something about an attack, and nothing about a person.
const HARMLESS_HEADERS: [&str; 7] = [
    "accept",
    "accept-encoding",
    "accept-language",
    "content-length",
    "content-type",
    "user-agent",
    "x-requested-with",
];
/// Words that are fine to send as the value of a parameter.
const HARMLESS_WORDS: [&str; 12] = [
    "true", "false", "yes", "no", "on", "off", "null", "asc", "desc", "all", "none", "default",
];
/// What follows these in a path opens something for whoever has it.
const BEFORE_SECRETS: [&str; 14] = [
    "activate",
    "auth",
    "code",
    "confirm",
    "invitation",
    "invite",
    "key",
    "magic",
    "password",
    "reset",
    "session",
    "token",
    "unsubscribe",
    "verify",
];
/// Parts of a domain that do not say whose it is.
const COMMON_LABELS: [&str; 16] = [
    "account", "admin", "assets", "example", "images", "login", "media", "portal", "secure",
    "select", "server", "service", "static", "status", "store", "union",
];
/// Names of accounts that are not the name of a person.
const COMMON_NAMES: [&str; 12] = [
    "admin",
    "administrator",
    "operator",
    "owner",
    "root",
    "security",
    "server",
    "support",
    "team",
    "test",
    "user",
    "viewer",
];

/// Text that may leave the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Safe(String);

impl Safe {
    pub fn fixed(text: &'static str) -> Self {
        Self(text.into())
    }

    pub fn number(number: u64) -> Self {
        Self(number.to_string())
    }

    pub fn time(time: i64) -> Self {
        Self(date(time))
    }

    /// `after(" events")` makes `12 events` of `12`.
    pub fn after(self, text: &'static str) -> Self {
        Self(self.0 + text)
    }

    pub fn before(self, text: &'static str) -> Self {
        Self(format!("{text}{}", self.0))
    }

    pub fn and(self, other: Self) -> Self {
        Self(self.0 + &other.0)
    }

    pub fn join(parts: impl IntoIterator<Item = Self>, between: &'static str) -> Self {
        let parts: Vec<_> = parts.into_iter().map(|part| part.0).collect();
        Self(parts.join(between))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One piece of data for a model. The only type that may be sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Masked {
    about: Safe,
    lines: Vec<Safe>,
    left_out: usize,
}

impl Masked {
    pub fn new(about: Safe) -> Self {
        Self {
            about,
            lines: Vec::new(),
            left_out: 0,
        }
    }

    pub fn line(&mut self, label: &'static str, value: Safe) {
        self.push(Safe(format!("{label}: {}", value.0)));
    }

    pub fn maybe(&mut self, label: &'static str, value: Option<Safe>) {
        if let Some(value) = value {
            self.line(label, value);
        }
    }

    /// One of many things of the same kind.
    pub fn row(&mut self, parts: impl IntoIterator<Item = Safe>) {
        self.push(Safe::join(parts, " · "));
    }

    pub fn note(&mut self, text: &'static str) {
        self.push(Safe::fixed(text));
    }

    fn push(&mut self, line: Safe) {
        if self.lines.len() < LINES {
            self.lines.push(line);
        } else {
            self.left_out += 1;
        }
    }

    /// Says that there is nothing, because an empty answer looks like a mistake.
    pub fn or(mut self, text: &'static str) -> Self {
        if self.lines.is_empty() {
            self.note(text);
        }
        self
    }

    /// How many there are besides the rows.
    pub fn more(&mut self, count: usize) {
        self.left_out += count;
    }

    pub fn about(&self) -> &str {
        self.about.as_str()
    }

    /// The same for people.
    pub fn fact(&self, number: u32) -> Fact {
        Fact {
            number,
            about: self.about().into(),
            lines: self.lines(),
        }
    }

    /// How it is sent. Every line of data begins with `|`, and data cannot begin a line itself,
    /// so it cannot pretend to be something else.
    pub fn numbered(&self, number: u32) -> Safe {
        written(number, self.about(), &self.lines())
    }

    pub fn lines(&self) -> Vec<String> {
        let mut lines: Vec<_> = self.lines.iter().map(|line| line.0.clone()).collect();
        if self.left_out > 0 {
            lines.push(format!("And {} more, which are left out", self.left_out));
        }
        lines
    }
}

fn written(number: u32, about: &str, lines: &[String]) -> Safe {
    let one_line = |text: &str| text.replace(is_break, " ");
    let mut text = format!("Fact {number}\n| About: {}\n", one_line(about));
    for line in lines {
        text.push_str("| ");
        text.push_str(&one_line(line));
        text.push('\n');
    }
    Safe(text)
}

/// Everything that some program may show as the end of a line.
fn is_break(c: char) -> bool {
    c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')
}

/// Things that get another name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Kind {
    App,
    Event,
    Incident,
    /// A name that a person wrote in the chat, and that belongs to a colleague or to something they
    /// may not see. It is put back in the answer, and nothing can be asked about it.
    Name,
    Person,
    Rule,
    Server,
    Visitor,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Self::App => "application",
            Self::Event => "event",
            Self::Incident => "incident",
            Self::Name => "name",
            Self::Person => "person",
            Self::Rule => "rule",
            Self::Server => "server",
            Self::Visitor => "visitor",
        }
    }
}

/// A name that something was given. A conversation stores them, so that `visitor 1` stays the same
/// visitor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Given {
    pub kind: Kind,
    pub name: String,
    pub alias: String,
}

/// What a name in a text belongs to.
#[derive(Debug, Clone)]
enum Owner {
    /// An application, and the server or domain when it is not its own name.
    App(String),
    Server(String),
    /// Someone with an account, a part of a domain, or an application that the person who asks may
    /// not see. All look the same, because the difference would tell that person something.
    Other,
}

/// Replaces what is sensitive, and remembers the names it gave. One for each question, so that
/// `visitor 1` is the same visitor in the whole answer.
pub(super) struct Cloak {
    masker: Masker,
    /// In lower case.
    owners: HashMap<String, Owner>,
    finder: Option<Regex>,
    /// Parts of the names of people, in lower case. Only looked for in what a person writes, because
    /// they can be ordinary words too.
    parts: BTreeSet<String>,
    given: Vec<(Kind, String, String)>,
    /// Whether the value that a rule matched may be sent.
    marked: bool,
}

impl Cloak {
    /// `people` are the names and addresses of everyone with an account.
    pub fn new(config: &Config, people: &[(String, String)], sees: impl Fn(&str) -> bool) -> Self {
        let mut owners = HashMap::new();
        for (name, email) in people {
            for text in [name, email] {
                owners.insert(text.trim().to_lowercase(), Owner::Other);
            }
        }
        let parts = people
            .iter()
            .flat_map(|(name, _)| name.split(|c: char| !c.is_alphanumeric()))
            .filter(|part| part.chars().count() >= NAME_LENGTH)
            .map(str::to_lowercase)
            .filter(|part| !COMMON_NAMES.contains(&part.as_str()))
            .collect();
        // The visible ones come last, so that they count when a name is used twice.
        let (seen, unseen): (Vec<_>, Vec<_>) = config.apps.iter().partition(|app| sees(&app.name));
        for (app, seen) in unseen
            .iter()
            .map(|app| (app, false))
            .chain(seen.iter().map(|app| (app, true)))
        {
            let owner = |owner: Owner| if seen { owner } else { Owner::Other };
            for upstream in &app.upstreams {
                if let Some(address) = UpstreamAddress::parse(&upstream.address)
                    && address.host.parse::<IpAddr>().is_err()
                    && address.host != "localhost"
                {
                    let host = address.host.to_lowercase();
                    owners.insert(host.clone(), owner(Owner::Server(host)));
                }
            }
            for domain in &app.domains {
                let domain = domain.to_lowercase();
                let labels = domain.rsplit('.').skip(1);
                for label in
                    labels.filter(|label| label.len() >= 5 && !COMMON_LABELS.contains(label))
                {
                    owners.entry(label.to_owned()).or_insert(Owner::Other);
                }
                owners.insert(domain, owner(Owner::App(app.name.clone())));
            }
            owners.insert(app.name.to_lowercase(), owner(Owner::App(app.name.clone())));
        }
        owners.retain(|name, _| name.chars().count() >= NAME_LENGTH);
        let mut names: Vec<_> = owners.keys().collect();
        names.sort_by_key(|name| std::cmp::Reverse(name.len()));
        let names: Vec<_> = names.into_iter().map(|name| regex::escape(name)).collect();
        let finder = (!names.is_empty())
            .then(|| Regex::new(&format!("(?i){}", names.join("|"))))
            .and_then(Result::ok);
        Self {
            masker: Masker::new(&config.logging.mask),
            owners,
            finder,
            parts,
            given: Vec::new(),
            marked: config.advisor.send_marked_values,
        }
    }

    /// Without the names, nothing may be sent.
    pub fn is_ready(&self) -> bool {
        self.owners.is_empty() || self.finder.is_some()
    }

    /// Who is who, for the person who asks. Never sent.
    pub fn names(&self) -> Vec<KnownAs> {
        let given = self.given.iter().map(|(_, name, alias)| KnownAs {
            alias: alias.clone(),
            name: name.clone(),
        });
        given.collect()
    }

    /// Every name that was given, to store them.
    pub fn given(&self) -> Vec<Given> {
        let given = self.given.iter().map(|(kind, name, alias)| Given {
            kind: *kind,
            name: name.clone(),
            alias: alias.clone(),
        });
        given.collect()
    }

    /// Goes on with the names of an earlier message.
    pub fn restore(&mut self, given: Vec<Given>) {
        let given = given.into_iter();
        self.given = given
            .map(|item| (item.kind, item.name, item.alias))
            .collect();
    }

    /// Uses the names and rights of this moment, and keeps the names that were given.
    pub fn renew(&mut self, next: Self) {
        let given = std::mem::take(&mut self.given);
        *self = Self { given, ..next };
    }

    /// What a model calls `visitor 1`.
    pub fn resolve(&self, kind: Kind, alias: &str) -> Option<String> {
        self.given
            .iter()
            .find(|(known, _, given)| *known == kind && given == alias.trim())
            .map(|(_, name, _)| name.clone())
    }

    pub fn alias(&mut self, kind: Kind, name: &str) -> Safe {
        if let Some((.., alias)) = self
            .given
            .iter()
            .find(|(known, given, _)| *known == kind && given == name)
        {
            return Safe(alias.clone());
        }
        let number = self.given.iter().filter(|(known, ..)| *known == kind);
        let alias = format!("{} {}", kind.word(), number.count() + 1);
        self.given.push((kind, name.into(), alias.clone()));
        Safe(alias)
    }

    pub fn app(&mut self, name: &str) -> Safe {
        self.alias(Kind::App, name)
    }

    /// `None` when the address is not known.
    pub fn visitor(&mut self, ip: Option<&str>) -> Safe {
        match ip {
            Some(ip) => self.alias(Kind::Visitor, ip),
            None => Safe::fixed("unknown"),
        }
    }

    pub fn person(&mut self, name: &str) -> Safe {
        if name == "system" {
            return Safe::fixed("system");
        }
        self.alias(Kind::Person, name)
    }

    /// The built-in names say what a rule does. Others are names that somebody made up.
    pub fn rule(&mut self, id: &str) -> Safe {
        if RULE.is_match(id) && self.text(id).0 == id {
            return Safe(id.into());
        }
        self.alias(Kind::Rule, id)
    }

    /// One of our own words. Anything else becomes "other".
    pub fn word(word: &str, known: &[&'static str]) -> Safe {
        let known = known.iter().find(|known| **known == word);
        Safe::fixed(known.copied().unwrap_or("other"))
    }

    /// What a rule found, without the name of a cookie in it.
    pub fn finding(&mut self, reason: &Reason) -> Safe {
        let name = reason.location.split_once(':').map_or("", |(_, name)| name);
        let place = match name {
            "" => return self.text(&reason.text),
            _ if reason.location.starts_with("cookie") => Safe::fixed(HIDDEN),
            name => self.name(name),
        };
        let quoted = format!("\"{name}\"");
        let text = reason.text.replace(&quoted, &format!("\"{}\"", place.0));
        self.text(&text)
    }

    /// Settings of an application, one line for each. Secrets are in files, and the names of
    /// those files are hidden as well.
    pub fn settings(&mut self, value: &Value, sheet: &mut Masked) {
        self.setting("", value, sheet);
    }

    fn setting(&mut self, name: &str, value: &Value, sheet: &mut Masked) {
        match value {
            Value::Null => {}
            Value::Object(fields) => {
                for (key, value) in fields {
                    let key = match name {
                        "" => key.clone(),
                        _ => format!("{name}.{key}"),
                    };
                    self.setting(&key, value, sheet);
                }
            }
            Value::Array(items) => {
                for (number, item) in items.iter().enumerate() {
                    self.setting(&format!("{name}[{}]", number + 1), item, sheet);
                }
            }
            Value::Bool(_) | Value::Number(_) | Value::String(_) => {
                let text = match value {
                    Value::String(text) => text.clone(),
                    other => other.to_string(),
                };
                let last = name.rsplit('.').next().unwrap_or_default();
                let hidden = FILE.is_match(&format!("{last}: '{text}"))
                    || self.masker.is_secret_name(last.as_bytes()) && value.is_string();
                let text = match value {
                    _ if hidden => Safe::fixed(HIDDEN),
                    // The limits are numbers that would look like those of a person.
                    Value::Number(_) | Value::Bool(_) => Safe(text),
                    _ => self.path_or_text(&text),
                };
                let name = self.name(name);
                sheet.push(Safe(format!("{}: {}", name.0, text.0)));
            }
        }
    }

    fn path_or_text(&mut self, text: &str) -> Safe {
        if text.starts_with('/') {
            self.path(text)
        } else {
            self.text(text)
        }
    }

    /// The changed lines between two texts of the configuration.
    pub fn changes(&mut self, diff: &str, sheet: &mut Masked) {
        for line in diff.lines() {
            let is_name = line.starts_with("---") || line.starts_with("+++");
            let added = match line.chars().next() {
                Some('+') if !is_name => "added",
                Some('-') if !is_name => "removed",
                _ => continue,
            };
            let line = FILE.replace_all(line[1..].trim(), "$1: [hidden]");
            if !line.is_empty() {
                let line = self.text(&line);
                sheet.line(added, line);
            }
        }
    }

    pub fn country(code: Option<&str>) -> Option<Safe> {
        let code = code?;
        let known = code.len() == 2 && code.bytes().all(|byte| byte.is_ascii_uppercase());
        known.then(|| Safe(code.into()))
    }

    /// Any text, without what is sensitive in it.
    pub fn text(&mut self, text: &str) -> Safe {
        let mut end = text.len().min(READ_LENGTH);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        let mut read = &text[..end];
        if end < text.len() {
            // Half a token does not look like one.
            read = &read[..read.rfind(char::is_whitespace).unwrap_or(0)];
        }
        let Some(plain) = readable(read) else {
            return Safe::fixed("[hidden, encoded too often]");
        };
        let plain = self.masker.hide(&plain).replace(MASKED, HIDDEN);
        let found = self.find(&plain);
        let output = render(&plain, &found, 0..plain.len());
        let shown = output.chars().take(TEXT_LENGTH).collect::<String>();
        if shown.len() < output.len() || end < text.len() {
            return Safe(format!("{shown}… ({} characters)", text.chars().count()));
        }
        Safe(shown)
    }

    /// What a person writes in the chat, on one line. Unlike other text it is sent as a whole.
    /// `ids` are the IDs in it, in capitals, with their masked names. `None` when it is encoded too
    /// often to be read.
    pub fn message(&mut self, text: &str, ids: &[(String, Option<Safe>)]) -> Option<Safe> {
        let plain = readable(text)?;
        let plain = self.masker.hide(&plain).replace(MASKED, HIDDEN);
        let mut found = Vec::new();
        for id in ID.find_iter(&plain) {
            let id = (id.range(), id.as_str().to_ascii_uppercase());
            let known = ids.iter().find(|(known, _)| *known == id.1);
            let alias = known.and_then(|(_, alias)| alias.as_ref());
            // The same for what does not exist and for what this person may not see.
            let label = alias.map_or("[unknown ID]".into(), |alias| format!("[{}]", alias.0));
            found.push((id.0, label));
        }
        for (range, owner) in self.owned(&plain) {
            if matches!(owner, Owner::Other) {
                let alias = self.alias(Kind::Name, &plain[range.clone()]);
                found.push((range, format!("[{}]", alias.0)));
            }
        }
        for word in LETTERS.find_iter(&plain) {
            if self.parts.contains(&word.as_str().to_lowercase()) {
                let alias = self.alias(Kind::Name, word.as_str());
                found.push((word.range(), format!("[{}]", alias.0)));
            }
        }
        // Whoever writes an address wants to know something about that visitor.
        for ip in IPV4.find_iter(&plain).chain(IPV6.find_iter(&plain)) {
            let text = ip.as_str();
            let long = text.matches(':').count() >= 3 || text.contains("::");
            if let Ok(ip) = text.parse::<IpAddr>()
                && (ip.is_ipv4() || long)
            {
                self.visitor(Some(&ip.to_string()));
            }
        }
        found.extend(self.find(&plain));
        let found = merge(found);
        let output = render(&plain, &found, 0..plain.len());
        let output = output.replace(is_break, " ");
        Some(Safe(output.trim().to_owned()))
    }

    /// Text that this file masked before, such as an earlier message. A name that became known
    /// since then is hidden as well.
    pub fn again(&mut self, text: &str) -> Safe {
        let found = self.owned(text).into_iter().map(|(range, owner)| {
            let label = match owner {
                Owner::App(name) => format!("[{}]", self.app(&name).0),
                Owner::Server(name) => format!("[{}]", self.alias(Kind::Server, &name).0),
                Owner::Other => "[name]".into(),
            };
            (range, label)
        });
        let found: Vec<_> = found.collect();
        let output = render(text, &found, 0..text.len());
        Safe(output.replace(is_break, " "))
    }

    /// The same for a fact.
    pub fn fact_again(&mut self, fact: &Fact) -> Safe {
        let about = self.again(&fact.about).0;
        let lines = fact.lines.iter().map(|line| self.again(line).0);
        let lines: Vec<_> = lines.collect();
        written(fact.number, &about, &lines)
    }

    /// A path without its query.
    pub fn path(&mut self, path: &str) -> Safe {
        let path = path.split('?').next().unwrap_or_default();
        let masked = self.text(path).0;
        let mut secret = false;
        let parts: Vec<_> = masked
            .split('/')
            .map(|part| {
                let hide = secret && part.len() >= 6 && !part.starts_with('[');
                secret = BEFORE_SECRETS.contains(&part.to_ascii_lowercase().as_str());
                if hide {
                    HIDDEN
                } else if part.len() >= PATH_DIGITS
                    && part.bytes().all(|byte| byte.is_ascii_digit())
                {
                    "[number]"
                } else {
                    part
                }
            })
            .collect();
        Safe(parts.join("/"))
    }

    /// The name of a parameter. People can put anything there.
    fn name(&mut self, name: &str) -> Safe {
        match name {
            "" => Safe::fixed("(without a name)"),
            name if name.len() <= 60 && FIELD.is_match(name) => self.text(name),
            _ => Safe::fixed("[name]"),
        }
    }

    /// Where something was found, such as `query:id`.
    pub fn place(&mut self, location: &str) -> Safe {
        let (source, name) = location.split_once(':').unwrap_or((location, ""));
        let source = match source {
            "path" => "path",
            // Also the name of a cookie can say who someone is.
            "cookie" => return Safe::fixed("a cookie"),
            "query" => "query",
            "header" => "header",
            "body" => "body",
            "filename" => "file name",
            "file" => "file",
            "response" => "response",
            _ => "request",
        };
        if name.is_empty() || name == source {
            return Safe::fixed(source);
        }
        let name = self.name(name);
        Safe(format!("{source} {}", name.0))
    }

    /// What kind of value it is, and how long.
    fn kind(&mut self, value: &str) -> Safe {
        let value = value.trim();
        if value.is_empty() {
            return Safe::fixed("[empty]");
        }
        if value == MASKED {
            return Safe::fixed(HIDDEN);
        }
        let length = value.chars().count();
        if value.bytes().all(|byte| byte.is_ascii_digit()) && length < 7 {
            return Safe(format!("[number, {length} digits]"));
        }
        if length <= TEXT_LENGTH
            && let Some(plain) = readable(value)
            && let [(range, label)] = &self.find(&plain)[..]
            && range.len() == plain.len()
        {
            return Safe(label.clone());
        }
        Safe(format!("[text, {length} characters]"))
    }

    /// The names in a request and what kind of values they have. Values are only shown when they
    /// cannot say anything about a person.
    pub fn request(&mut self, request: &RecordedRequest, sheet: &mut Masked) {
        let (path, query) = match request.target.split_once('?') {
            Some((path, query)) => (path, Some(query)),
            None => (&*request.target, None),
        };
        let headers: Vec<_> = request
            .headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_bytes()))
            .collect();
        let raw = Request {
            method: &request.method,
            path: path.as_bytes(),
            query: query.map(str::as_bytes),
            headers: &headers,
            body: request.body.as_deref().unwrap_or_default().as_bytes(),
            body_too_large: false,
            client: Client::default(),
        };
        let read = Inspection::new(&raw, &Limits::default());
        for (source, label) in [(Source::Query, "Query"), (Source::Body, "Body")] {
            let mut known = BTreeSet::new();
            let fields = read
                .fields
                .iter()
                .filter(|field| field.location.source == source);
            let fields = fields.filter(|field| known.insert(field.location.name.clone()));
            let mut parts = Vec::new();
            for field in fields.take(FIELDS) {
                let value = String::from_utf8_lossy(field.value()).into_owned();
                let name = &field.location.name;
                let value = if self.masker.is_secret_name(name.as_bytes()) {
                    Safe::fixed(HIDDEN)
                } else if source == Source::Query && is_harmless(&value) {
                    Safe(value.trim().into())
                } else {
                    self.kind(&value)
                };
                let name = self.name(name);
                parts.push(Safe(format!("{} = {}", name.0, value.0)));
            }
            if !parts.is_empty() {
                sheet.line(label, Safe::join(parts, ", "));
            }
        }
        if request.body.is_none() {
            sheet.note("The body was not recorded");
        }
        if !read.files.is_empty() {
            let count = u64::try_from(read.files.len()).unwrap_or(u64::MAX);
            sheet.line("Files", Safe::number(count));
        }
        if !read.exceeded.is_empty() || read.malformed.is_some() {
            sheet.note("A part of the request could not be read, and is left out");
        }
        let mut others = Vec::new();
        for (name, value) in request.headers.iter().take(100) {
            let lower = name.to_ascii_lowercase();
            if self.masker.is_secret_name(name.as_bytes()) || lower == "x-forwarded-for" {
                let name = self.name(&lower);
                others.push(name.after(" [hidden]"));
            } else if HARMLESS_HEADERS.contains(&lower.as_str()) {
                // What follows can be anything, such as the boundary between parts.
                let value = match lower.as_str() {
                    "content-type" => value.split(';').next().unwrap_or_default(),
                    _ => value,
                };
                let value = self.text(value);
                let name = Safe(lower);
                sheet.line("Header", Safe(format!("{} = {}", name.0, value.0)));
            } else {
                others.push(self.name(&lower));
            }
        }
        if !others.is_empty() {
            sheet.line("Other headers, only their names", Safe::join(others, ", "));
        }
    }

    /// The value that a rule matched, with the matched part between `«` and `»`.
    pub fn marked(&mut self, reason: &Reason) -> Option<Safe> {
        if reason.matched.is_empty() {
            return None;
        }
        if !self.marked {
            return Some(Safe::fixed("[not sent, an administrator chose so]"));
        }
        let (source, name) = reason
            .location
            .split_once(':')
            .unwrap_or((&reason.location, ""));
        let allowed = match source {
            "path" | "query" | "body" | "filename" => true,
            "header" => HARMLESS_HEADERS.contains(&name.to_ascii_lowercase().as_str()),
            _ => false,
        };
        if !allowed || name == "?" || self.masker.is_secret_name(name.as_bytes()) {
            return Some(Safe::fixed(HIDDEN));
        }
        // A long match is cut, so what follows does not belong right behind it.
        let cut = reason.matched.len() >= 4 * CONTEXT;
        let after = if cut { "" } else { &reason.after };
        let whole = format!("{}{}{after}", reason.before, reason.matched);
        let mut start = reason.before.len();
        let mut end = start + reason.matched.len();
        // Next to it may be other values of the same request.
        let alone = (name.is_empty() && source != "path")
            || NEIGHBOUR.is_match(&reason.before)
            || NEIGHBOUR.is_match(after);
        let mut window = if alone { start..end } else { 0..whole.len() };
        // Half a word at the edge may be half a secret, which does not look like one.
        if !alone && reason.before.len() >= CONTEXT {
            window.start = first_word(&reason.before);
        }
        if cut {
            window.end = start + last_word(&reason.matched);
            end = window.end;
        } else if !alone && after.len() >= CONTEXT {
            window.end = end + last_word(after);
        }
        let unchanged = readable(&whole).as_deref() == Some(whole.as_str())
            && self.masker.hide(&whole) == whole;
        if !unchanged {
            return Some(self.text(&whole[window]));
        }
        let found = self.find(&whole);
        // The marks go around what is hidden, never inside.
        for (range, _) in &found {
            if range.contains(&start) {
                start = range.start;
            }
            if range.start < end && end < range.end {
                end = range.end;
            }
        }
        let part = |range: Range<usize>| render(&whole, &found, range);
        let text = format!(
            "{}«{}»{}",
            part(window.start.min(start)..start),
            part(start..end),
            part(end..window.end.max(end))
        );
        let shown: String = text.chars().take(2 * TEXT_LENGTH).collect();
        Some(Safe(shown))
    }

    /// Everything sensitive in a readable text, in order and without overlap.
    fn find(&mut self, text: &str) -> Vec<(Range<usize>, String)> {
        let mut found: Vec<(Range<usize>, String)> = Vec::new();
        let mut add = |range: Range<usize>, label: String| {
            if !range.is_empty() {
                found.push((range, label));
            }
        };
        // The first one that fits a place gives it its name.
        for (range, owner) in self.owned(text) {
            let label = match owner {
                Owner::App(name) => format!("[{}]", self.app(&name).0),
                Owner::Server(name) => format!("[{}]", self.alias(Kind::Server, &name).0),
                Owner::Other => "[name]".into(),
            };
            add(range, label);
        }
        for found in KEY.find_iter(text) {
            add(found.range(), "[private key]".into());
        }
        for found in SITE.captures_iter(text).filter_map(|found| found.get(1)) {
            let host = found.as_str().rsplit('@').next().unwrap_or_default();
            let host = host.trim_start_matches('[').split([']']).next();
            let host = host.unwrap_or_default();
            let alone = host.rsplit_once(':').map_or(host, |(host, _)| host);
            let ip = host.parse().or_else(|_| alone.parse::<IpAddr>()).ok();
            let label = match ip {
                Some(ip) => self.address(ip),
                None if alone.eq_ignore_ascii_case("localhost") => "[this computer]".into(),
                None => "[other site]".into(),
            };
            add(found.range(), label);
        }
        for found in EMAIL.find_iter(text) {
            add(found.range(), "[email]".into());
        }
        for found in IPV4.find_iter(text).chain(IPV6.find_iter(text)) {
            // Not `Foo::bar` or a time.
            let text = found.as_str();
            let digits = text.contains(|c: char| c.is_ascii_digit());
            let long = text.matches(':').count() >= 3 || (text.contains("::") && digits);
            match found.as_str().parse() {
                Ok(ip @ IpAddr::V4(_)) => add(found.range(), self.address(ip)),
                Ok(ip @ IpAddr::V6(_)) if long => add(found.range(), self.address(ip)),
                _ => {}
            }
        }
        for found in ACCOUNT.find_iter(text) {
            add(found.range(), "[bank account]".into());
        }
        for found in DATE.find_iter(text) {
            add(found.range(), "[date]".into());
        }
        for found in NUMBER.find_iter(text) {
            add(found.range(), number_label(found.as_str()).into());
        }
        for found in TOKEN.find_iter(text) {
            add(found.range(), "[token]".into());
        }
        for found in RUN.find_iter(text) {
            if base64_text(found.as_str().as_bytes()).is_some() {
                add(found.range(), "[encoded text]".into());
            }
        }
        for found in WORD.find_iter(text) {
            if is_random(found.as_str()) {
                add(found.range(), "[token]".into());
            }
        }
        for found in SAID.captures_iter(text).filter_map(|found| found.get(1)) {
            add(found.range(), HIDDEN.into());
        }
        merge(found)
    }

    fn address(&mut self, ip: IpAddr) -> String {
        let text = ip.to_string();
        if self
            .given
            .iter()
            .any(|(kind, name, _)| *kind == Kind::Visitor && *name == text)
        {
            return format!("[{}]", self.alias(Kind::Visitor, &text).0);
        }
        let internal = match ip.to_canonical() {
            IpAddr::V4(ip) => ip.is_private() || ip.is_loopback() || ip.is_link_local(),
            IpAddr::V6(ip) => {
                ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local()
            }
        };
        // An attack on what is behind the application aims at an internal one.
        let label = if internal {
            "[internal IP address]"
        } else {
            "[IP address]"
        };
        label.into()
    }

    /// Names of applications, domains, servers and people, as whole words.
    fn owned(&self, text: &str) -> Vec<(Range<usize>, Owner)> {
        let mut found = Vec::new();
        let Some(finder) = &self.finder else {
            return found;
        };
        let mut position = 0;
        while let Some(next) = finder.find_at(text, position) {
            let before = text[..next.start()].chars().next_back();
            let after = text[next.end()..].chars().next();
            if before.is_some_and(char::is_alphanumeric) || after.is_some_and(char::is_alphanumeric)
            {
                let step = text[next.start()..]
                    .chars()
                    .next()
                    .map_or(1, char::len_utf8);
                position = next.start() + step;
                continue;
            }
            let owner = self.owners.get(&next.as_str().to_lowercase());
            let owner = owner.cloned().unwrap_or(Owner::Other);
            // The part in front of a domain can say more than the domain.
            let mut start = next.start();
            if next.as_str().contains('.') {
                let host = |c: char| c.is_alphanumeric() || matches!(c, '-' | '.' | '_');
                let kept = text[..start].trim_end_matches(host).len();
                start = kept;
            }
            found.push((start..next.end(), owner));
            position = next.end();
        }
        found
    }
}

/// The IDs of events and incidents in a text, in capitals and each of them once.
pub(super) fn ids(text: &str) -> BTreeSet<String> {
    let plain = readable(text).unwrap_or_default();
    let ids = ID.find_iter(&plain);
    ids.map(|id| id.as_str().to_ascii_uppercase()).collect()
}

/// Undoes encodings and removes what cannot be seen. `None` when there is no end to it.
fn readable(text: &str) -> Option<String> {
    let mut plain = text.as_bytes().to_vec();
    for round in 0.. {
        let decoded = normalize(&plain, false);
        if decoded.exhausted || round > ROUNDS {
            return None;
        }
        let next = decoded.value.into_owned();
        let next = unescape(&next).unwrap_or(next);
        if next == plain {
            break;
        }
        plain = next;
    }
    let shown = |c: char| match c {
        // Between letters, these would keep a name from being recognised.
        '\u{ad}'
        | '\u{200b}'..='\u{200f}'
        | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{2064}'
        | '\u{feff}' => None,
        // The marks of this file.
        '«' | '»' => Some('"'),
        c if c.is_control() => Some(' '),
        c => Some(c),
    };
    Some(
        String::from_utf8_lossy(&plain)
            .chars()
            .filter_map(shown)
            .collect(),
    )
}

/// Overlapping findings become one, with the name of the first that was added.
fn merge(found: Vec<(Range<usize>, String)>) -> Vec<(Range<usize>, String)> {
    let mut merged: Vec<(Range<usize>, String)> = Vec::new();
    for (mut range, mut label) in found {
        merged.retain(|(other, name)| {
            let apart = other.end <= range.start || range.end <= other.start;
            if !apart {
                range = range.start.min(other.start)..range.end.max(other.end);
                label.clone_from(name);
            }
            apart
        });
        merged.push((range, label));
    }
    merged.sort_by_key(|(range, _)| range.start);
    merged
}

/// A part of the text. What is hidden is never shown in part.
fn render(text: &str, found: &[(Range<usize>, String)], part: Range<usize>) -> String {
    let mut output = String::new();
    let mut position = part.start;
    for (range, label) in found {
        if range.end <= part.start || range.start >= part.end {
            continue;
        }
        if range.start > position {
            output.push_str(&text[position..range.start]);
        }
        output.push_str(label);
        position = range.end;
    }
    if position < part.end {
        output.push_str(&text[position..part.end]);
    }
    output
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || "_-+/=.@%".contains(c)
}

/// Where a cut text can be read from. The first words are left out, because what they belong to may
/// be cut off: `password is`, or the first half of a name.
fn first_word(text: &str) -> usize {
    let mut rest = text;
    let mut words = 0;
    loop {
        let next = rest.trim_start_matches(is_word);
        let digits = rest[..rest.len() - next.len()].ends_with(char::is_numeric);
        let after = next.trim_start_matches(|c| !is_word(c));
        // Groups of digits are one word.
        words += usize::from(!(digits && after.starts_with(char::is_numeric)));
        if after.is_empty() {
            return text.len();
        }
        if words >= WORDS_AT_CUT {
            return text.len() - next.len();
        }
        rest = after;
    }
}

/// The same from the other side.
fn last_word(text: &str) -> usize {
    let mut rest = text;
    let mut words = 0;
    loop {
        let next = rest.trim_end_matches(is_word);
        let digits = rest[next.len()..].starts_with(char::is_numeric);
        let before = next.trim_end_matches(|c| !is_word(c));
        words += usize::from(!(digits && before.ends_with(char::is_numeric)));
        if before.is_empty() {
            return 0;
        }
        if words >= WORDS_AT_CUT {
            return next.len();
        }
        rest = before;
    }
}

fn is_harmless(value: &str) -> bool {
    let value = value.trim();
    let number =
        !value.is_empty() && value.len() <= 4 && value.bytes().all(|byte| byte.is_ascii_digit());
    number || HARMLESS_WORDS.contains(&value.to_ascii_lowercase().as_str())
}

/// Long and without meaning, such as a key or the number of a session.
fn is_random(word: &str) -> bool {
    let digits = word.chars().filter(char::is_ascii_digit).count();
    let letters = word.chars().filter(char::is_ascii_alphabetic).count();
    (word.len() >= 12 && digits >= 2 && letters >= 1) || word.len() >= 28
}

fn number_label(text: &str) -> &'static str {
    let digits: Vec<_> = text.chars().filter_map(|c| c.to_digit(10)).collect();
    let is_card = (13..=19).contains(&digits.len()) && {
        let doubled = |(index, digit): (usize, &u32)| match (index % 2, digit * 2) {
            (0, _) => *digit,
            (_, twice) if twice > 9 => twice - 9,
            (_, twice) => twice,
        };
        let sum: u32 = digits.iter().rev().enumerate().map(doubled).sum();
        sum.is_multiple_of(10)
    };
    if is_card {
        "[card number]"
    } else if text.starts_with('+') || (text.starts_with('0') && digits.len() <= 14) {
        "[phone number]"
    } else if digits.len() == 16 {
        "[identity number]"
    } else {
        "[long number]"
    }
}

macro_rules! pattern {
    ($name:ident, $text:literal) => {
        // They are constants, and the tests use every one, so a mistake in them is found.
        #[allow(clippy::expect_used)]
        static $name: LazyLock<Regex> =
            LazyLock::new(|| Regex::new($text).expect("the pattern is valid"));
    };
}
pattern!(
    RULE,
    r"^(?:(?:body|crlf|ldap|leak|rce|sqli|ssrf|traversal|upload|webshell|xpath|xss|xxe)-\d{3}|crs:\d{1,7}|bot:(?:behavior|replay)|access-(?:allow|deny|country|asn)|limit|graphql|grpc|openapi)$"
);
// Settings that name a file or an address of the server.
pattern!(
    FILE,
    r#"\b(\w*(?:file|files|certificate|key|directory|folder|socket|url|schema|logo|country|asn|descriptor|database))['"]?:\s*['"]?(?:\.{0,2}/|https?:)[^\s,}'"]*['"]?"#
);
pattern!(FIELD, r"^[\w.$\[\]:@-]+$");
// The beginning of another value: `"name":`, `&name=`, or a new part of a form.
pattern!(NEIGHBOUR, r#"["']\s*:|[&;]\s*[\w.\[\]-]+=|\n|</\w"#);
pattern!(
    KEY,
    r"(?s)-----BEGIN [^-]*-----.*?(?:-----END [^-]*-----|\z)"
);
// The host of an address, with the name and password in front of it.
pattern!(
    SITE,
    r#"(?i)(?:\b[a-z][a-z0-9+.-]*:)//([^\s/?\#"'<>\\]+)|//([^\s/?\#"'<>\\]+\.[^\s/?\#"'<>\\]+)"#
);
pattern!(EMAIL, r"[\p{L}\p{N}._%+-]+@[\p{L}\p{N}][\p{L}\p{N}.-]*");
// Of events and incidents.
pattern!(
    ID,
    r"(?i)\b(?:RKT-[0-9A-F]{4}-[0-9A-F]{4}|INC-[0-9A-F]{4}-[0-9A-F]{4}-[0-9A-F]{4})\b"
);
pattern!(LETTERS, r"[\p{L}\p{N}]+");
pattern!(IPV4, r"\d{1,3}(?:\.\d{1,3}){3}");
pattern!(
    IPV6,
    r"[0-9A-Fa-f]{0,4}(?::[0-9A-Fa-f]{0,4}){2,7}(?:\.\d{1,3}){0,3}"
);
pattern!(
    ACCOUNT,
    r"\b[A-Z]{2}\d{2}(?: ?[A-Z0-9]{4}){3,7}(?: ?[A-Z0-9]{1,3})?\b"
);
pattern!(
    DATE,
    r"\b(?:\d{4}[-/.]\d{1,2}[-/.]\d{1,2}|\d{1,2}[-/.]\d{1,2}[-/.]\d{4})\b"
);
// Seven digits or more, also in groups.
pattern!(NUMBER, r"\+?\(?\d(?:[ .()/-]{0,2}\d){6,}");
pattern!(
    TOKEN,
    r"eyJ[\w-]+\.[\w-]+(?:\.[\w-]*)?|\b(?:sk|pk|rk|gh[pousr]|xox[abprs]|glpat|rkt|SG)[-_.][\w-]{8,}|\b(?:AKIA|ASIA|AIza)\w{8,}|[0-9A-Fa-f]{8}-(?:[0-9A-Fa-f]{4}-){3}[0-9A-Fa-f]{12}"
);
pattern!(RUN, r"[A-Za-z0-9+/_-]{8,}={0,2}");
pattern!(WORD, r"[A-Za-z0-9]{12,}");
// `password is …`
pattern!(
    SAID,
    r"(?i)\b(?:password|passwd|pwd|passphrase|kata sandi|sandi|pin|otp|token|secret|api key|kode)\b\s*(?:is\b|adalah\b|:|=)\s*(\S+)"
);

#[cfg(test)]
#[path = "mask_tests.rs"]
mod tests;
