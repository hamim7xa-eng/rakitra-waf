#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# Runs the image like docs/installation/docker.md says, and attacks an application behind it.
#   sh deploy/docker/test.sh docker    # with Compose
#   sh deploy/docker/test.sh podman    # without root
# Needs the image rakitra-waf in that engine.
set -eu
cd "$(dirname "$0")/../.."
engine=$1
image=rakitra-waf

work=$(mktemp -d)
clean() {
    if [ "$engine" = docker ]; then
        (cd "$work" && docker compose down --volumes >/dev/null 2>&1) || true
    else
        podman rm --force waf >/dev/null 2>&1 || true
        podman volume rm waf-data >/dev/null 2>&1 || true
    fi
    rm -rf "$work"
}
trap clean EXIT
fail() {
    echo "FAIL: $1" >&2
    exit 1
}

# No application runs behind it: an attack must be refused before anything is sent on, and an
# ordinary request must be sent on, which fails with 502.
sed -e 's/domains: \[shop.example.com\]/domains: [shop.example.com, localhost]/' \
    examples/rakitra-waf.yaml >"$work/rakitra-waf.yaml"
chmod 0644 "$work/rakitra-waf.yaml"
chmod 0755 "$work"

if [ "$engine" = docker ]; then
    sed -e "s|image: .*|image: $image|" -e 's|"80:8080", "443:8443"|"18080:8080"|' \
        deploy/docker/compose.yaml >"$work/compose.yaml"
    (cd "$work" && docker compose up --detach)
    waf() { (cd "$work" && docker compose exec -T rakitra-waf rakitra-waf "$@"); }
else
    # Podman passes IPv6 on as IPv6, so the program has to listen there too.
    sed 's/"0.0.0.0:8080"/"[::]:8080"/' "$work/rakitra-waf.yaml" >"$work/new"
    mv "$work/new" "$work/rakitra-waf.yaml"
    chmod 0644 "$work/rakitra-waf.yaml"
    [ "$(id -u)" != 0 ] || fail "this has to run without root"
    [ "$(podman info --format '{{.Host.Security.Rootless}}')" = true ] || fail "podman runs as root"
    podman run --detach --name waf --publish 18080:8080 --read-only --cap-drop all \
        --security-opt no-new-privileges \
        --tmpfs /run/rakitra-waf:mode=0777 \
        --volume "$work/rakitra-waf.yaml:/etc/rakitra-waf/rakitra-waf.yaml:ro" \
        --volume waf-data:/var/lib/rakitra-waf "$image" >/dev/null
    waf() { podman exec waf rakitra-waf "$@"; }
fi

i=0
until waf status; do
    i=$((i + 1))
    [ $i -lt 50 ] || {
        if [ "$engine" = docker ]; then (cd "$work" && docker compose logs); else podman logs waf; fi
        fail "it does not start"
    }
    sleep 0.2
done
waf config check
waf init --web --json >/dev/null || fail "init"
waf reload

for host in 127.0.0.1 '[::1]'; do
    # Without an answer the code is 000.
    status() {
        curl -s -o /dev/null -w '%{http_code}' -H 'Host: localhost' "http://$host:18080/?$1" || true
    }
    for query in 'file=../../etc/passwd' 'q=1%27%20OR%20%271%27%3D%271' 'q=%3Cscript%3Ealert(1)%3C/script%3E'; do
        code=$(status "$query")
        [ "$code" = 403 ] || fail "attack was not blocked on $host ($code): $query"
    done
    code=$(status 'q=shoes')
    [ "$code" = 502 ] || fail "an ordinary request was not sent on from $host ($code)"
done
echo "PASSED: $engine"
