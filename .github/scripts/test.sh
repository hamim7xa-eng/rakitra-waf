#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# Runs every Rust test that CI runs. More arguments are for the tests, such as --skip.
# The measurements of the AI Advisor (measure...) ask a real provider, cost money, and need a key.
# The eBPF test has its own job.
set -eu

exec cargo test --workspace --locked --no-fail-fast -- --include-ignored \
    --skip measure::measure --skip measure_next --skip measure_ready --skip measure_chat \
    --skip counts_connections_of_the_kernel "$@"
