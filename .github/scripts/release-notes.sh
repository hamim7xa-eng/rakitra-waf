#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# Usage: release-notes.sh <version>
# Prints the part of CHANGELOG.md about one version, and how to check the downloads.
set -eu
cd "$(dirname "$0")/../.."

version=$1
repository=https://github.com/rakitra-apps/rakitra-waf

# From the heading of this version to the next one. Links to files have to work outside the
# repository too.
notes=$(awk -v version="$version" '
    /^## / { found = index($0, "## [" version "]") == 1; next }
    found
' CHANGELOG.md | sed -E "s#\]\(([^):]+)\)#](${repository}/blob/v${version}/\1)#g")

printf '%s\n' "$notes" | grep -q '[^[:space:]]' || {
    echo "CHANGELOG.md has no text under '## [$version]'." >&2
    exit 1
}

cat <<EOF
$notes

## Install or upgrade

See [Installation]($repository/blob/v$version/docs/installation/README.md) and [Upgrade]($repository/blob/v$version/docs/installation/upgrade-and-uninstall.md).

## Check the download

\`SHA256SUMS\` is signed with cosign. [How to check it]($repository/blob/v$version/docs/development/releasing.md#check-a-download).
EOF
