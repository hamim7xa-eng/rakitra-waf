// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use rakitra_engine::{EngineError, Limits, Request, Verdict};

/// One inspected request or response.
pub struct Observation<'a> {
    pub app: &'a str,
    pub request: &'a Request<'a>,
    pub limits: &'a Limits,
    pub result: &'a Result<Verdict, EngineError>,
    /// Present when something was found. The visitor of a refused request sees it.
    pub id: Option<&'a str>,
    /// The status the request was refused with.
    pub refused: Option<u16>,
    pub threshold: u32,
    /// It was the response that was inspected. The request was observed before.
    pub is_response: bool,
}

/// A request that is over, also one that was not inspected.
#[derive(Debug, Clone, Copy)]
pub struct Finished<'a> {
    pub app: &'a str,
    /// Absent when the client left before it was answered.
    pub status: Option<u16>,
    pub refused: bool,
    /// Something was found in the request or the response.
    pub found: bool,
    /// What the inspection added to the time.
    pub inspection: Duration,
    /// From the request to the end of the answer. Absent for WebSocket, which has no such end.
    pub total: Option<Duration>,
}

/// Learns about traffic while it is handled, so it must return at once (NF-04).
pub trait Observer: Send + Sync + 'static {
    fn observe(&self, observation: &Observation<'_>);
    fn finish(&self, finished: &Finished<'_>);
}
