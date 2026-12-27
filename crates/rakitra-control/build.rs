// SPDX-License-Identifier: AGPL-3.0-only
//! Rebuilds this crate when the web panel was rebuilt, so the new files get embedded.

fn main() {
    println!("cargo::rerun-if-changed=../../web/dist");
}
