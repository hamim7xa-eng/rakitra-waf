#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# Measures the delay and memory that Rakitra WAF adds at 1,000 requests a second (G4, NF-08),
# on a machine limited to the size of the reference server: 2 CPUs and 4 GB, Ubuntu 24.04.
# Usage: tests/load.sh <image of rakitra-waf>
#        WAF_HOST=<address> APP_HOST=<address> tests/load.sh
#
# The second form measures a server that is already installed, from another machine. The WAF
# serves shop.example.com on ports 80 and 443 and forwards to port 80 of APP_HOST, which also
# answers on 443 for the direct measurement. It needs only oha, curl and python3, and does not
# report memory: read VmHWM of the process on the server.
#
# Needs docker, oha, openssl, python3 and taskset. The program is taken from the image, so it is
# the one users get. Set WAF_CPUS, APP_CPUS and LOAD_CPUS to CPUs that do not share a core.
# RATE, SECONDS_PER_RUN and ROUNDS change how much is measured.
set -euo pipefail

if [ -n "${WAF_HOST:-}" ]; then
    : "${APP_HOST:?set APP_HOST as well}"
else
    image=${1:?give the image, built with: docker build -f deploy/docker/Dockerfile -t rakitra-waf .}
fi
root=$(cd "$(dirname "$0")/.." && pwd)
rate=${RATE:-1000}
duration=${SECONDS_PER_RUN:-60}
rounds=${ROUNDS:-3}
waf_cpus=${WAF_CPUS:-0,1}
app_cpus=${APP_CPUS:-2,3}
load_cpus=${LOAD_CPUS:-4-7}
work=$(mktemp -d)
network=rakitra-load-$$
app=$network-app
waf=$network-waf

cleanup() {
    if [ -z "${WAF_HOST:-}" ]; then
        docker rm -f "$app" "$waf" rakitra-load-copy-$$ >/dev/null 2>&1 || true
        docker network rm "$network" >/dev/null 2>&1 || true
    fi
    rm -rf "$work"
}
trap cleanup EXIT

# Containers that stand in for the two machines.
start_containers() {
    openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 2 \
        -subj /CN=shop.example.com -addext subjectAltName=DNS:shop.example.com \
        -keyout "$work/tls.key" -out "$work/tls.crt" 2>/dev/null
    cat >"$work/app.conf" <<'CONF'
server {
    listen 80;
    listen 443 ssl;
    ssl_certificate /work/tls.crt;
    ssl_certificate_key /work/tls.key;
    keepalive_requests 1000000;
    default_type text/plain;
    location / { return 200 "ok\n"; }
}
CONF
    # Only addresses and TLS change. Rules, limits and modes stay what users receive.
    sed -e 's|# listen_tls: \["0.0.0.0:8443"\]|listen_tls: ["0.0.0.0:8443"]|' \
        -e 's|web_ui: true|web_ui: false|' \
        -e 's|/var/lib/rakitra-waf/rakitra-waf.db|/tmp/data/waf.db|' \
        -e 's|/run/rakitra-waf/admin.sock|/tmp/admin.sock|' \
        -e "s|- 127.0.0.1:3000|- $app:80|" \
        -e 's|^    balance: round_robin|    tls: { certificate: /work/tls.crt, key: /work/tls.key, redirect: false }\n&|' \
        "$root/examples/rakitra-waf.yaml" >"$work/config.yaml"
    chmod 755 "$work"
    chmod 644 "$work"/*

    docker create --name rakitra-load-copy-$$ "$image" >/dev/null
    docker cp rakitra-load-copy-$$:/usr/bin/rakitra-waf "$work/rakitra-waf"
    docker network create "$network" >/dev/null
    docker run -d --name "$app" --network "$network" --cpuset-cpus "$app_cpus" \
        -v "$work:/work:ro" -v "$work/app.conf:/etc/nginx/conf.d/default.conf:ro" \
        nginx:stable-alpine >/dev/null
    docker run -d --name "$waf" --network "$network" --cpuset-cpus "$waf_cpus" --memory 4g \
        -v "$work:/work:ro" ubuntu:24.04 /work/rakitra-waf run --config /work/config.yaml >/dev/null
    address() { docker inspect -f '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}' "$1"; }
    app_ip=$(address "$app")
    waf_ip=$(address "$waf")
}

if [ -n "${WAF_HOST:-}" ]; then
    waf_ip=$WAF_HOST app_ip=$APP_HOST http_port=${WAF_HTTP:-80} https_port=${WAF_HTTPS:-443}
    pin=()
else
    start_containers
    http_port=8080 https_port=8443
    pin=(taskset -c "$load_cpus")
fi

for _ in $(seq 100); do
    code=$(curl -s -o /dev/null -w '%{http_code}' -H 'Host: shop.example.com' "http://$waf_ip:$http_port/" || true)
    [ "$code" = 200 ] && break
    sleep 0.2
done
if [ "$code" != 200 ]; then
    echo "the WAF answered $code instead of 200" >&2
    [ -n "${WAF_HOST:-}" ] || docker logs "$waf" | tail -n 20 >&2
    exit 1
fi
attack=$(curl -s -o /dev/null -w '%{http_code}' -H 'Host: shop.example.com' \
    "http://$waf_ip:$http_port/?q=%3Cscript%3Ealert(1)%3C%2Fscript%3E")
[ "$attack" = 403 ] || { echo "rules are not active: an attack got $attack" >&2; exit 1; }

python3 -I -c 'import json; print(json.dumps([{"name": "Gayo coffee 250 g", "price": 85000, "note": "it\u0027s fresh"}] * 150))' >"$work/body.json"
browser=(-H 'User-Agent: Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36'
    -H 'Accept: text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8'
    -H 'Accept-Language: en-US,en;q=0.9' -H 'Cookie: session=2f8a91c0de; theme=dark')

# run <name of the result> <seconds> <server> <http|https> <port> <path> [oha arguments]
# The address has the name, so that TLS gets the server name the certificate is chosen by.
run() {
    local out=$1 seconds=$2 server=$3 scheme=$4 port=$5 path=$6
    shift 6
    ${pin[@]+"${pin[@]}"} oha --no-tui --output-format json -z "${seconds}s" -q "$rate" -c 50 \
        --latency-correction --insecure "${browser[@]}" \
        --connect-to "shop.example.com:$port:$server:$port" \
        "$@" "$scheme://shop.example.com:$port$path" >"$work/$out.json"
    # A measurement of refused connections or error pages says nothing.
    python3 -I -c 'import json, sys
r = json.load(open(sys.argv[1]))
codes = r["statusCodeDistribution"]
if codes.get("200", 0) < 0.99 * max(1, sum(codes.values())) or not codes:
    sys.exit(f"{sys.argv[2]}: not measured, answers {codes}, errors " + str(r["errorDistribution"]))' \
        "$work/$out.json" "$out"
}
page='/products/7?color=red&page=2'
post=(-m POST -H 'Content-Type: application/json' -D "$work/body.json")

echo "Warming up..."
run warmup 10 "$waf_ip" http "$http_port" "$page"
run warmup 10 "$waf_ip" https "$https_port" "$page"
for round in $(seq "$rounds"); do
    echo "Round $round of $rounds"
    run "GET-direct-$round" "$duration" "$app_ip" http 80 "$page"
    run "GET-waf-$round" "$duration" "$waf_ip" http "$http_port" "$page"
    run "GET_TLS-direct-$round" "$duration" "$app_ip" https 443 "$page"
    run "GET_TLS-waf-$round" "$duration" "$waf_ip" https "$https_port" "$page"
    run "POST_JSON_10KB-direct-$round" "$duration" "$app_ip" http 80 /api "${post[@]}"
    run "POST_JSON_10KB-waf-$round" "$duration" "$waf_ip" http "$http_port" /api "${post[@]}"
done

peak=0
[ -n "${WAF_HOST:-}" ] || peak=$(docker exec "$waf" sh -c 'grep VmHWM /proc/1/status' | awk '{print $2}')
python3 -I - "$work" "$rounds" "$rate" "$peak" <<'PYTHON'
import json, statistics, sys

work, rounds, rate, peak = sys.argv[1], int(sys.argv[2]), float(sys.argv[3]), int(sys.argv[4])
print(f"\n{'':<15}{'p50 direct':>11}{'p50 WAF':>10}{'p99 direct':>12}{'p99 WAF':>10}{'added p99':>11}{'rps':>8}{'not 200':>9}")
for name in ["GET", "GET_TLS", "POST_JSON_10KB"]:
    runs = {side: [json.load(open(f"{work}/{name}-{side}-{n}.json")) for n in range(1, rounds + 1)]
            for side in ["direct", "waf"]}
    ms = lambda side, key: [r["latencyPercentiles"][key] * 1000 for r in runs[side]]
    added = [w - d for w, d in zip(ms("waf", "p99"), ms("direct", "p99"))]
    # Requests cut off by the end of a run are not failures.
    other = sum(count for r in runs["waf"] for code, count in r["statusCodeDistribution"].items() if code != "200")
    other += sum(count for r in runs["waf"] for error, count in r["errorDistribution"].items()
                 if "deadline" not in error)
    median = statistics.median
    print(f"{name:<15}{median(ms('direct', 'p50')):>9.2f}ms{median(ms('waf', 'p50')):>8.2f}ms"
          f"{median(ms('direct', 'p99')):>10.2f}ms{median(ms('waf', 'p99')):>8.2f}ms"
          f"{median(added):>9.2f}ms{median(r['summary']['requestsPerSec'] for r in runs['waf']):>8.0f}{other:>9}")
    print(f"{'':<15}added p99 of each round: {', '.join(f'{a:.2f}' for a in added)} ms")
if peak:
    print(f"\nPeak memory of rakitra-waf: {peak / 1024:.0f} MB (target below 256 MB)")
PYTHON
