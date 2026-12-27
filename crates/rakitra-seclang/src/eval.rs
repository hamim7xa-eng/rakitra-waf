// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use rakitra_engine::{Inspection, Location, Request, RuleSet, SetOutcome};

use crate::load::RuleSetFile;
use crate::operator::number;
use crate::rule::{Control, Disruptive, Flow, Link, Rule, SetVariable, Target};
use crate::variables::{Collection, Item, Variables};

/// What an evaluation did, for tests of rules.
#[derive(Debug, Default)]
pub struct Trace {
    /// The numbers of the rules that matched and are logged.
    pub matched: Vec<u64>,
    pub blocked: bool,
}

#[derive(Clone)]
struct Matched {
    name: String,
    value: Vec<u8>,
    location: Location,
}

struct Transaction<'r> {
    request: &'r Request<'r>,
    variables: Variables,
    tx: HashMap<String, Vec<u8>>,
    matched: Vec<Matched>,
    removed: Vec<(u64, u64)>,
    removed_tags: Vec<String>,
    removed_targets: Vec<(u64, u64, Vec<Target>)>,
    removed_tag_targets: Vec<(String, Vec<Target>)>,
    off: bool,
    unique: u64,
}

enum Outcome {
    Continue,
    /// No further rules, and the request is accepted by this set.
    Allow,
    Deny,
}

impl RuleSet for RuleSetFile {
    fn inspect(
        &self,
        input: &Inspection<'_>,
        skip: &mut dyn FnMut(&str, &Location) -> bool,
    ) -> Result<SetOutcome, String> {
        let mut hits = Vec::new();
        let blocked = self.run(
            input.request,
            &mut || input.check_time(),
            &mut |id, location| {
                let skipped = skip(&id.to_string(), &location);
                if !skipped {
                    hits.push((id.to_string(), location));
                }
                skipped
            },
        )?;
        Ok(SetOutcome {
            hits,
            block: blocked,
        })
    }
}

impl RuleSetFile {
    /// Evaluates a request outside an application, as the regression tests of CRS do.
    pub fn trace(&self, request: &Request<'_>) -> Result<Trace, String> {
        let mut matched = Vec::new();
        let blocked = self.run(request, &mut || Ok(()), &mut |id, _| {
            matched.push(id);
            false
        })?;
        Ok(Trace { matched, blocked })
    }

    /// `report` is told each logged rule that matched, and answers whether to ignore the match.
    fn run(
        &self,
        request: &Request<'_>,
        on_time: &mut dyn FnMut() -> Result<(), String>,
        report: &mut dyn FnMut(u64, Location) -> bool,
    ) -> Result<bool, String> {
        static REQUESTS: AtomicU64 = AtomicU64::new(1);
        let mut transaction = Transaction {
            request,
            variables: Variables::read(request),
            tx: HashMap::new(),
            matched: Vec::new(),
            removed: Vec::new(),
            removed_tags: Vec::new(),
            removed_targets: Vec::new(),
            removed_tag_targets: Vec::new(),
            off: false,
            unique: REQUESTS.fetch_add(1, Ordering::Relaxed),
        };
        for phase in &self.phases {
            let mut at = 0;
            while let Some(rule) = phase.get(at) {
                on_time()?;
                if transaction.off {
                    return Ok(false);
                }
                at += 1;
                let rule = match rule {
                    crate::load::Step::Rule(rule) => rule,
                    crate::load::Step::Marker(_) => continue,
                };
                if transaction.is_removed(rule) {
                    continue;
                }
                let before = rule.log.then(|| transaction.tx.clone());
                if !transaction.holds(rule) {
                    continue;
                }
                let location = transaction
                    .matched
                    .last()
                    .map(|found| found.location.clone())
                    .unwrap_or_else(|| Location::new(rakitra_engine::Source::Request, ""));
                if let Some(before) = before
                    && report(rule.id, location)
                {
                    // An excepted match leaves no trace, also not in the score.
                    transaction.tx = before;
                    continue;
                }
                match self.outcome(rule) {
                    Outcome::Allow => return Ok(false),
                    Outcome::Deny => return Ok(true),
                    Outcome::Continue => {}
                }
                match &rule.flow {
                    Flow::Next => {}
                    Flow::Skip(count) => at += count,
                    Flow::SkipAfter(marker) => {
                        while let Some(step) = phase.get(at) {
                            at += 1;
                            if matches!(step, crate::load::Step::Marker(name) if name == marker) {
                                break;
                            }
                        }
                    }
                }
            }
        }
        Ok(false)
    }

    fn outcome(&self, rule: &Rule) -> Outcome {
        match rule.disruptive {
            Some(Disruptive::Deny) => Outcome::Deny,
            Some(Disruptive::Block)
                if self.defaults.deny[usize::from(rule.phase.saturating_sub(1).min(1))] =>
            {
                Outcome::Deny
            }
            Some(Disruptive::Allow) => Outcome::Allow,
            _ => Outcome::Continue,
        }
    }
}

impl Transaction<'_> {
    fn is_removed(&self, rule: &Rule) -> bool {
        self.removed
            .iter()
            .any(|(from, to)| (*from..=*to).contains(&rule.id))
            || self.removed_tags.iter().any(|tag| rule.tags.contains(tag))
    }

    fn holds(&mut self, rule: &Rule) -> bool {
        self.matched.clear();
        for link in &rule.links {
            if !self.link(rule, link) {
                return false;
            }
        }
        true
    }

    fn link(&mut self, rule: &Rule, link: &Link) -> bool {
        // A rule without variables, `SecAction`, always matches.
        if link.targets.is_empty() {
            self.perform(link);
            return true;
        }
        let values = self.values(rule, link);
        let mut found = Vec::new();
        let mut captures = Vec::new();
        for (collection, name, value) in values {
            let mut tried = Vec::new();
            let mut current = value;
            for transform in &link.transforms {
                if link.multi_match {
                    tried.push(current.clone());
                }
                current = transform.apply(current);
            }
            tried.push(current);
            let expand = |text: &str| self.expand(text);
            let hit = tried.iter().find_map(|value| {
                let result = link.operator.matches(value, &expand, link.capture);
                match (result, link.negated) {
                    (Some(groups), false) => Some((value.clone(), groups)),
                    (None, true) => Some((value.clone(), Vec::new())),
                    _ => None,
                }
            });
            if let Some((value, groups)) = hit {
                let full = if name.is_empty() {
                    collection.name().to_owned()
                } else {
                    format!("{}:{name}", collection.name())
                };
                found.push(Matched {
                    location: Location::new(collection.source(), &name),
                    name: full,
                    value,
                });
                captures.push(groups);
            }
        }
        if found.is_empty() {
            return false;
        }
        // Variables named after what matched, such as one for every header of a kind, are set
        // once for each value. Everything else, the scores among them, is done once.
        let collects = link.variables.iter().any(|variable| {
            matches!(
                variable,
                SetVariable::Set(name, _) | SetVariable::Add(name, _) if name.contains("%{")
            )
        });
        if collects {
            for (one, groups) in found.iter().zip(&captures) {
                self.matched = vec![one.clone()];
                if link.capture {
                    self.capture(groups);
                }
                self.perform(link);
            }
            self.matched = found;
            return true;
        }
        self.matched = found;
        if link.capture {
            self.capture(captures.last().map_or(&[], Vec::as_slice));
        }
        self.perform(link);
        true
    }

    /// Puts the groups of a match in `tx.0` to `tx.9`.
    fn capture(&mut self, groups: &[Vec<u8>]) {
        for at in 0..10 {
            match groups.get(at) {
                Some(group) => self.tx.insert(at.to_string(), group.clone()),
                None => self.tx.remove(&at.to_string()),
            };
        }
    }

    fn values(&self, rule: &Rule, link: &Link) -> Vec<(Collection, String, Vec<u8>)> {
        let mut excluded: Vec<&Target> = link.targets.iter().filter(|t| t.excluded).collect();
        for (from, to, targets) in &self.removed_targets {
            if (*from..=*to).contains(&rule.id) {
                excluded.extend(targets);
            }
        }
        for (tag, targets) in &self.removed_tag_targets {
            if rule.tags.contains(tag) {
                excluded.extend(targets);
            }
        }
        let is_excluded = |collection: Collection, name: &str| {
            excluded.iter().any(|target| {
                let same = target.collection == collection
                    || (target.collection == Collection::Args
                        && matches!(collection, Collection::ArgsGet | Collection::ArgsPost));
                same && target.selector.fits(name)
            })
        };
        let mut values = Vec::new();
        for target in link.targets.iter().filter(|target| !target.excluded) {
            let mut found = self.collect(target.collection);
            found.retain(|(collection, name, _)| {
                target.selector.fits(name) && !is_excluded(*collection, name)
            });
            if target.count {
                let count = found.len().to_string().into_bytes();
                values.push((target.collection, String::new(), count));
            } else {
                values.extend(found);
            }
        }
        values
    }

    /// Every value of a collection, with the collection it is from and its name.
    fn collect(&self, collection: Collection) -> Vec<(Collection, String, Vec<u8>)> {
        let variables = &self.variables;
        let list = |from: Collection, items: &[Item]| -> Vec<(Collection, String, Vec<u8>)> {
            items
                .iter()
                .map(|item| (from, item.name.clone(), item.value.clone()))
                .collect()
        };
        let names = |from: Collection, items: &[Item]| -> Vec<(Collection, String, Vec<u8>)> {
            items
                .iter()
                .map(|item| (from, item.name.clone(), item.name.clone().into_bytes()))
                .collect()
        };
        let one = |value: Vec<u8>| vec![(collection, String::new(), value)];
        let text = |value: &str| one(value.as_bytes().to_vec());
        let request = self.request;
        match collection {
            Collection::Args => {
                let mut all = list(Collection::ArgsGet, &variables.query);
                all.extend(list(Collection::ArgsPost, &variables.body_arguments));
                all
            }
            Collection::ArgsGet => list(collection, &variables.query),
            Collection::ArgsPost => list(collection, &variables.body_arguments),
            Collection::ArgsNames => {
                let mut all = names(Collection::ArgsGetNames, &variables.query);
                all.extend(names(Collection::ArgsPostNames, &variables.body_arguments));
                all
            }
            Collection::ArgsGetNames => names(collection, &variables.query),
            Collection::ArgsPostNames => names(collection, &variables.body_arguments),
            Collection::ArgsCombinedSize => {
                let size: usize = variables
                    .query
                    .iter()
                    .chain(&variables.body_arguments)
                    .map(|item| item.name.len() + item.value.len())
                    .sum();
                text(&size.to_string())
            }
            Collection::Headers => list(collection, &variables.headers),
            Collection::HeaderNames => names(collection, &variables.headers),
            Collection::Cookies => list(collection, &variables.cookies),
            Collection::CookieNames => names(collection, &variables.cookies),
            Collection::Files => list(collection, &variables.files),
            Collection::FileNames => names(collection, &variables.files),
            Collection::FilesCombinedSize => text(&variables.files_size.to_string()),
            Collection::PartHeaders => list(collection, &variables.part_headers),
            Collection::Xml => list(collection, &variables.xml),
            Collection::Uri | Collection::UriRaw => one(variables.uri.clone()),
            Collection::Filename => one(variables.filename.clone()),
            Collection::Basename => {
                let name = variables.filename.rsplit(|byte| *byte == b'/').next();
                one(name.unwrap_or_default().to_vec())
            }
            Collection::Line => {
                let mut line = format!("{} ", request.method).into_bytes();
                line.extend_from_slice(&variables.uri);
                line.extend_from_slice(b" HTTP/1.1");
                one(line)
            }
            Collection::Method => text(request.method),
            Collection::Protocol => text("HTTP/1.1"),
            Collection::QueryString => one(request.query.unwrap_or_default().to_vec()),
            Collection::Body => one(request.body.to_vec()),
            Collection::BodyLength => text(&request.body.len().to_string()),
            Collection::BodyProcessor => text(variables.processor),
            Collection::BodyError | Collection::StrictError => {
                text(if variables.broken { "1" } else { "0" })
            }
            Collection::UnmatchedBoundary | Collection::Duration => text("0"),
            Collection::RemoteAddr => text(
                &request
                    .client
                    .ip
                    .map(|ip| ip.to_string())
                    .unwrap_or_default(),
            ),
            Collection::UniqueId => text(&format!("r{:016x}", self.unique)),
            Collection::Tx => self
                .tx
                .iter()
                .map(|(name, value)| (collection, name.clone(), value.clone()))
                .collect(),
            Collection::MatchedVar => self
                .matched
                .last()
                .map(|found| one(found.value.clone()))
                .unwrap_or_default(),
            Collection::MatchedVarName => self
                .matched
                .last()
                .map(|found| text(&found.name))
                .unwrap_or_default(),
            Collection::MatchedVars => self
                .matched
                .iter()
                .map(|found| (collection, found.name.clone(), found.value.clone()))
                .collect(),
            Collection::MatchedVarsNames => self
                .matched
                .iter()
                .map(|found| {
                    (
                        collection,
                        found.name.clone(),
                        found.name.clone().into_bytes(),
                    )
                })
                .collect(),
            Collection::Absent => Vec::new(),
        }
    }

    /// Replaces `%{name}` by the value of a variable.
    fn expand(&self, text: &str) -> Vec<u8> {
        let mut out = Vec::with_capacity(text.len());
        let mut rest = text;
        while let Some(start) = rest.find("%{") {
            let Some(end) = rest[start..].find('}') else {
                break;
            };
            out.extend_from_slice(&rest.as_bytes()[..start]);
            let name = &rest[start + 2..start + end];
            let (collection, key) = name.split_once(['.', ':']).unwrap_or((name, ""));
            if let Some(collection) = Collection::named(collection) {
                let found = self.collect(collection).into_iter();
                let value = found
                    .into_iter()
                    .find(|(_, name, _)| key.is_empty() || name.eq_ignore_ascii_case(key));
                if let Some((_, _, value)) = value {
                    out.extend(value);
                }
            }
            rest = &rest[start + end + 1..];
        }
        out.extend_from_slice(rest.as_bytes());
        out
    }

    fn perform(&mut self, link: &Link) {
        for variable in &link.variables {
            match variable {
                SetVariable::Set(name, value) => {
                    let name = self.name(name);
                    let value = self.expand(value);
                    self.tx.insert(name, value);
                }
                SetVariable::Add(name, amount) => self.add(name, amount, 1),
                SetVariable::Subtract(name, amount) => self.add(name, amount, -1),
                SetVariable::Unset(name) => {
                    let name = self.name(name);
                    self.tx.remove(&name);
                }
            }
        }
        for control in &link.controls {
            match control {
                Control::EngineOff => self.off = true,
                Control::RemoveById(from, to) => self.removed.push((*from, *to)),
                Control::RemoveByTag(tag) => self.removed_tags.push(tag.clone()),
                Control::RemoveTargetById(from, to, targets) => {
                    self.removed_targets.push((*from, *to, targets.clone()));
                }
                Control::RemoveTargetByTag(tag, targets) => {
                    self.removed_tag_targets
                        .push((tag.clone(), targets.clone()));
                }
            }
        }
    }

    fn name(&self, name: &str) -> String {
        String::from_utf8_lossy(&self.expand(name)).to_ascii_lowercase()
    }

    fn add(&mut self, name: &str, amount: &str, sign: i64) {
        let name = self.name(name);
        let amount = number(&self.expand(amount));
        let current = self.tx.get(&name).map_or(0, |value| number(value));
        let total = current.saturating_add(amount.saturating_mul(sign));
        self.tx.insert(name, total.to_string().into_bytes());
    }
}

#[cfg(test)]
mod tests {
    use rakitra_engine::Client;

    use super::*;
    use crate::load::Loader;

    fn matched(
        rules: &str,
        content_type: &str,
        body: &[u8],
        headers: &[(&str, &[u8])],
    ) -> Vec<u64> {
        let mut headers = headers.to_vec();
        headers.push(("Content-Type", content_type.as_bytes()));
        let request = Request {
            method: "POST",
            path: b"/",
            query: None,
            headers: &headers,
            body,
            body_too_large: false,
            client: Client::default(),
        };
        Loader::from_text(rules).trace(&request).unwrap().matched
    }

    #[test]
    fn multipart_is_inspected_whatever_its_line_ends() {
        let rules = r#"
            SecRule ARGS "@contains attack" "id:1,phase:2,pass"
            SecRule FILES "@endswith .php" "id:2,phase:2,pass"
        "#;
        let body = "--b\nContent-Disposition: form-data; name=\"a\"\n\nattack\n--b\n\
                    Content-Disposition: form-data; name=\"f\"; filename=\"x;y.php\"\n\nz\n--b--\n";
        let kind = "multipart/form-data; boundary=b";
        assert_eq!(matched(rules, kind, body.as_bytes(), &[]), [1, 2]);
        let crlf = body.replace('\n', "\r\n");
        assert_eq!(matched(rules, kind, crlf.as_bytes(), &[]), [1, 2]);
        // Not closed, or without a boundary to go by: inspected whole.
        assert_eq!(matched(rules, kind, b"--b\nattack", &[]), [1]);
        assert_eq!(matched(rules, "multipart/form-data", b"attack", &[]), [1]);
    }

    #[test]
    fn xml_is_read_as_a_backend_reads_it() {
        let rules = r#"SecRule XML:/* "@contains <attack>" "id:1,phase:2,pass""#;
        for body in [
            "<a>&lt;attack&gt;</a>",
            "<a x='&#60;attack&#x3E;'/>",
            "<a x=\"<attack>\"/>",
            "<a><![CDATA[<attack>]]></a>",
        ] {
            assert_eq!(
                matched(rules, "application/xml", body.as_bytes(), &[]),
                [1],
                "{body}"
            );
        }
    }

    #[test]
    fn a_variable_named_after_the_match_is_set_for_every_value() {
        let rules = r#"
            SecRule REQUEST_HEADERS_NAMES "@rx ^.*$" \
                "id:1,phase:2,pass,nolog,capture,t:lowercase,setvar:'tx.seen_%{tx.0}=%{tx.0}'"
            SecRule TX:/^seen_/ "@streq x-bad" "id:2,phase:2,pass"
        "#;
        let headers: &[(&str, &[u8])] = &[("Host", b"a"), ("X-Bad", b"1"), ("Accept", b"b")];
        assert_eq!(matched(rules, "text/plain", b"", headers), [2]);
        // Counting by name, as CRS does to find a parameter sent twice.
        let rules = r#"
            SecRule ARGS_NAMES "@rx ." \
                "id:1,phase:2,pass,nolog,capture,setvar:'tx.n_%{MATCHED_VAR}=+1'"
            SecRule TX:/^n_/ "@gt 1" "id:2,phase:2,pass"
        "#;
        let kind = "application/x-www-form-urlencoded";
        assert_eq!(matched(rules, kind, b"a=1&b=2&a=3", &[]), [2]);
    }
}
