#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# Signs a release with cosign, and checks the signatures the way a user would.
#   sh .github/scripts/sign.sh image <image> <version>   joins <version>-amd64 and <version>-arm64
#   sh .github/scripts/sign.sh files <folder>            makes SHA256SUMS and its signature there
# Only works in GitHub Actions, in a job with "id-token: write". The workflow "release" uses it, and
# CI when it is started by hand, so that signing is tried before there is a release.
set -eu

issuer=https://token.actions.githubusercontent.com
identity=https://github.com/$GITHUB_WORKFLOW_REF

case "$1" in
image)
    docker buildx imagetools create --tag "$2:$3" "$2:$3-amd64" "$2:$3-arm64"
    digest=$(docker buildx imagetools inspect "$2:$3" --format '{{.Manifest.Digest}}')
    cosign sign --yes "$2@$digest"
    cosign verify "$2:$3" --certificate-oidc-issuer "$issuer" --certificate-identity "$identity" \
        >/dev/null
    # Someone else's signature must not be enough.
    if cosign verify "$2:$3" --certificate-oidc-issuer "$issuer" \
        --certificate-identity https://github.com/someone/else >/dev/null 2>&1; then
        echo "::error::The image was accepted with a wrong signer"
        exit 1
    fi
    ;;
files)
    cd "$2"
    rm -f SHA256SUMS SHA256SUMS.sigstore.json
    sums=$(sha256sum -- *)
    printf '%s\n' "$sums" >SHA256SUMS
    cosign sign-blob --yes --bundle SHA256SUMS.sigstore.json SHA256SUMS
    check() {
        cosign verify-blob --bundle SHA256SUMS.sigstore.json --certificate-oidc-issuer "$issuer" \
            --certificate-identity "$identity" "$1"
    }
    check SHA256SUMS
    sha256sum --check --quiet SHA256SUMS
    # A changed list must not be accepted.
    changed=$(mktemp)
    { cat SHA256SUMS && echo changed; } >"$changed"
    if check "$changed" 2>/dev/null; then
        echo "::error::A changed list was accepted"
        exit 1
    fi
    rm -f "$changed"
    ;;
*)
    echo "Use: sign.sh image <image> <version> | sign.sh files <folder>" >&2
    exit 2
    ;;
esac
echo "Signed and checked: $1, by $identity"
