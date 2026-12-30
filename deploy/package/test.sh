#!/bin/sh
# Installs a package in a clean container, runs it, and removes it.
#   docker run --rm -v "$PWD/dist:/dist:ro" -v "$PWD/deploy/package:/test:ro" debian:bookworm-slim sh /test/test.sh
set -eu

fail() {
    echo "FAIL: $1" >&2
    exit 1
}

# `sh test.sh offline` installs the offline package and uses no network if curl is present.
kind=${1:-package}
if [ "$kind" = offline ]; then
    command -v curl >/dev/null || { apt-get update -qq && apt-get install -y -qq curl >/dev/null; }
    tar -xzf /dist/*.tar.gz -C /tmp
    /tmp/rakitra-waf-*/install.sh
elif command -v apt-get >/dev/null; then
    apt-get update -qq
    apt-get install -y -qq curl /dist/*.deb >/dev/null
else
    # util-linux for su, which the Fedora base image lacks.
    dnf install -y -q util-linux curl /dist/*.rpm
fi

getent passwd rakitra-waf >/dev/null || fail "user was not created"
config=/etc/rakitra-waf/rakitra-waf.yaml
[ "$(stat -c '%U %a' $config)" = "rakitra-waf 640" ] || fail "configuration owner: $(stat -c '%U %a' $config)"
rakitra-waf config check
# Asks the package, because the Debian image leaves out documentation when it installs.
if [ "$kind" != offline ]; then
    if command -v dpkg-query >/dev/null; then dpkg-query -L rakitra-waf; else rpm -ql rakitra-waf; fi |
        grep -q /THIRD-PARTY-LICENSES.txt || fail "the licenses of the libraries are missing"
fi

# As the service user, on high ports because there are no systemd capabilities.
sed -i 's/0.0.0.0:80"/127.0.0.1:8080"/; s/0.0.0.0:443"/127.0.0.1:8443"/' $config
install -d -o rakitra-waf -g rakitra-waf -m 0750 /run/rakitra-waf /var/lib/rakitra-waf
su -s /bin/sh rakitra-waf -c 'rakitra-waf run >/tmp/log 2>&1 &'
i=0
until rakitra-waf status >/dev/null 2>&1; do
    i=$((i + 1))
    [ $i -lt 50 ] || { cat /tmp/log; fail "it does not start"; }
    sleep 0.2
done
rakitra-waf status
rakitra-waf init --web --json >/dev/null || fail "init"
rakitra-waf update status

# A new application must really be protected with the default configuration.
rakitra-waf app add demo --domain demo.example.com --upstream 127.0.0.1:3000 --profile general --yes >/dev/null
rakitra-waf app mode demo block --yes >/dev/null
for query in 'file=../../etc/passwd' 'q=1%27%20OR%20%271%27%3D%271' 'q=%3Cscript%3Ealert(1)%3C/script%3E'; do
    code=$(curl -s -o /dev/null -w '%{http_code}' -H 'Host: demo.example.com' "http://127.0.0.1:8080/?$query")
    [ "$code" = 403 ] || fail "attack was not blocked ($code): $query"
done

if [ "$kind" = offline ]; then
    /tmp/rakitra-waf-*/install.sh remove
    [ -e $config ] || fail "remove deleted the configuration"
    /tmp/rakitra-waf-*/install.sh purge
    [ ! -e /etc/rakitra-waf ] && [ ! -e /var/lib/rakitra-waf ] || fail "purge left data behind"
elif command -v apt-get >/dev/null; then
    apt-get remove -y -qq rakitra-waf >/dev/null
    [ -e $config ] || fail "remove deleted the configuration"
    apt-get purge -y -qq rakitra-waf >/dev/null
    [ ! -e /etc/rakitra-waf ] && [ ! -e /var/lib/rakitra-waf ] || fail "purge left data behind"
else
    dnf remove -y -q rakitra-waf
    [ -e $config ] || fail "remove deleted the configuration"
fi
[ ! -e /usr/bin/rakitra-waf ] || fail "the program is still there"
echo "PASSED"
