#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# Usage: check-branch.sh <branch> [<base branch of the pull request>]
# Checks the branch name and where it may be merged. See CONTRIBUTING.md.
set -eu

branch=$1
base=${2:-}

case "$branch" in
    # Dependabot chooses the names of its branches itself.
    feature/* | bugfix/* | dependabot/*) allowed="develop" ;;
    release/* | hotfix/*) allowed="main" ;;
    # Brings a release or hotfix back.
    main) allowed="develop" ;;
    *)
        echo "Branch '$branch' is not allowed. Use feature/, bugfix/, release/, or hotfix/." >&2
        exit 1
        ;;
esac

case "$branch" in
main | dependabot/*) ;;
*)
    printf '%s\n' "$branch" | grep -Eq '^(feature|bugfix|release|hotfix)/[a-z0-9][a-z0-9.-]*$' || {
        echo "Branch '$branch': use lowercase letters, digits, dots, and hyphens after the slash." >&2
        exit 1
    }
    ;;
esac

if [ -n "$base" ] && [ "$base" != "$allowed" ]; then
    echo "A pull request from '$branch' must target '$allowed', not '$base'." >&2
    exit 1
fi
