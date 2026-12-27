# Rakitra WAF progress

As of December 28, 2026. Start here when picking the work back up.

Other documents: [business requirements](BUSINESS-REQUIREMENTS.md) (what is being built), [wireframes](WIREFRAMES.md) (how it looks), [architecture](ARCHITECTURE.md) (how the code works), [user guide](USER-GUIDE.md) (how to use it), [feature status](../xtask/features.toml), and the [changelog](../CHANGELOG.md).

## In short

Rakitra WAF is a gatekeeper for websites: it inspects every visitor and turns away the ones that are attacking.

**The features work, but it is not ready for a real website,** because it has not been tested on real servers.

The whole project is now in English, and work follows [gitflow](../CONTRIBUTING.md).

## Next

1. Protect the `main` and `develop` branches on GitHub ([how](../CONTRIBUTING.md#repository-settings-for-maintainers)) and check that the first CI run passes.
2. Repeat the load test (`tests/load.sh`) on a real reference server (required by stage 4).
3. Measure the time from install to the first protected website (target under 15 minutes).
4. Run the Kubernetes test (`tests/k8s/e2e.sh`) on a production-like cluster, with a real load balancer and storage (stage 7).
5. Try HTTPS certificates from Let's Encrypt, and notifications to a real Telegram, Discord, Prometheus, and SIEM.
6. Review the status of every feature in `xtask/features.toml`. All are still `planned` or `in_progress`.
7. An outside security audit (stage 8).

## Where we are

"Done" means the stage's requirement has been shown by tests on a developer machine.

| Stage | Contents | State |
|---|---|---|
| 1 | Forwarding visitors to a website safely (HTTPS) | Done |
| 2 | Recognizing attacks | Done |
| 3 | Keeping ordinary visitors from being blocked | Done |
| 4 | Management screens and server installation | Not done: speed measured only in a limited container, not on a server |
| 5 | Holding back bots and repeated login attempts | Done |
| 6 | More kinds of applications and rules | Done |
| 7 | Running on many servers at once | Not done: Kubernetes tried only on a local `kind` cluster |
| 8 | Security audit, then the official release | Not started |

Last test run: 380 passed, 0 failed, 3 skipped (ACME needs Pebble, the scale test needs Redis or Valkey, eBPF needs `CAP_BPF`), plus 33 web tests (Linux, December 28, 2026). Tests cannot guarantee that there are no bugs.

## Measurements

| What | Result | Target |
|---|---|---|
| Attacks caught (BlazeHTTP) | 92.25% | at least 70% |
| Ordinary visitors wrongly blocked | 0.042% | below 0.1% |
| GoTestWAF | 82.59% blocked, every ordinary request passed | for comparison |
| OWASP CRS v4.28.0 rule tests | 4766 passed, 54 failed | recorded |
| Load of 1,000 requests per second (Mac) | all served, 42 MB of memory | memory below 256 MB |
| Added p99 delay at 1,000 requests per second (2 CPUs, see below) | GET 0.10 ms, HTTPS GET 0.05 ms, 10 KB JSON POST 0.53 ms; worst round 0.75 ms | below 5 ms |
| Memory in that test | 48 MB at most | below 256 MB |
| Kubernetes test (`kind`, 3 nodes, v1.37.0) | 24 of 24 checks, three runs in a row | all pass |
| Random input tests (15 minutes per target) | no crashes | longer in stage 8 |

Most failing CRS tests come from stricter XML body inspection, from our own SQL detector (not libinjection), and from tests that depend on the settings of the CRS test tool.

Attacks that still get through most often: email injection, some NoSQL and shell commands, Windows UNC paths, and XXE in UTF-7.

### Repeating the measurements

```bash
cargo run --release -p xtask -- dataset <BlazeHTTP testcases folder> --list
cargo run --release -p xtask -- bench
tests/measure.sh <BlazeHTTP testcases folder> <GoTestWAF folder>
tests/load.sh <image of rakitra-waf>         # delay and memory at 1,000 requests per second
tests/k8s/e2e.sh <image repository> <tag>    # on a test cluster, see the top of the file
cargo xtask crs-regression <CRS folder>      # the report goes to target/
cargo +nightly fuzz run body                 # also: decode, config, crs
```

- BlazeHTTP: commit `afc88a94d03db1cd52156c34c3c9c58053c9f658`. GoTestWAF: v0.5.11. The test sets are not kept in this repository because their licenses differ.
- What is measured is `examples/rakitra-waf.yaml` in `block` mode, through the proxy.
- Rules are tuned with only half of the samples (folders `00` to `7f`). The other half is for measuring.
- No rule may name a host, path, or value from a single sample.
- Reference server: 2 vCPU x86-64, 4 GB RAM, Ubuntu 24.04. Speed targets only count when measured there.
- The delay above was measured on a stand-in: an Ubuntu 24.04 container limited to 2 efficiency cores of an Intel Core Ultra 5 245K and 4 GB, with the program from the release image. The application and the load ran on other cores of the same machine, without a real network. Three rounds of 60 seconds for each kind of request, median shown.
- In one of the Kubernetes runs, every HTTPS request of the test failed while HTTP worked. It did not happen again in the five runs after it that reached those checks, and the cause is not known. The test now checks its copy of the certificate and prints why a request failed.

## Not built yet, or limited

- CRS response rules are not run. Compressed WebSocket messages are not supported.
- ClickHouse is not built. PostgreSQL is not part of the built-in backup.
- Redis without TLS. Only rate limits are shared between servers; login locks, tokens, and the queue are not.
- Learned API schemas (before approval) and AI suggestions are lost when the service restarts.
- The "how many IPs would be affected" simulation for rate limits does not exist yet.
- LDAP cannot search for accounts or restrict groups yet.
- There is no release key or official release source yet. The offline package, SBOM, and `cosign` signing are written but have not been run.
- The design team still needs to approve the `card`, `border`, and `muted-foreground` colors.

More limits are listed in the [architecture](ARCHITECTURE.md#known-limits).

## Install packages

Built for Intel/AMD and ARM servers. Both have been installed, run, and removed on Debian, Ubuntu, and Fedora on a developer machine. They have not been rebuilt since the translation to English.

## Decisions made

- **TLS uses OpenSSL** compiled into the program. Its API is stable, its license fits AGPL-3.0, and the result does not depend on the server's OpenSSL. The consequence is that OpenSSL security fixes must ship through Rakitra WAF releases. Building needs Perl, a C compiler, and `cmake`.
- **GeoIP:** users install their own `.mmdb` files.
- **Versions:** stages 1 to 7 use `0.1.0-alpha` to `0.7.0-alpha`, stage 8 uses `1.0.0-rc`. `1.0.0` is released only when `cargo xtask release-check --as-version 1.0.0` passes.
