// SPDX-License-Identifier: AGPL-3.0-only

/// The beginning of a response, not compressed.
#[derive(Debug, Clone, Copy)]
pub struct Response<'a> {
    pub status: u16,
    pub body: &'a [u8],
}

pub trait ResponseDetector: Send + Sync {
    /// Returns the name of what was found, or a reason why the response could not be inspected.
    fn inspect(&self, response: &Response<'_>) -> Result<Option<&'static str>, String>;
}
