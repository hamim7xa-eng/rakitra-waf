// SPDX-License-Identifier: AGPL-3.0-only
#![no_main]

use libfuzzer_sys::fuzz_target;
use rakitra_rules::{Config, Snapshot};

fuzz_target!(|text: &str| {
    if let Ok(config) = Config::parse(text) {
        // Whatever validation accepts must compile.
        assert!(Snapshot::compile(&config).is_ok());
    }
});
