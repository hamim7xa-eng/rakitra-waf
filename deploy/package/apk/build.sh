#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# Builds the Alpine package from the static program. Called by deploy/docker/Dockerfile.
#   sh deploy/package/apk/build.sh <output folder>
set -eu

out=$1
# Alpine writes 0.1.0-alpha.1 as 0.1.0_alpha1.
VERSION="$(cargo pkgid --package rakitra-waf | sed 's/.*[#@]//; s/-\([a-z]*\)\.*/_\1/')"
arch=$(uname -m)
case "$arch" in
    x86_64) ARCH=amd64 ;;
    aarch64) ARCH=arm64 ;;
    *) echo "No Alpine package for $arch" >&2; exit 1 ;;
esac
export VERSION ARCH
mkdir -p "$out"
nfpm package --config deploy/package/apk/nfpm.yaml --packager apk \
    --target "$out/rakitra-waf-$VERSION-r0.$arch.apk"
