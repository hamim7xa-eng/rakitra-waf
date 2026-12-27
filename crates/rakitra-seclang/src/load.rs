// SPDX-License-Identifier: AGPL-3.0-only
//! Reads rule files, and tells what of them is not used.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::parser::{self, Directive};
use crate::rule::{self, Defaults, Disruptive, Flow, Parsed, Rule};

/// One line that has no effect, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Note {
    pub file: String,
    pub line: usize,
    /// The number of the rule, when it has one.
    pub rule: Option<u64>,
    pub reason: String,
}

/// Settings of OWASP CRS. They have no effect on other rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub paranoia: u8,
    /// The anomaly score at which CRS refuses a request.
    pub threshold: u32,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            paranoia: 1,
            threshold: 5,
        }
    }
}

pub(crate) enum Step {
    Rule(Box<Rule>),
    Marker(String),
}

/// Compiled rules, ready to be evaluated.
pub struct RuleSetFile {
    /// Phase 1 and phase 2, in the order of the files.
    pub(crate) phases: [Vec<Step>; 2],
    pub(crate) defaults: Defaults,
    notes: Vec<Note>,
}

impl RuleSetFile {
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    pub fn len(&self) -> usize {
        let steps = self.phases.iter().flatten();
        steps.filter(|step| matches!(step, Step::Rule(_))).count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Default)]
pub struct Loader {
    steps: Vec<(u8, Step)>,
    notes: Vec<Note>,
    deny: [bool; 2],
    ids: HashSet<u64>,
    /// A chain that waits for its next rule.
    chain: Option<Rule>,
    /// The rest of a chain that is left out.
    dropping: bool,
}

impl Loader {
    /// Loads a directory of OWASP CRS, a directory of `.conf` files, or one file.
    pub fn load(path: &Path, options: Options) -> Result<RuleSetFile, String> {
        let mut loader = Self::default();
        let failed = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
        if !path.is_dir() {
            loader.file(path).map_err(|error| failed(path, error))?;
            return Ok(loader.finish());
        }
        let rules = path.join("rules");
        let crs = rules.is_dir();
        if crs {
            let setup = ["crs-setup.conf", "crs-setup.conf.example"]
                .iter()
                .map(|name| path.join(name))
                .find(|file| file.is_file())
                .ok_or_else(|| format!("{}: crs-setup.conf is missing", path.display()))?;
            loader.file(&setup).map_err(|error| failed(&setup, error))?;
            // Before the rules of CRS fill in their defaults.
            let Options {
                paranoia,
                threshold,
            } = options;
            loader.text(
                &format!(
                    "SecAction \"id:1,phase:1,pass,nolog,\
                     setvar:tx.blocking_paranoia_level={paranoia},\
                     setvar:tx.detection_paranoia_level={paranoia},\
                     setvar:tx.inbound_anomaly_score_threshold={threshold}\""
                ),
                "settings",
                path,
            );
        }
        let folder: PathBuf = if crs { rules } else { path.to_path_buf() };
        let mut files: Vec<PathBuf> = std::fs::read_dir(&folder)
            .map_err(|error| failed(&folder, error))?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|file| {
                file.extension()
                    .is_some_and(|extension| extension == "conf")
            })
            .collect();
        files.sort();
        for file in files {
            loader.file(&file).map_err(|error| failed(&file, error))?;
        }
        Ok(loader.finish())
    }

    /// Loads rules given as text, such as one a user wants to try.
    pub fn from_text(text: &str) -> RuleSetFile {
        let mut loader = Self::default();
        loader.text(text, "rules", Path::new("."));
        loader.finish()
    }

    fn file(&mut self, path: &Path) -> std::io::Result<()> {
        let text = std::fs::read_to_string(path)?;
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.text(&text, &name, path.parent().unwrap_or(Path::new(".")));
        Ok(())
    }

    fn text(&mut self, text: &str, file: &str, folder: &Path) {
        for directive in parser::directives(text) {
            let (line, result) = match directive {
                Ok(directive) => (directive.line, self.directive(&directive, folder)),
                Err((line, reason)) => (line, Err((None, reason))),
            };
            if let Err((rule, reason)) = result {
                self.notes.push(Note {
                    file: file.to_owned(),
                    line,
                    rule,
                    reason,
                });
            }
        }
    }

    fn directive(
        &mut self,
        directive: &Directive,
        folder: &Path,
    ) -> Result<(), (Option<u64>, String)> {
        let arguments: Vec<&str> = directive.arguments.iter().map(String::as_str).collect();
        let simple = |reason: &str| (None, reason.to_owned());
        match (directive.name.to_ascii_lowercase().as_str(), &arguments[..]) {
            ("secrule", [variables, operator, rest @ ..]) => {
                let actions = rest.first().copied().unwrap_or_default();
                self.rule(Some(variables), Some(operator), actions, folder)
            }
            ("secaction", [actions]) => self.rule(None, None, actions, folder),
            ("secmarker", [name]) => {
                for phase in [1, 2] {
                    self.steps.push((phase, Step::Marker((*name).to_owned())));
                }
                Ok(())
            }
            ("secdefaultaction", [actions]) => {
                let actions = parser::actions(actions);
                let phase = actions.iter().find(|(name, _)| name == "phase");
                let deny = actions
                    .iter()
                    .any(|(name, _)| name == "deny" || name == "drop");
                match phase.map(|(_, value)| value.as_str()) {
                    Some("1") => self.deny[0] = deny,
                    Some("2" | "request") => self.deny[1] = deny,
                    _ => {}
                }
                Ok(())
            }
            ("secruleremovebyid", list) => {
                let ranges: Vec<(u64, u64)> = list
                    .iter()
                    .flat_map(|item| item.split([' ', ',']))
                    .filter_map(|item| {
                        let (from, to) = item.split_once('-').unwrap_or((item, item));
                        Some((from.parse().ok()?, to.parse().ok()?))
                    })
                    .collect();
                self.steps.retain(|(_, step)| match step {
                    Step::Rule(rule) => !ranges
                        .iter()
                        .any(|(from, to)| (*from..=*to).contains(&rule.id)),
                    Step::Marker(_) => true,
                });
                Ok(())
            }
            ("secruleremovebytag", [tag]) => {
                self.steps.retain(|(_, step)| match step {
                    Step::Rule(rule) => !rule.tags.iter().any(|own| own == tag),
                    Step::Marker(_) => true,
                });
                Ok(())
            }
            (name @ ("secruleupdatetargetbyid" | "secruleupdatetargetbytag"), [which, list]) => {
                let targets = rule::targets(list).map_err(|reason| (None, reason))?;
                for (_, step) in &mut self.steps {
                    let Step::Rule(rule) = step else { continue };
                    let fits = if name.ends_with("byid") {
                        which.parse() == Ok(rule.id)
                    } else {
                        rule.tags.iter().any(|tag| tag == which)
                    };
                    if fits && let Some(link) = rule.links.first_mut() {
                        link.targets.extend(targets.iter().cloned());
                    }
                }
                Ok(())
            }
            ("seccomponentsignature" | "seccollectiontimeout", _) => Ok(()),
            _ => Err(simple(&format!(
                "the directive {} is not used here",
                directive.name
            ))),
        }
    }

    fn rule(
        &mut self,
        variables: Option<&str>,
        operator: Option<&str>,
        actions: &str,
        folder: &Path,
    ) -> Result<(), (Option<u64>, String)> {
        // Whether a chain continues is needed even when the rule cannot be read.
        let chains = parser::actions(actions)
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case("chain"));
        if self.dropping {
            self.dropping = chains;
            return Ok(());
        }
        let parsed = match rule::parse(variables, operator, actions, folder) {
            Ok(parsed) => parsed,
            Err(reason) => {
                let id = self.chain.take().map(|rule| rule.id).or_else(|| {
                    parser::actions(actions)
                        .iter()
                        .find(|(name, _)| name == "id")
                        .and_then(|(_, value)| value.parse().ok())
                });
                self.dropping = chains;
                return Err((id, reason));
            }
        };
        let Parsed {
            id,
            phase,
            tags,
            link,
            flow,
            disruptive,
            log,
            chained,
        } = parsed;
        let mut rule = match self.chain.take() {
            Some(mut rule) => {
                rule.links.push(link);
                // What the last rule of a chain says about the flow applies to the chain.
                if !matches!(flow, Flow::Next) {
                    rule.flow = flow;
                }
                rule
            }
            None => {
                let id = id.ok_or_else(|| (None, "rule without an id".to_owned()))?;
                if !self.ids.insert(id) {
                    self.dropping = chained;
                    return Err((Some(id), "the id is already used by another rule".into()));
                }
                Rule {
                    id,
                    phase: phase.unwrap_or(2),
                    tags,
                    links: vec![link],
                    flow,
                    // Without one of its own, the default action of the phase applies.
                    disruptive: disruptive.or(Some(Disruptive::Block)),
                    log,
                }
            }
        };
        if chained {
            self.chain = Some(rule);
            return Ok(());
        }
        match rule.phase {
            1 | 2 => {
                let phase = rule.phase;
                rule.links.shrink_to_fit();
                self.steps.push((phase, Step::Rule(Box::new(rule))));
                Ok(())
            }
            // Logging changes nothing about a request.
            5 => Ok(()),
            _ => Err((
                Some(rule.id),
                "response rules (phase 3 and 4) are not supported yet".into(),
            )),
        }
    }

    fn finish(mut self) -> RuleSetFile {
        if let Some(rule) = self.chain.take() {
            self.notes.push(Note {
                file: String::new(),
                line: 0,
                rule: Some(rule.id),
                reason: "the chain is not finished".into(),
            });
        }
        let mut phases = [Vec::new(), Vec::new()];
        for (phase, step) in self.steps {
            phases[usize::from(phase - 1)].push(step);
        }
        RuleSetFile {
            phases,
            defaults: Defaults { deny: self.deny },
            notes: self.notes,
        }
    }
}
