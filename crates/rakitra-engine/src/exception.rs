// SPDX-License-Identifier: AGPL-3.0-only

use std::time::SystemTime;

use crate::input::{Inspection, Location, Request};
use crate::{Detector, Match, Rule, decode};

/// Lets part of an application accept what some rules would refuse (EZ-06). It always names its
/// rules and a path, and it always ends (BR-02).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exception {
    pub id: i64,
    /// A path, or the start of one when it ends with `*`.
    pub path: String,
    /// All methods when empty.
    pub methods: Vec<String>,
    pub rules: Vec<String>,
    /// The only value the rules ignore. `None` turns them off for the whole request.
    pub location: Option<Location>,
    pub expires: SystemTime,
}

impl Exception {
    pub(crate) fn covers(&self, rule: &Rule) -> bool {
        self.rules.contains(&rule.id)
    }

    pub(crate) fn applies(&self, path: &[u8], method: &str) -> bool {
        scope_fits(&self.path, &self.methods, path, method) && self.expires > SystemTime::now()
    }
}

/// The path as an endpoint or exception compares it. `None` when the application may resolve it
/// differently: such a path must not pick its own protection.
pub(crate) fn clear_path(request: &Request<'_>) -> Option<Vec<u8>> {
    let path = decode::normalize(request.path, false);
    (!path.exhausted && !is_ambiguous(request.path, &path.value)).then(|| path.value.into_owned())
}

pub(crate) fn scope_fits(pattern: &str, methods: &[String], path: &[u8], method: &str) -> bool {
    let path_fits = match pattern.strip_suffix('*') {
        Some(start) => path.starts_with(start.as_bytes()),
        None => path == pattern.as_bytes(),
    };
    path_fits && (methods.is_empty() || methods.iter().any(|name| name == method))
}

/// Encoded separators and dot segments mean different things to different servers.
fn is_ambiguous(raw: &[u8], decoded: &[u8]) -> bool {
    let slashes = |path: &[u8]| path.iter().filter(|byte| **byte == b'/').count();
    slashes(raw) != slashes(decoded)
        || decoded
            .iter()
            .any(|byte| matches!(byte, b'\\' | b';' | 0..=0x1f))
        || decoded.windows(2).any(|pair| pair == b"//")
        || decoded
            .split(|byte| *byte == b'/')
            .any(|segment| matches!(segment, b"." | b".."))
}

/// What is left of a match after the exceptions for its rule. An attack elsewhere in the same
/// request still counts, although detectors only report the first place they find.
pub(crate) fn remaining(
    detector: &dyn Detector,
    input: &mut Inspection<'_>,
    found: Match,
    exceptions: &[&Exception],
    used: &mut Vec<i64>,
) -> Result<Option<Match>, String> {
    if let Some(exception) = exceptions.iter().find(|item| item.location.is_none()) {
        used.push(exception.id);
        return Ok(None);
    }
    let covering = |location: &Location| {
        exceptions
            .iter()
            .find(|item| item.location.as_ref() == Some(location))
    };
    let Some(exception) = covering(&found.location) else {
        return Ok(Some(found));
    };
    used.push(exception.id);
    let (skipped_fields, fields) = std::mem::take(&mut input.fields)
        .into_iter()
        .partition(|field| covering(&field.location).is_some());
    let (skipped_files, files) = std::mem::take(&mut input.files)
        .into_iter()
        .partition(|file| covering(&file.location).is_some());
    input.fields = fields;
    input.files = files;
    let rest = detector.inspect(input);
    let mut skipped_fields: Vec<_> = skipped_fields;
    let mut skipped_files: Vec<_> = skipped_files;
    input.fields.append(&mut skipped_fields);
    input.files.append(&mut skipped_files);
    Ok(rest?.filter(|found| covering(&found.location).is_none()))
}
