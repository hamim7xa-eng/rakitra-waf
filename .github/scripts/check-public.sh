#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# Usage: check-public.sh PACKAGE TAG, such as: check-public.sh rakitra-apps/rakitra-waf 1.2.0
# Fails when people cannot download this package from ghcr.io without signing in. GitHub has no API
# to make a package public, so a person has to do it.
set -u

package=$1
tag=$2
types="application/vnd.oci.image.index.v1+json, application/vnd.oci.image.manifest.v1+json"
types="$types, application/vnd.docker.distribution.manifest.list.v2+json"

try=1
while :; do
    # On purpose without an account, like a visitor. GitHub gives no token for a private package.
    token=$(curl -sS --max-time 20 "https://ghcr.io/token?service=ghcr.io&scope=repository:$package:pull" |
        sed -n 's/.*"token":"\([^"]*\)".*/\1/p')
    status=$(curl -sS --max-time 20 -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $token" \
        -H "Accept: $types" "https://ghcr.io/v2/$package/manifests/$tag")
    if [ "$status" = 200 ]; then
        echo "ghcr.io/$package:$tag is public"
        exit 0
    fi
    [ "$try" -lt "${CHECK_PUBLIC_TRIES:-5}" ] || break
    try=$((try + 1))
    sleep 10
done

owner=${package%%/*}
name=$(printf '%s' "${package#*/}" | sed 's|/|%2F|g')
echo "::error::ghcr.io/$package:$tag cannot be downloaded without signing in (status $status)." \
    "Make it public under Change visibility, then run the failed jobs again:" \
    "https://github.com/orgs/$owner/packages/container/$name/settings"
exit 1
