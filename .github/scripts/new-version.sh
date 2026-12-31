#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# Usage: new-version.sh
# Prints "new=true" when CI has to build the packages, or else "new=false". See ci.yml.
set -eu
cd "$(dirname "$0")/../.."

case "${GITHUB_EVENT_NAME:-}:${GITHUB_REF:-}" in
    workflow_dispatch:* | push:refs/tags/*) echo "new=true"; exit 0 ;;
    # The pull request had the same files, and the workflow "release" builds them again.
    push:*) echo "new=false"; exit 0 ;;
esac

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
[ -n "$version" ] || { echo "::error::Cargo.toml has no version" >&2; exit 1; }
# Without --exit-code, only a real problem such as no network is an error.
found=$(git ls-remote --tags origin "refs/tags/v$version")
if [ -n "$found" ]; then echo "new=false"; else echo "new=true"; fi
