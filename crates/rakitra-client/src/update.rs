// SPDX-License-Identifier: AGPL-3.0-only
//! Signed updates (W38).

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct UpdateInfo {
    pub version: String,
    pub notes: String,
    /// Size of the program.
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Updates {
    /// Version that runs.
    pub version: String,
    pub target: String,
    /// `false` when the program was built without a release key, so it installs nothing.
    pub trusted: bool,
    /// Where releases are looked for, without what may be secret in it. Set in the file.
    pub source: Option<String>,
    /// Found by the last check, and newer than what runs.
    pub available: Option<UpdateInfo>,
    /// Installed at the next start of the service.
    pub pending: Option<UpdateInfo>,
}
