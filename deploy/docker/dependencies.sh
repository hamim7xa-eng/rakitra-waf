#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# Builds the libraries of the program in a copy made by skeleton.sh. Arguments go to cargo.
set -eu

cargo build --release --locked --package rakitra-waf "$@"
# Our own crates were empty. Cargo compares times, and could take them for the real ones.
set --
for manifest in crates/*/Cargo.toml; do
    set -- "$@" --package "$(basename "$(dirname "$manifest")")"
done
cargo clean --release "$@"
