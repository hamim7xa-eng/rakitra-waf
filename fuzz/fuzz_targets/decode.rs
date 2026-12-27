// SPDX-License-Identifier: AGPL-3.0-only
#![no_main]

use libfuzzer_sys::fuzz_target;
use rakitra_engine::decode::{base64_text, normalize, unescape};

fuzz_target!(|data: &[u8]| {
    let decoded = normalize(data, true);
    assert!(decoded.value.len() <= data.len());
    let _ = normalize(data, false);
    let _ = unescape(data);
    let _ = base64_text(data);
});
