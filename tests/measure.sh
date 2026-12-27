#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# Measures detection through the real proxy with the example configuration.
# Usage: tests/measure.sh <BlazeHTTP testcases folder> [GoTestWAF folder with a built ./gotestwaf]
set -euo pipefail

dataset=${1:?give the folder with the BlazeHTTP test cases}
gotestwaf=${2:-}
root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
proxy=127.0.0.1:18080
upstream=127.0.0.1:18081
pids=()
stop() {
    for pid in ${pids[@]+"${pids[@]}"}; do
        kill "$pid" 2>/dev/null || true
        wait "$pid" 2>/dev/null || true
    done
    rm -rf "$work"
}
trap stop EXIT

cargo build --release --manifest-path "$root/Cargo.toml" -p rakitra-waf -p xtask
bin=$root/target/release

# Only addresses change. Rules, limits and modes stay what users receive.
sed -e "s|listen: \[\"0.0.0.0:8080\"\]|listen: [\"$proxy\"]|" \
    -e "s|/run/rakitra-waf/admin.sock|$work/admin.sock|" \
    -e "s|/var/lib/rakitra-waf/rakitra-waf.db|$work/waf.db|" \
    -e "s|web_ui: true|web_ui: false|" \
    -e "s|domains: \[shop.example.com\]|domains: [shop.example.com, localhost]|" \
    -e "s|- 127.0.0.1:3000|- $upstream|" \
    "$root/examples/rakitra-waf.yaml" >"$work/config.yaml"

"$bin/xtask" upstream "$upstream" &
pids+=($!)
"$bin/rakitra-waf" run --config "$work/config.yaml" >"$work/log" 2>&1 &
pids+=($!)
for _ in $(seq 50); do
    code=$(curl -s -o /dev/null -w '%{http_code}' "http://localhost:18080/" || true)
    [ "$code" = 200 ] && break
    sleep 0.1
done
if [ "$code" != 200 ]; then
    echo "The proxy did not start:" >&2
    tail -n 20 "$work/log" >&2
    exit 1
fi

echo "== BlazeHTTP samples"
"$bin/xtask" dataset "$dataset" --through "$proxy"
echo "Errors in the log of the proxy:"
grep -E "ERROR" "$work/log" | head -n 5 || true
"$bin/rakitra-waf" doctor --socket "$work/admin.sock" | grep -A 1 -E "Storage|stored" || true

if [ -n "$gotestwaf" ]; then
    echo "== GoTestWAF"
    # --noEmailReport keeps the result on this computer.
    (cd "$gotestwaf" && ./gotestwaf --url http://localhost:18080 --noEmailReport \
        --reportFormat json --reportPath "$work" --reportName gotestwaf --skipWAFIdentification \
        --workers 8 --sendDelay 1 --randomDelay 1 --logLevel error </dev/null)
    cp "$work/gotestwaf.json" "$root/target/gotestwaf.json"
    echo "Details: target/gotestwaf.json"
fi
