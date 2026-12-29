#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# Builds the website with keys made for this test, and installs from it like a person would.
#   sh deploy/site/test.sh <folder with packages>
# Needs Linux, Docker, Python, and what build.sh needs.
set -eu
cd "$(dirname "$0")/../.."

work=$(mktemp -d)
server=
trap '[ -z "$server" ] || kill "$server"; rm -rf "$work"' EXIT
mkdir -m 0700 "$work/gnupg"
export GNUPGHOME="$work/gnupg"
gpg --batch --quiet --passphrase '' --quick-generate-key "Test <test@example.com>" rsa3072 sign 1d
REPOSITORY_KEY=$(gpg --armor --export-secret-keys)
APK_KEY=$(openssl genrsa 2048 2>/dev/null)
gpgconf --kill gpg-agent
unset GNUPGHOME
export REPOSITORY_KEY APK_KEY
sh deploy/site/build.sh "$1" "$work/site"

url=http://127.0.0.1:8099
python3 -m http.server 8099 --bind 127.0.0.1 --directory "$work/site" >"$work/log" 2>&1 &
server=$!

try() {
    image=$1
    prepare=$2
    check=$3
    echo "== $image"
    docker run --rm --network host -e RAKITRA_WAF_URL="$url" "$image" sh -euc "
        $prepare
        curl -fsSL $url/install.sh | sh
        rakitra-waf --version
        rakitra-waf config check
        $check" >"$work/run" 2>&1 || {
        cat "$work/run"
        echo "FAIL: $image" >&2
        exit 1
    }
    tail -n 12 "$work/run"
}

debian="apt-get update -qq; apt-get install -y -qq curl ca-certificates"
try debian:bookworm-slim "$debian" "apt-cache policy rakitra-waf | grep -q '$url'"
try ubuntu:24.04 "$debian" "apt-cache policy rakitra-waf | grep -q '$url'"
try fedora:latest : "rpm -q rakitra-waf"
# An old glibc, so the static program.
try almalinux:9 : "[ -e /usr/lib/systemd/system/rakitra-waf.service ]"
# The second run has to work too. Then the service has to start with OpenRC on ports 80 and 443.
try alpine:3.23 "apk add --quiet curl openrc" "
    curl -fsSL $url/install.sh | sh
    mkdir -p /run/openrc && touch /run/openrc/softlevel
    sed -i 's/0.0.0.0:80\"/127.0.0.1:80\"/; s/0.0.0.0:443\"/127.0.0.1:443\"/' /etc/rakitra-waf/rakitra-waf.yaml
    rc-service rakitra-waf start
    i=0
    until rakitra-waf status; do
        i=\$((i + 1))
        [ \$i -lt 50 ] || { cat /var/log/rakitra-waf/rakitra-waf.log; exit 1; }
        sleep 0.2
    done
    pidof rakitra-waf
    for pid in \$(pidof rakitra-waf); do
        [ \"\$(stat -c %U /proc/\$pid)\" = rakitra-waf ]
    done
    apk del rakitra-waf
    [ ! -e /usr/bin/rakitra-waf ] && [ -e /etc/rakitra-waf/rakitra-waf.yaml ]"
echo "PASSED"
