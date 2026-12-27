# Releasing

Releases follow the [gitflow rules](../CONTRIBUTING.md#branches): a `release/X.Y.Z` branch is merged into `main`, and the tag `vX.Y.Z` on `main` starts the release workflow.

## Once: create the release key

```sh
cargo xtask release-key ~/rakitra-release-key
```

Keep `release.key` off the server and out of the repository. In the GitHub repository settings, add an Actions variable named `RAKITRA_WAF_RELEASE_KEY` with the contents of `release.pub`.

## Each release

1. Branch from `develop`: `git switch -c release/X.Y.Z develop`.
2. Set `version` in `Cargo.toml` and move the `Unreleased` entries in `CHANGELOG.md` under the new version.
3. Run `cargo xtask release-check --as-version X.Y.Z`. Version 1.0.0 is refused while any item in `xtask/features.toml` is unfinished.
4. Open a pull request into `main` and merge it once every check passes.
5. Tag the merge commit on `main` and push the tag:

   ```sh
   git switch main && git pull
   git tag -a vX.Y.Z -m "vX.Y.Z"
   git push origin vX.Y.Z
   ```

6. Open a pull request from `main` into `develop` so both branches agree.
7. The `release` workflow builds the packages, signs the checksums with cosign, and creates a draft release. Check it, then publish it.

## Signed update packages

To offer updates to servers that are already installed:

```sh
RAKITRA_WAF_RELEASE_KEY="$(cat ~/rakitra-release-key/release.pub)" cargo build --release -p rakitra-waf
cargo xtask package target/release/rakitra-waf --version X.Y.Z --target linux-x86_64 \
  --notes NOTES.md --key ~/rakitra-release-key/release.key --out releases/
```

`--version` must match the version of the program being packaged. For the static program from the offline package, end `--target` with `-musl`, such as `linux-x86_64-musl`. Put the contents of `releases/` on a web server and set its address in `update.url`.

## Verifying a download

```sh
cosign verify-blob --bundle SHA256SUMS.sigstore.json \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com \
  --certificate-identity-regexp '^https://github.com/rakitra-apps/rakitra-waf/\.github/workflows/release\.yml@refs/tags/v' \
  SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
```
