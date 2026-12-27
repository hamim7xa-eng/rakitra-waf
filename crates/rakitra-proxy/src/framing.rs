// SPDX-License-Identifier: AGPL-3.0-only
//! Rejects requests whose length another server could read differently, which is what request
//! smuggling relies on. Pingora repairs some of these; refusing them leaves nothing to interpret.

use http::{Version, header};
use pingora::prelude::RequestHeader;

pub(crate) fn check(request: &RequestHeader) -> Result<(), &'static str> {
    let headers = &request.headers;
    let mut lengths = headers.get_all(header::CONTENT_LENGTH).iter();
    let length = lengths.next();
    if lengths.next().is_some() {
        return Err("repeated content-length");
    }
    if length
        .is_some_and(|value| value.is_empty() || !value.as_bytes().iter().all(u8::is_ascii_digit))
    {
        return Err("invalid content-length");
    }

    let mut encodings = headers.get_all(header::TRANSFER_ENCODING).iter();
    if let Some(encoding) = encodings.next() {
        if request.version != Version::HTTP_11 {
            return Err("transfer-encoding outside HTTP/1.1");
        }
        if length.is_some() {
            return Err("both content-length and transfer-encoding");
        }
        if encodings.next().is_some() || !encoding.as_bytes().eq_ignore_ascii_case(b"chunked") {
            return Err("unsupported transfer-encoding");
        }
    }
    // Some applications (CGI, WSGI) treat `_` and `-` in names as the same.
    if headers
        .keys()
        .any(|name| matches!(name.as_str(), "content_length" | "transfer_encoding"))
    {
        return Err("header name with underscore");
    }
    Ok(())
}
