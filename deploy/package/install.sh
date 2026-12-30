#!/bin/sh
# Installs Rakitra WAF from the offline package without downloading anything. Needs systemd
# to run it as a service.
#   sudo ./install.sh           install or upgrade
#   sudo ./install.sh remove    remove the program, keep configuration and data
#   sudo ./install.sh purge     remove everything
set -eu
cd "$(dirname "$0")"

[ "$(id -u)" = 0 ] || {
    echo "Run as root: sudo ./install.sh" >&2
    exit 1
}

case "${1:-install}" in
    install)
        old=""
        if [ -x /usr/bin/rakitra-waf ]; then old=yes; fi
        install -D -m 755 rakitra-waf /usr/bin/rakitra-waf
        install -D -m 644 rakitra-waf.service /usr/lib/systemd/system/rakitra-waf.service
        install -D -m 644 sysusers.conf /usr/lib/sysusers.d/rakitra-waf.conf
        install -D -m 644 rakitra-waf.yaml /usr/share/rakitra-waf/rakitra-waf.yaml
        install -D -m 644 example.yaml /usr/share/doc/rakitra-waf/example.yaml
        install -D -m 644 LICENSE /usr/share/doc/rakitra-waf/copyright
        install -m 644 THIRD-PARTY-LICENSES.txt /usr/share/doc/rakitra-waf/
        sh ./postinst configure "$old"
        ;;
    remove | purge)
        sh ./prerm remove
        rm -f /usr/bin/rakitra-waf /usr/lib/systemd/system/rakitra-waf.service \
            /usr/lib/sysusers.d/rakitra-waf.conf
        rm -rf /usr/share/rakitra-waf /usr/share/doc/rakitra-waf
        sh ./postrm "$1"
        ;;
    *)
        echo "Usage: ./install.sh [install|remove|purge]" >&2
        exit 2
        ;;
esac
