// SPDX-License-Identifier: AGPL-3.0-only
//! SecLang parser and evaluator, OWASP CRS compatibility (DT-13, DT-16).
//!
//! A rule that uses something which is not supported is left out as a whole, with a note that
//! says why. Rules of the response phases are not evaluated.

mod eval;
mod load;
mod operator;
mod parser;
mod rule;
mod transform;
mod variables;

pub use eval::Trace;
pub use load::{Loader, Note, Options, RuleSetFile};
