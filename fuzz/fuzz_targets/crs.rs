// SPDX-License-Identifier: AGPL-3.0-only
//! The evaluator for imported rules: its own readers of query, cookies, multipart, JSON and XML,
//! and the transforms. The first byte chooses the declared type.
#![no_main]

use std::sync::LazyLock;

use libfuzzer_sys::fuzz_target;
use rakitra_engine::Request;
use rakitra_seclang::{Loader, RuleSetFile};

const TYPES: [&str; 4] = [
    "application/x-www-form-urlencoded",
    "application/json",
    "application/xml",
    "multipart/form-data; boundary=X",
];

static RULES: LazyLock<RuleSetFile> = LazyLock::new(|| {
    Loader::from_text(
        r#"
        SecRule ARGS|ARGS_NAMES|REQUEST_COOKIES|FILES|MULTIPART_PART_HEADERS|XML:/* "@rx attack" \
            "id:1,phase:2,pass,capture,t:urlDecodeUni,t:htmlEntityDecode,t:jsDecode,t:cssDecode,t:base64Decode,t:utf8toUnicode,t:normalizePathWin,t:removeComments,t:cmdLine,setvar:'tx.a_%{tx.0}=+1'"
        "#,
    )
});

fuzz_target!(|data: &[u8]| {
    let Some((kind, rest)) = data.split_first() else {
        return;
    };
    let kind = TYPES[usize::from(*kind) % TYPES.len()];
    let split = rest.iter().position(|byte| *byte == 0).unwrap_or(rest.len());
    let (text, body) = rest.split_at(split);
    let _ = RULES.trace(&Request {
        method: "POST",
        path: text,
        query: Some(text),
        headers: &[("content-type", kind.as_bytes()), ("cookie", text)],
        body,
        ..Request::default()
    });
});
