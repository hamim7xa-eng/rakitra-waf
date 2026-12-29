# Releasing

[Rakitra WAF documentation](../README.md) › [Development](README.md)

For maintainers. A branch `release/X.Y.Z` is merged into `main`, and the tag `vX.Y.Z` on `main` starts the workflow that builds the packages. The [branch rules](../../CONTRIBUTING.md#branches) explain why.

> [!NOTE]
> There has been no release yet, and there is no official release key. The steps below are written and have not been run from start to end.

## Make the release key once

Servers only install updates that are signed with this key.

```sh
cargo xtask release-key ~/rakitra-release-key
```

| File | What to do with it |
|---|---|
| `release.key` | The private key. Keep it off the servers and out of the repository, with a copy in a safe place. Whoever has it can sign updates |
| `release.pub` | The public key. In the settings of the GitHub repository, add an Actions variable named `RAKITRA_WAF_RELEASE_KEY` with its contents |

The public key is built into the program. A program that was built without it cannot check updates.

## Make a release

This example releases version 0.2.0.

1. Make a branch from `develop`:

   ```sh
   git switch -c release/0.2.0 develop
   ```

2. Set `version = "0.2.0"` in `Cargo.toml`. In `CHANGELOG.md`, move the lines under `Unreleased` to a heading for the new version, such as `## [0.2.0] - 2027-01-31`. This text becomes the release notes. See them first with `sh .github/scripts/release-notes.sh 0.2.0`.
3. Check that the features are ready for it:

   ```sh
   cargo xtask release-check --as-version 0.2.0
   ```

   Version 1.0.0 is refused as long as any item in `xtask/features.toml` is unfinished.
4. Open a pull request into `main`. Merge it when every check has passed.
5. Put the tag on the merge commit:

   ```sh
   git switch main && git pull
   git tag -a v0.2.0 -m "v0.2.0"
   git push origin v0.2.0
   ```

6. Open a pull request from `main` into `develop`, so both have the same version.
7. The workflow `release` now builds the packages for Intel, AMD, and ARM, signs their checksums, and makes a draft release on GitHub with the notes of this version. A version such as `0.2.0-rc.1` is marked as a pre-release. Look at it, then publish it.

The workflow stops when the tag is not on `main`, differs from the version in `Cargo.toml`, when `CHANGELOG.md` has no text for the version, or when the variable with the release key is missing.

For an urgent fix, do the same with a branch `hotfix/0.2.1` that starts from `main`.

## Make a signed update package

This is for servers that are already installed and use [`rakitra-waf update`](../tutorial/cli/updates.md).

1. Build the program with the public key inside:

   ```sh
   RAKITRA_WAF_RELEASE_KEY="$(cat ~/rakitra-release-key/release.pub)" \
     cargo build --release -p rakitra-waf
   ```

2. Make the package:

   ```sh
   cargo xtask package target/release/rakitra-waf --version 0.2.0 --target linux-x86_64 \
     --notes NOTES.md --key ~/rakitra-release-key/release.key --out releases/
   ```

3. Put the contents of `releases/` on a web server, and give its address to the servers as [`update.url`](../configuration/server.md#update).

| Option | Meaning |
|---|---|
| `--version` | Has to be the version of the program that you package |
| `--target` | The system it is for: `linux-x86_64` or `linux-aarch64`. For the static program from the offline package, add `-musl`, such as `linux-x86_64-musl` |
| `--notes` | A file with the release notes, which people see before they install. Optional |
| `--key` | The private key |
| `--out` | The folder for the result |

## Check a download

People who download a release can check that it was made by the workflow of this repository and was not changed. They need [cosign](https://docs.sigstore.dev/) and the files `SHA256SUMS` and `SHA256SUMS.sigstore.json` from the release:

```sh
cosign verify-blob --bundle SHA256SUMS.sigstore.json \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com \
  --certificate-identity-regexp '^https://github.com/rakitra-apps/rakitra-waf/\.github/workflows/release\.yml@refs/tags/v' \
  SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
```

The first command checks who signed the list. The second compares your files with it.

---

Previous: [Web panel](web-panel.md) · Next: [Troubleshooting](../troubleshooting.md)
