#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# Collects the licenses of everything that is part of the program, for the packages.
#   sh deploy/package/licenses.sh <output file>
# Needs cargo-about and a built web panel (web/dist). Settings: about.toml.
set -eu
cd "$(dirname "$0")/../.."

out=$1
web=web/dist/.vite/licenses.txt
[ -s "$web" ] || {
    echo "$web is missing. Run 'pnpm build' in web/ first." >&2
    exit 1
}
rust=$(mktemp)
trap 'rm -f "$rust"' EXIT
cargo about generate --locked --fail --manifest-path crates/rakitra-waf/Cargo.toml \
    --config about.toml --output-file "$rust" deploy/package/licenses.hbs

part() {
    printf '\n%s\n%s\n%s\n\n' "$line" "$1" "$line"
}
line="================================================================================"

mkdir -p "$(dirname "$out")"
{
    echo "Rakitra WAF is free software under the AGPL-3.0-only license."
    echo "It contains the work of other people. These are their licenses."
    part "Rust libraries"
    cat "$rust"
    part "Web panel"
    cat "$web"
    part "Fonts in reports: Noto Sans"
    cat crates/rakitra-control/src/report/fonts/OFL-NotoSans.txt
    part "Fonts in reports: Noto Sans SC"
    cat crates/rakitra-control/src/report/fonts/OFL-NotoSansSC.txt
} >"$out"
