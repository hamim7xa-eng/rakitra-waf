// SPDX-License-Identifier: AGPL-3.0-only
//! Request evaluation.
//!
//! This crate performs no I/O, so replay can run exactly the same logic as live traffic.

mod access;
mod body;
pub mod decode;
mod evidence;
mod exception;
mod input;
mod masking;
mod response;

pub use access::{Access, AccessEntries, AccessEntry, Origin};
pub use evidence::Evidence;
pub use exception::Exception;
pub use input::{Client, Field, File, Inspection, Limits, Location, Request, Source};
pub use masking::{MASKED, Masker, Recorded};
pub use response::{Response, ResponseDetector};

use exception::{clear_path, scope_fits};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::SystemTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Matches count towards blocking.
    Block,
    /// Matches are recorded, never blocked.
    Detect,
    /// Not evaluated.
    Off,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub location: Location,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EngineError {
    #[error("rule {rule} failed: {reason}")]
    Rule { rule: String, reason: String },
    #[error("evaluation panicked")]
    Panicked,
}

pub trait Detector: Send + Sync {
    /// Returns the first match, or a reason why the request could not be inspected.
    fn inspect(&self, input: &Inspection<'_>) -> Result<Option<Match>, String>;
}

/// So that applications with the same set can share it.
impl<T: RuleSet + ?Sized> RuleSet for std::sync::Arc<T> {
    fn inspect(
        &self,
        input: &Inspection<'_>,
        skip: &mut dyn FnMut(&str, &Location) -> bool,
    ) -> Result<SetOutcome, String> {
        (**self).inspect(input, skip)
    }
}

pub enum Check {
    Request(Box<dyn Detector>),
    Response(Box<dyn ResponseDetector>),
    /// Many rules with numbers of their own that are evaluated together, such as OWASP CRS.
    Set(Box<dyn RuleSet>),
}

/// What a set of rules found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetOutcome {
    /// The number of each rule that matched, and where.
    pub hits: Vec<(String, Location)>,
    /// The set itself refuses the request, whatever the score of the application says.
    pub block: bool,
}

pub trait RuleSet: Send + Sync {
    /// `skip` tells whether an exception covers the match of one rule; such a match must count
    /// for nothing.
    fn inspect(
        &self,
        input: &Inspection<'_>,
        skip: &mut dyn FnMut(&str, &Location) -> bool,
    ) -> Result<SetOutcome, String>;
}

/// What a match of a rule in block mode does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Adds to the anomaly score (DT-06).
    Score(u32),
    /// Blocks regardless of the score, as virtual patches do (DT-07).
    Block,
    /// Accepts the request without evaluating the rules after this one.
    Allow,
}

pub struct Rule {
    pub id: String,
    pub name: String,
    pub effect: Effect,
    pub mode: Mode,
    /// Has no effect from then on.
    pub expires: Option<SystemTime>,
    pub check: Check,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub rule_id: String,
    pub location: Location,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Allow,
    /// Passed on, but matched at least one rule.
    Flag,
    Block,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    pub action: Action,
    /// Sum of the scores of matching rules in block mode.
    pub score: u32,
    pub hits: Vec<Hit>,
    /// Exceptions that kept a match out of `hits`, by id.
    pub excepted: Vec<i64>,
    /// The access list entry that refused the client.
    pub entry: Option<i64>,
}

/// Different modes for part of an application (EZ-02).
#[derive(Debug, Clone)]
pub struct Endpoint {
    /// A path, or the start of one when it ends with `*`.
    pub path: String,
    /// All methods when empty.
    pub methods: Vec<String>,
    /// Replaces the mode of the application.
    pub mode: Option<Mode>,
    /// Replaces the modes of single rules, by id.
    pub rules: Vec<(String, Mode)>,
}

/// Compiled protection of one application.
pub struct Policy {
    pub mode: Mode,
    /// Requests are blocked when their score reaches this value.
    pub threshold: u32,
    pub limits: Limits,
    pub access: Access,
    /// The first one that fits a request applies.
    pub endpoints: Vec<Endpoint>,
    pub exceptions: Vec<Exception>,
    pub rules: Vec<Rule>,
}

impl Policy {
    /// Evaluates a request. A panic in a detector is returned as an error, so that the caller
    /// can apply its fail-closed or fail-open choice.
    pub fn evaluate(&self, request: &Request<'_>) -> Result<Verdict, EngineError> {
        catch_unwind(AssertUnwindSafe(|| self.evaluate_inner(request)))
            .unwrap_or(Err(EngineError::Panicked))
    }

    /// Evaluates the beginning of a response with the response rules (DT-11).
    pub fn evaluate_response(
        &self,
        request: &Request<'_>,
        response: &Response<'_>,
    ) -> Result<Verdict, EngineError> {
        catch_unwind(AssertUnwindSafe(|| {
            let endpoint = self.endpoint(request);
            let mut tally = Tally::default();
            for rule in &self.rules {
                let Check::Response(detector) = &rule.check else {
                    continue;
                };
                let mode = rule_mode(rule, endpoint);
                if mode == Mode::Off {
                    continue;
                }
                let name = detector
                    .inspect(response)
                    .map_err(|reason| failure(rule, reason))?;
                if name.is_some()
                    && let Some(exception) = self
                        .exceptions_for(request)
                        .iter()
                        .find(|item| item.covers(rule) && item.location.is_none())
                {
                    tally.excepted.push(exception.id);
                    continue;
                }
                if let Some(name) = name {
                    let location = Location::new(Source::Response, name);
                    if tally.add(rule, mode, location) {
                        break;
                    }
                }
            }
            Ok(self.conclude(tally, self.mode_for(endpoint)))
        }))
        .unwrap_or(Err(EngineError::Panicked))
    }

    /// Mode for this request, after the endpoint settings.
    pub fn mode_of(&self, request: &Request<'_>) -> Mode {
        self.mode_for(self.endpoint(request))
    }

    /// Whether the access lists refuse a client, in every mode but `off`.
    pub fn refuses(&self, client: &Client<'_>) -> bool {
        self.access.refuses(client).is_some()
    }

    /// Whether an allow list names the client, so that nothing is held against it.
    pub fn trusts(&self, client: &Client<'_>) -> bool {
        self.access.allows(client)
    }

    /// Whether a request is within a path and methods, read the way endpoints are.
    pub fn within(&self, request: &Request<'_>, path: &str, methods: &[String]) -> bool {
        // A path that cannot be read is counted, so that it is no way around a limit.
        clear_path(request).is_none_or(|clear| scope_fits(path, methods, &clear, request.method))
    }

    pub fn inspects_responses(&self) -> bool {
        self.mode != Mode::Off
            && self
                .rules
                .iter()
                .any(|rule| rule.mode != Mode::Off && matches!(rule.check, Check::Response(_)))
    }

    fn evaluate_inner(&self, request: &Request<'_>) -> Result<Verdict, EngineError> {
        let endpoint = self.endpoint(request);
        let mode = self.mode_for(endpoint);
        let mut tally = Tally::default();
        if mode == Mode::Off {
            return Ok(self.conclude(tally, mode));
        }
        if let Some(refused) = self.access.refuses(&request.client) {
            tally.entry = refused.entry;
            tally.hit(refused.list, Location::new(Source::Request, "ip"));
            tally.block = true;
            return Ok(self.conclude(tally, mode));
        }
        let mut input = Inspection::new(request, &self.limits);
        for rule in &self.rules {
            let mode = rule_mode(rule, endpoint);
            if mode == Mode::Off {
                continue;
            }
            let detector = match &rule.check {
                Check::Request(detector) => detector,
                Check::Set(set) => {
                    self.inspect_set(rule, set.as_ref(), mode, &input, &mut tally)
                        .map_err(|reason| failure(rule, reason))?;
                    continue;
                }
                Check::Response(_) => continue,
            };
            let found = input
                .check_time()
                .and_then(|()| detector.inspect(&input))
                .map_err(|reason| failure(rule, reason))?;
            let found = match found {
                Some(found) => self
                    .without_exceptions(rule, detector.as_ref(), &mut input, found, &mut tally)
                    .map_err(|reason| failure(rule, reason))?,
                None => None,
            };
            if let Some(found) = found
                && tally.add(rule, mode, found.location)
            {
                break;
            }
        }
        // What lies beyond a limit was not inspected, so it cannot be let through.
        if !tally.allow {
            for name in &input.exceeded {
                tally.hit("limit", Location::new(Source::Request, name));
                tally.block = true;
            }
        }
        Ok(self.conclude(tally, mode))
    }

    fn inspect_set(
        &self,
        rule: &Rule,
        set: &dyn RuleSet,
        mode: Mode,
        input: &Inspection<'_>,
        tally: &mut Tally,
    ) -> Result<(), String> {
        input.check_time()?;
        let exceptions = self.exceptions_for(input.request);
        let mut used = Vec::new();
        let outcome = set.inspect(input, &mut |number, location| {
            let full = format!("{}:{number}", rule.id);
            let found = exceptions.iter().find(|item| {
                (item.covers(rule) || item.rules.contains(&full))
                    && item.location.as_ref().is_none_or(|own| own == location)
            });
            if let Some(found) = found {
                used.push(found.id);
            }
            found.is_some()
        })?;
        used.sort_unstable();
        used.dedup();
        tally.excepted.extend(used);
        for (number, location) in outcome.hits {
            tally.hit(&format!("{}:{number}", rule.id), location);
        }
        tally.block |= outcome.block && mode == Mode::Block;
        Ok(())
    }

    fn endpoint(&self, request: &Request<'_>) -> Option<&Endpoint> {
        if self.endpoints.is_empty() {
            return None;
        }
        let path = clear_path(request)?;
        self.endpoints
            .iter()
            .find(|item| scope_fits(&item.path, &item.methods, &path, request.method))
    }

    fn exceptions_for(&self, request: &Request<'_>) -> Vec<&Exception> {
        if self.exceptions.is_empty() {
            return Vec::new();
        }
        let Some(path) = clear_path(request) else {
            return Vec::new();
        };
        self.exceptions
            .iter()
            .filter(|item| item.applies(&path, request.method))
            .collect()
    }

    fn without_exceptions(
        &self,
        rule: &Rule,
        detector: &dyn Detector,
        input: &mut Inspection<'_>,
        found: Match,
        tally: &mut Tally,
    ) -> Result<Option<Match>, String> {
        let mut exceptions = self.exceptions_for(input.request);
        exceptions.retain(|item| item.covers(rule));
        if exceptions.is_empty() {
            return Ok(Some(found));
        }
        exception::remaining(detector, input, found, &exceptions, &mut tally.excepted)
    }

    fn mode_for(&self, endpoint: Option<&Endpoint>) -> Mode {
        endpoint
            .and_then(|endpoint| endpoint.mode)
            .unwrap_or(self.mode)
    }

    fn conclude(&self, tally: Tally, mode: Mode) -> Verdict {
        let reached = tally.score > 0 && tally.score >= self.threshold;
        let action = if mode == Mode::Block && !tally.allow && (tally.block || reached) {
            Action::Block
        } else if tally.hits.is_empty() || (tally.allow && tally.hits.len() == 1) {
            Action::Allow
        } else {
            Action::Flag
        };
        Verdict {
            action,
            score: tally.score,
            hits: tally.hits,
            excepted: tally.excepted,
            entry: tally.entry,
        }
    }
}

#[derive(Default)]
struct Tally {
    score: u32,
    block: bool,
    allow: bool,
    hits: Vec<Hit>,
    excepted: Vec<i64>,
    entry: Option<i64>,
}

impl Tally {
    fn hit(&mut self, rule: &str, location: Location) {
        self.hits.push(Hit {
            rule_id: rule.to_owned(),
            location,
        });
    }

    /// Returns whether the outcome is certain, so that the remaining rules can be skipped.
    fn add(&mut self, rule: &Rule, mode: Mode, location: Location) -> bool {
        self.hit(&rule.id, location);
        if mode != Mode::Block {
            return false;
        }
        match rule.effect {
            Effect::Score(score) => {
                self.score = self.score.saturating_add(score);
                false
            }
            Effect::Block => {
                self.block = true;
                true
            }
            Effect::Allow => {
                self.allow = true;
                true
            }
        }
    }
}

fn rule_mode(rule: &Rule, endpoint: Option<&Endpoint>) -> Mode {
    if rule.expires.is_some_and(|end| end <= SystemTime::now()) {
        return Mode::Off;
    }
    endpoint
        .and_then(|endpoint| endpoint.rules.iter().find(|(id, _)| *id == rule.id))
        .map_or(rule.mode, |(_, mode)| *mode)
}

fn failure(rule: &Rule, reason: String) -> EngineError {
    EngineError::Rule {
        rule: rule.id.clone(),
        reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Always;
    impl Detector for Always {
        fn inspect(&self, _: &Inspection<'_>) -> Result<Option<Match>, String> {
            Ok(Some(Match {
                location: Location::new(Source::Path, ""),
            }))
        }
    }
    struct Fails;
    impl Detector for Fails {
        fn inspect(&self, _: &Inspection<'_>) -> Result<Option<Match>, String> {
            Err("limit reached".into())
        }
    }
    struct Panics;
    impl Detector for Panics {
        fn inspect(&self, _: &Inspection<'_>) -> Result<Option<Match>, String> {
            panic!("detector bug")
        }
    }

    fn rule(effect: Effect, mode: Mode, detector: impl Detector + 'static) -> Rule {
        Rule {
            id: "r".into(),
            name: String::new(),
            effect,
            mode,
            expires: None,
            check: Check::Request(Box::new(detector)),
        }
    }

    fn policy(mode: Mode, rules: Vec<Rule>) -> Policy {
        Policy {
            mode,
            threshold: 5,
            limits: Limits::default(),
            access: Access::default(),
            endpoints: Vec::new(),
            exceptions: Vec::new(),
            rules,
        }
    }

    fn get(path: &str) -> Request<'_> {
        Request {
            method: "GET",
            path: path.as_bytes(),
            ..Request::default()
        }
    }

    fn action(mode: Mode, rules: Vec<Rule>) -> Action {
        policy(mode, rules).evaluate(&get("/")).unwrap().action
    }

    fn score(score: u32) -> Rule {
        rule(Effect::Score(score), Mode::Block, Always)
    }

    #[test]
    fn rules_can_end() {
        let ending = |expires| Rule {
            expires: Some(expires),
            ..score(5)
        };
        let later = SystemTime::now() + std::time::Duration::from_secs(60);
        assert_eq!(action(Mode::Block, vec![ending(later)]), Action::Block);
        let past = SystemTime::UNIX_EPOCH;
        assert_eq!(action(Mode::Block, vec![ending(past)]), Action::Allow);
    }

    #[test]
    fn blocks_only_at_the_threshold() {
        assert_eq!(action(Mode::Block, vec![score(4)]), Action::Flag);
        assert_eq!(action(Mode::Block, vec![score(5)]), Action::Block);
        assert_eq!(action(Mode::Block, vec![score(3), score(2)]), Action::Block);
    }

    #[test]
    fn detect_mode_never_blocks() {
        assert_eq!(action(Mode::Detect, vec![score(9)]), Action::Flag);
        for effect in [Effect::Score(9), Effect::Block] {
            let rules = || vec![rule(effect, Mode::Detect, Always)];
            assert_eq!(action(Mode::Block, rules()), Action::Flag);
            assert_eq!(action(Mode::Detect, rules()), Action::Flag);
        }
    }

    #[test]
    fn off_is_not_evaluated() {
        let panics = |mode| vec![rule(Effect::Score(9), mode, Panics)];
        assert_eq!(action(Mode::Off, panics(Mode::Block)), Action::Allow);
        assert_eq!(action(Mode::Block, panics(Mode::Off)), Action::Allow);
    }

    #[test]
    fn block_and_allow_ignore_the_score() {
        let block = || rule(Effect::Block, Mode::Block, Always);
        let allow = || rule(Effect::Allow, Mode::Block, Always);
        assert_eq!(action(Mode::Block, vec![block()]), Action::Block);
        assert_eq!(action(Mode::Block, vec![allow(), block()]), Action::Allow);
        assert_eq!(action(Mode::Block, vec![block(), allow()]), Action::Block);
        // Recording what an exception would do must not grant it.
        let recorded = rule(Effect::Allow, Mode::Detect, Always);
        assert_eq!(action(Mode::Block, vec![recorded, block()]), Action::Block);
    }

    #[test]
    fn failures_and_panics_are_errors() {
        let failed = policy(Mode::Block, vec![rule(Effect::Block, Mode::Detect, Fails)]);
        assert!(matches!(
            failed.evaluate(&get("/")),
            Err(EngineError::Rule { .. })
        ));
        let panicked = policy(Mode::Block, vec![rule(Effect::Block, Mode::Detect, Panics)]);
        assert_eq!(panicked.evaluate(&get("/")), Err(EngineError::Panicked));
    }

    #[test]
    fn running_out_of_time_is_an_error() {
        let mut slow = policy(Mode::Block, vec![score(1)]);
        slow.limits.time = std::time::Duration::ZERO;
        assert!(matches!(
            slow.evaluate(&get("/")),
            Err(EngineError::Rule { reason, .. }) if reason.contains("time limit")
        ));
    }

    #[test]
    fn exceeded_limits_block() {
        let mut small = policy(Mode::Block, vec![]);
        small.limits.url_bytes = 5;
        assert_eq!(small.evaluate(&get("/1234")).unwrap().action, Action::Allow);
        let verdict = small.evaluate(&get("/12345")).unwrap();
        assert_eq!(verdict.action, Action::Block);
        assert_eq!(verdict.hits[0].location.to_string(), "request:url");
        small.mode = Mode::Detect;
        assert_eq!(small.evaluate(&get("/12345")).unwrap().action, Action::Flag);
    }

    #[test]
    fn endpoints_have_their_own_modes() {
        let mut policy = policy(Mode::Block, vec![score(5)]);
        policy.endpoints = vec![
            Endpoint {
                path: "/cms/*".into(),
                methods: vec!["POST".into()],
                mode: Some(Mode::Detect),
                rules: vec![],
            },
            Endpoint {
                path: "/search".into(),
                methods: vec![],
                mode: None,
                rules: vec![("r".into(), Mode::Off)],
            },
        ];
        let action = |method, path| {
            let request = Request {
                method,
                ..get(path)
            };
            policy.evaluate(&request).unwrap().action
        };
        assert_eq!(action("POST", "/cms/page"), Action::Flag);
        assert_eq!(action("GET", "/cms/page"), Action::Block);
        assert_eq!(action("GET", "/search"), Action::Allow);
        assert_eq!(action("GET", "/search/x"), Action::Block);
        // Paths that lead elsewhere keep the protection of the application.
        for path in [
            "/cms/../admin",
            "/cms/%2e%2e/admin",
            "/cms/..;/admin",
            "/cms/..%2fadmin",
            "/cms/..%5cadmin",
            "/cms/%2525252e",
            "/cms//admin",
        ] {
            assert_eq!(action("POST", path), Action::Block, "{path}");
        }
    }

    /// Finds `x` in any value.
    struct FindsX;
    impl Detector for FindsX {
        fn inspect(&self, input: &Inspection<'_>) -> Result<Option<Match>, String> {
            input.find(&[Source::Query], |_, value| value.contains(&b'x'))
        }
    }

    fn with_exception(location: Option<&str>, seconds: i64) -> Policy {
        let now = std::time::SystemTime::now();
        let distance = std::time::Duration::from_secs(seconds.unsigned_abs());
        let mut policy = policy(
            Mode::Block,
            vec![rule(Effect::Score(5), Mode::Block, FindsX)],
        );
        policy.exceptions = vec![Exception {
            id: 7,
            path: "/a/*".into(),
            methods: vec!["GET".into()],
            rules: vec!["r".into()],
            location: location.map(|text| Location::parse(text).unwrap()),
            expires: if seconds > 0 {
                now + distance
            } else {
                now - distance
            },
        }];
        policy
    }

    fn query<'a>(path: &'a str, query: &'a str) -> Request<'a> {
        Request {
            query: Some(query.as_bytes()),
            ..get(path)
        }
    }

    #[test]
    fn exceptions_are_narrow() {
        let policy = with_exception(Some("query:note"), 60);
        let verdict = policy.evaluate(&query("/a/b", "note=x")).unwrap();
        assert_eq!(verdict.action, Action::Allow);
        assert_eq!(verdict.excepted, [7]);
        for (path, other) in [
            ("/a/b", "id=x"),
            // The first match is excepted, the second one is not.
            ("/a/b", "note=x&id=x"),
            ("/b", "note=x"),
            // The application may see /b here.
            ("/a/../b", "note=x"),
            ("/a/%2e%2e/b", "note=x"),
        ] {
            let verdict = policy.evaluate(&query(path, other)).unwrap();
            assert_eq!(verdict.action, Action::Block, "{path}?{other}");
        }
        let post = Request {
            method: "POST",
            ..query("/a/b", "note=x")
        };
        assert_eq!(policy.evaluate(&post).unwrap().action, Action::Block);
    }

    #[test]
    fn exceptions_for_a_whole_rule_and_expired_ones() {
        let request = query("/a/b", "note=x&id=x");
        let whole = with_exception(None, 60);
        assert_eq!(whole.evaluate(&request).unwrap().action, Action::Allow);
        let expired = with_exception(None, -1);
        assert_eq!(expired.evaluate(&request).unwrap().action, Action::Block);
    }

    #[test]
    fn evidence_is_the_smallest_part_that_matches() {
        let policy = policy(
            Mode::Block,
            vec![rule(Effect::Score(5), Mode::Block, FindsX)],
        );
        let request = query("/", "a=1&b=hello+x+world");
        let location = Location::parse("query:b").unwrap();
        let evidence = policy.evidence(&request, "r", &location).unwrap();
        assert_eq!(evidence.value, b"hello x world");
        assert_eq!((evidence.start, evidence.end), (6, 7));
        let other = Location::parse("query:a").unwrap();
        assert_eq!(policy.evidence(&request, "r", &other), None);

        // At the very beginning of a long value, and at its end.
        for (value, start) in [("xhelloworldhello", 0), ("helloworldhellox", 15)] {
            let query_text = format!("b={value}");
            let evidence = policy.evidence(&query("/", &query_text), "r", &location);
            let evidence = evidence.unwrap();
            assert_eq!(
                (evidence.start, evidence.end),
                (start, start + 1),
                "{value}"
            );
        }
    }
}
