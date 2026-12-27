// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use crate::input::{Field, Inspection, Limits, Location, Request};
use crate::{Check, Policy};

/// The value a rule matched, for administrators (EZ-04).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    /// As the detector read it, after decoding.
    pub value: Vec<u8>,
    /// The smallest part found that the rule still matches.
    pub start: usize,
    pub end: usize,
}

impl Policy {
    /// Finds out which part of a value a rule matched. Detectors do not tell, because live
    /// traffic does not need it. Only call this with a recorded, masked request.
    pub fn evidence(
        &self,
        request: &Request<'_>,
        rule: &str,
        location: &Location,
    ) -> Option<Evidence> {
        let rule = self.rules.iter().find(|item| item.id == rule)?;
        let Check::Request(detector) = &rule.check else {
            return None;
        };
        let limits = Limits {
            time: Duration::from_secs(1),
            ..self.limits
        };
        let mut input = Inspection::new(request, &limits);
        let fields = std::mem::take(&mut input.fields);
        input.files.clear();
        let mut matches = |value: &[u8]| {
            input.fields = vec![Field {
                location: location.clone(),
                variants: vec![value.to_vec()],
                exhausted: false,
            }];
            matches!(detector.inspect(&input), Ok(Some(_)))
        };
        // A rule that also matches nothing at all does not look at this value.
        if matches(b"") {
            return None;
        }
        let value = fields
            .into_iter()
            .filter(|field| field.location == *location)
            .flat_map(|field| field.variants)
            .find(|value| matches(value))?;
        let (mut start, mut end) = (0, value.len());
        // The end goes first, because the beginning of an attack explains more:
        // `<script>` rather than `</script>`.
        let mut step = value.len() / 2;
        while step > 0 {
            while end - step > start && matches(&value[start..end - step]) {
                end -= step;
            }
            step /= 2;
        }
        step = (end - start) / 2;
        while step > 0 {
            while start + step < end && matches(&value[start + step..end]) {
                start += step;
            }
            step /= 2;
        }
        Some(Evidence { value, start, end })
    }
}
