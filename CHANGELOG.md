# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/), and versions follow [SemVer](https://semver.org/).

## [Unreleased]

### Added

- Standard mode: a controller that sends the configuration to nodes over gRPC with mTLS (`cluster`), and PostgreSQL instead of SQLite (`storage.postgres_file`). Nodes keep serving when the controller or database is down.
- Shared rate limits through Redis or Valkey (`shared_limits`).
- WebAssembly rule plugins with memory and instruction limits (`plugins`).
- Rule suggestions from a local model or the Claude API (`ai`, off by default), tried by replay and subject to approval. The `suggest` command and a panel page.
- TCP observation with eBPF on Linux (`ebpf`). The installed service needs `CAP_BPF` and `CAP_PERFMON` for it, and keeps running without it when they are missing.
- A Helm chart (gateway and sidecar) and an Ingress and Gateway API controller (`kubernetes`). A stopped pod keeps serving while the cluster removes it (Kubernetes 1.30 or newer).
- `tests/load.sh`, `tests/k8s/e2e.sh`, and `tests/k8s/external.sh` to measure delay and try Kubernetes.
- The `cluster` command and a Cluster page in the panel.
- OWASP CRS and ModSecurity rules through `rule_sets`, with paranoia level, score threshold, and a report of unsupported lines. An exception can target a single rule number, such as `crs:942100`.
- GraphQL query limits, gRPC and WebSocket message inspection, and rejection of gRPC methods that are not in the descriptor.
- API schema learning from successful requests, approval, and OpenAPI validation.
- Signed virtual patch packages and threat address feeds through `feeds`. A patch never installs itself.
- The `rule-set`, `feed`, and `schema` commands, with screens in the web panel and TUI.
- HTTP proxy per domain.
- Inspection of path, query, headers, cookies, and body (form, JSON, XML, multipart, gzip), with layered decoding and limits on size, depth, memory, and time.
- Detection of SQL and NoSQL injection, XSS, command execution, SSRF, XXE, LDAP, XPath, CRLF, webshells, and dangerous uploads.
- Custom rules and virtual patches with `when`, and a different mode per endpoint.
- Allow and deny lists for IPs, CIDRs, countries, and ASNs. You provide the GeoIP database.
- Response inspection for credentials, stack traces, and database errors.
- Inspection of values inside values, such as JSON or Base64 inside parameters and path segments, up to three layers.
- `cargo xtask dataset` and `bench`, plus `tests/measure.sh`, to measure detection and inspection time.
- Path traversal rules, block and detect modes, and a score with a threshold per application.
- Requests are rejected when the inspection engine fails (fail closed), configurable per application.
- HTTPS with your own certificate or automatic ones through ACME, HTTP/2, minimum TLS version, redirect from HTTP, and HSTS.
- Rejection of requests with an ambiguous length (request smuggling).
- Weights, least connections, IP hash, backup upstreams, health checks, and periodic DNS refresh.
- HTTPS and HTTP/2 to upstreams, with certificate verification.
- Client IP from trusted proxies. Forwarding headers sent by clients are removed.
- WebSocket forwarding, which can be turned off per application.
- `rakitra-waf reload` applies the configuration without dropping connections, and `rakitra-waf app list` shows upstream and certificate state.
- Access log with secret values masked.
- HTML and JSON block pages with an ID.
- The `rakitra-waf run`, `status`, `config check`, and `completions` commands.
- SQLite storage for events, recorded requests, exceptions, and configuration history, with size and retention limits. Secrets are masked before they are stored.
- `rakitra-waf replay` tries a configuration on recorded requests without sending them to the application.
- `rakitra-waf config apply`, `history`, `show`, `diff`, and `rollback`. Changes that loosen protection need approval.
- `rakitra-waf events` to search, follow, and explain blocked requests.
- `rakitra-waf false-positive` and `exception`. Every exception has a scope, owner, reason, and expiry.
- `rakitra-waf readiness` suggests rules that are ready to block, and `rakitra-waf doctor` looks for ways around the protection.
- Accounts with passwords (Argon2id), required MFA, backup codes, and the `viewer`, `operator`, and `admin` roles. There is no default password: the first administrator is created with `rakitra-waf init`.
- API tokens with limited rights, applications, and lifetime.
- An audit log that cannot be changed through the panel, CLI, or API, with `storage.audit_days` retention.
- The `rakitra-waf init`, `user`, `token`, and `audit` commands.
- Add, change, duplicate, and delete applications from the panel or with `rakitra-waf app`. Comments in the configuration file are kept.
- Operators can change an application's mode. Protection can only be turned off temporarily, with a reason, and turns back on by itself.
- Rules and virtual patches can be added, tried on a made-up request, changed, and deleted from the panel or with `rakitra-waf rule`. A rule can have a `note` and a last valid day (`expires`).
- IP, country, and ASN lists can be changed from the panel or with `rakitra-waf access`, with a reason, expiry, CSV import, and an impact estimate. GeoIP databases can be uploaded.
- An add-application wizard with an upstream connection test and WordPress, Laravel, API, and general site profiles. In the CLI: `app probe`, `app add --profile`, and `app check`.
- Application check: verifies DNS, then opens the application through the proxy once with a harmless sample attack.
- Certificates can be uploaded from the panel and CLI, and ACME can be turned on without editing the file.
- A block page per application: title, message, contact, logo, HTTP status, and your own HTML and JSON, with a preview in the panel.
- A replay screen in the panel, with progress, cancel, sample requests, and a button to turn the rule on.
- A home page with the state of every application, request and block counts, latency, things to do, and top attacks.
- Statistics per application from 1 hour to 90 days, with categories, countries, IPs, paths, and rule performance. They can be followed every second and downloaded as CSV or JSON. In the CLI: `rakitra-waf stats`.
- Events can be searched by attack category.
- Deleting an application also deletes the rules that exist only for it.
- A web panel with sign-in: applications, rules, IP lists, events, false positives, exceptions, readiness, doctor, configuration, users, tokens, and audit log. Light, dark, and follow-system themes.
- The `rakitra-waf tui` terminal interface: home, applications and wizard, live events, false positives, exceptions, rules, IP and region lists, replay, statistics, doctor, configuration, accounts, and audit log. Works on an 80x24 terminal and supports `NO_COLOR`.
- Remote access over TLS (`admin.remote`) for the panel, CLI, and TUI, closed by default. It can be limited by address. The certificate comes from a file, reread when renewed, or is made by the server and identified by a fingerprint.
- `rakitra-waf login` and `logout`, and `--server` on every command. Programs use a token.
- Prometheus metrics on their own address (`metrics`), with a token if needed: requests, blocks, matched rules, latency, upstreams, and certificates. Also through `rakitra-waf metrics show`.
- Notifications to Telegram, Discord, and webhooks for block spikes, upstreams going down, certificates, and, if asked, every block, with a pause between messages. Recent notices also appear under the bell in the panel.
- Events and audit log to a SIEM over syslog (RFC 5424) with TLS, TCP, or UDP, as JSON or CEF. They queue in memory while the syslog server is down.
- Retention of events, recordings, and the audit log, sampling, disk limit, and extra masked names can be set from the panel, CLI, TUI, and API. Lowering a limit shows how much data will be deleted and needs approval.
- Export of all matching events and audit entries as JSON Lines, streamed from the server and recorded in the audit log.
- Encrypted backups (AES-256-GCM, key from a passphrase) of the configuration, database, and key files, made from the panel, CLI, TUI, or API, also on a daily or weekly schedule.
- A restore is checked first and applied when the service restarts. Existing files are moved aside, not deleted. `rakitra-waf restore` restores a backup file while the service is stopped, for example on a new server.
- The web panel uses the official Rakitra WAF logo and favicon for light and dark themes.
- Signed updates (ECDSA P-256) from a release source or an uploaded package, through the panel, CLI, TUI, and API. `root` installs them when the service restarts, after checking the signature again, and the previous program can be restored with `rakitra-waf update rollback`.
- A database from an older version is copied to `<database>.before-schema-N` before it is changed.
- `.deb` and `.rpm` packages with a systemd service, built with the `packages` target in `deploy/docker/Dockerfile`.
- In the TUI: a custom date range and JSON export in statistics, a block page preview written to an HTML file, and application duplication.
- `doctor` and `config check` warn when no attack detector is on, and the configuration shipped in the packages now includes the detectors.
- An offline package with a static (musl) program, `install.sh`, and a CycloneDX SBOM.
- A release workflow that signs files with `cosign`.
- Request limits per application (`rate_limits`) by IP or header, with a `detect` mode for simulation.
- Brute force protection for logins (`login_protection`): a temporary lock per IP and username after too many failures. Locked entries can be listed and unlocked.
- Proof of work challenge, with CAPTCHA (Turnstile, hCaptcha, reCAPTCHA) as an option.
- Behavior detection (scanning and error spikes), a waiting room, and anti-replay.
- An access gate in front of applications: shared password, OIDC, or LDAP.
- Dynamic protection for HTML and JavaScript, off by default.
- Limits, Bot, and Access tabs in the panel and TUI, and `app locks` and `app unlock` in the CLI.
- Release gate: version 1.0.0 is refused while any business requirement item is unfinished.
- Rust 1.100 as the minimum version.

### Fixed

- Attacks disguised with long numeric HTML entities (`&#000000060;`) are now recognized.
- CRS rules inspect multipart bodies with `\n` line endings, entities, CDATA, and XML attributes, load three rules that were rejected before, and count repeated parameters.
- GraphQL: cyclic fragments and queries in the URL of a POST request no longer get through.
- The OIDC email list accepts only addresses with `email_verified` set to true. Providers that do not send it (such as Azure AD) cannot be used with an email list.
- Kubernetes controller: a newer object can no longer take over a host, and cross-namespace routes work only when the listener allows them.
- The Helm chart includes the built-in detection rules.
- Nodes delete rule files that the controller no longer sends.
- Statistics work on PostgreSQL.
- GraphQL page sizes sent in variables count toward the complexity limit.
- Cluster and AI suggestion screens in the TUI (Server menu).
