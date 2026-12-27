// SPDX-License-Identifier: AGPL-3.0-only
//! Body parsers, followed by every detector. The first byte chooses the declared type.
#![no_main]

use std::sync::LazyLock;

use libfuzzer_sys::fuzz_target;
use rakitra_engine::{Policy, Request};
use rakitra_rules::{Config, Snapshot};

const TYPES: [&str; 6] = [
    "",
    "application/x-www-form-urlencoded",
    "application/json",
    "application/xml",
    "multipart/form-data; boundary=X",
    "image/svg+xml",
];

static POLICY: LazyLock<Policy> = LazyLock::new(|| {
    let config = Config::parse(include_str!("../../examples/rakitra-waf.yaml")).unwrap();
    Snapshot::compile(&config).unwrap().apps.remove(0).policy
});

fuzz_target!(|data: &[u8]| {
    let Some((kind, body)) = data.split_first() else {
        return;
    };
    let kind = TYPES[usize::from(*kind) % TYPES.len()];
    let encoding = if kind.is_empty() { &b"gzip"[..] } else { b"" };
    let request = Request {
        method: "POST",
        path: b"/",
        headers: &[
            ("content-type", kind.as_bytes()),
            ("content-encoding", encoding),
        ],
        body,
        ..Request::default()
    };
    // Running out of time is an expected answer. A panic is not.
    if let Err(error) = POLICY.evaluate(&request) {
        assert!(error.to_string().contains("time limit"), "{error}");
    }
});
