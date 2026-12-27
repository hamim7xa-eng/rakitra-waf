# Rakitra WAF

[![CI](https://github.com/rakitra-apps/rakitra-waf/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/rakitra-apps/rakitra-waf/actions/workflows/ci.yml)
[![License: AGPL-3.0](https://img.shields.io/badge/license-AGPL--3.0--only-blue.svg)](LICENSE)

A self-hosted web application firewall written in Rust. The goal is a WAF you are not afraid to switch to block mode: you can see why each request was flagged, try a change on recorded traffic first, and undo it if needed.

> **Status: pre-alpha (0.1.0-alpha.0). Do not use it to protect a production application yet.** The features work in tests on a developer machine, but they have not been verified on real servers. [docs/PROGRESS.md](docs/PROGRESS.md) shows what has been measured and what has not.

## Features

- **Reverse proxy** for HTTP/1.1, HTTP/2, WebSocket, and gRPC, with automatic TLS (Let's Encrypt), load balancing, health checks, and reload without restart.
- **Attack detection** in paths, queries, headers, cookies, bodies, and uploads: SQL and NoSQL injection, XSS, command execution, path traversal, SSRF, XXE, webshells, and more. OWASP CRS and ModSecurity rules can be imported.
- **Safe rollout**: detect mode, replay against recorded traffic, narrow exceptions with an expiry, a false positive inbox, configuration history, and rollback.
- **Bot and abuse control**: rate limits, login brute force protection, proof-of-work challenge, CAPTCHA, waiting room, and sign-in in front of an application.
- **Operations**: web panel, CLI, and terminal interface; accounts with required MFA and roles; audit log; Prometheus metrics; notifications; syslog; encrypted backups; signed updates.

## Quick start

Build the packages with Docker and install one on your server:

```sh
git clone https://github.com/rakitra-apps/rakitra-waf.git
cd rakitra-waf
docker build -f deploy/docker/Dockerfile --target packages --output dist .
```

```sh
sudo apt install ./rakitra-waf_*.deb
sudo systemctl enable --now rakitra-waf
sudo rakitra-waf init
sudo rakitra-waf app add shop --domain shop.example.com --upstream 127.0.0.1:3000
```

The application starts in detect mode: attacks are recorded but not blocked. The [user guide](docs/USER-GUIDE.md) walks through the rest, including HTTPS, switching to block mode, offline installs, Docker Compose, and Kubernetes.

## Run from source

You need Rust (the version is set in `rust-toolchain.toml`), a C compiler, Perl, `cmake`, Node.js 24, and pnpm.

```sh
cd web && pnpm install && pnpm build && cd ..
cargo build --release

mkdir -p dev-run
sed -e 's|/run/rakitra-waf|dev-run|' -e 's|/var/lib/rakitra-waf|dev-run|' examples/rakitra-waf.yaml > dev-run/rakitra-waf.yaml
target/release/rakitra-waf run --config dev-run/rakitra-waf.yaml
```

In a second terminal:

```sh
export RAKITRA_WAF_SOCKET=dev-run/admin.sock
target/release/rakitra-waf status
curl -i -H 'Host: shop.example.com' 'http://127.0.0.1:8080/download?file=../../etc/passwd'
```

The `curl` request is answered with 403 and a block ID. Normal requests are forwarded to `127.0.0.1:3000`.

## Documentation

| Document | What is in it |
|---|---|
| [User guide](docs/USER-GUIDE.md) | Installation and every feature, step by step |
| [Example configuration](examples/rakitra-waf.yaml) | Every setting, with comments |
| [Architecture](docs/ARCHITECTURE.md) | How the code works and its known limits |
| [Business requirements](docs/BUSINESS-REQUIREMENTS.md) and [wireframes](docs/WIREFRAMES.md) | What is being built and how it looks |
| [Progress](docs/PROGRESS.md) and [feature status](xtask/features.toml) | What is done and what is left |
| [Releasing](docs/RELEASING.md) | Release keys, packages, and verification |
| [Changelog](CHANGELOG.md) | Changes by version |

## Development

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo xtask release-check
cd web && pnpm check && pnpm test && pnpm build
```

The ACME test needs Pebble, see `tests/integration/acme.rs`.

The repository is organized as follows:

```
crates/    Rust workspace: proxy, engine, detectors, control plane, CLI, TUI
web/       Web panel (Svelte)
deploy/    Docker, Helm, systemd, and packaging
docs/      Documentation
examples/  Example configuration and plugin
tests/     Integration tests
xtask/     Project tasks: release checks, packaging, measurements
```

## Contributing

Work follows gitflow: branch from `develop`, use Conventional Commits, sign off every commit, and open a pull request. Read [CONTRIBUTING.md](CONTRIBUTING.md) before you start.

## Security

Do not report security problems in public issues. See [SECURITY.md](SECURITY.md).

## License

[AGPL-3.0-only](LICENSE). If you modify Rakitra WAF and let people use it over a network, you must offer them the source code.
