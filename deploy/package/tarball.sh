#!/bin/sh
# Builds the offline package from the static program. Called by deploy/docker/Dockerfile.
#   sh deploy/package/tarball.sh <output folder> <web panel SBOM>
set -eu

out=$1
version="$(cargo pkgid --package rakitra-waf | sed 's/.*[#@]//')"
name="rakitra-waf-$version-linux-$(uname -m)-musl"
dir="/tmp/$name"

install -d "$dir" "$out"
cp target/release/rakitra-waf LICENSE "$dir/"
# Licenses of the libraries and fonts inside of the program. Made by licenses.sh.
cp target/THIRD-PARTY-LICENSES.txt "$dir/"
cp deploy/systemd/rakitra-waf.service "$dir/"
cp deploy/systemd/rakitra-waf.sysusers.conf "$dir/sysusers.conf"
cp deploy/package/rakitra-waf.yaml deploy/package/install.sh "$dir/"
cp deploy/package/postinst deploy/package/prerm deploy/package/postrm "$dir/"
cp examples/rakitra-waf.yaml "$dir/example.yaml"

# Component list (CycloneDX SBOM): the program, then the web panel built into it.
cargo cyclonedx --format json --manifest-path crates/rakitra-waf/Cargo.toml
cp crates/rakitra-waf/rakitra-waf.cdx.json "$out/$name.cdx.json"
cp "$2" "$out/$name.web.cdx.json"
cp "$out/$name.cdx.json" "$out/$name.web.cdx.json" "$dir/"

tar -C /tmp -czf "$out/$name.tar.gz" "$name"
cd "$out"
sha256sum -- *.tar.gz *.json >SHA256SUMS
