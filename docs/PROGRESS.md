# Rakitra WAF progress

As of December 28, 2026. Start here when picking the work back up.

Other documents: [business requirements](BUSINESS-REQUIREMENTS.md) (what is being built), [wireframes](WIREFRAMES.md) (how it looks), [architecture](ARCHITECTURE.md) (how the code works), [user guide](USER-GUIDE.md) (how to use it), [feature status](../xtask/features.toml), and the [changelog](../CHANGELOG.md).

## In short

Rakitra WAF is a gatekeeper for websites: it inspects every visitor and turns away the ones that are attacking.

**The features work, but it is not ready for a real website,** because it has not been tested on real servers.

The whole project is now in English, and work follows [gitflow](../CONTRIBUTING.md).

## Next

1. Protect the `main` and `develop` branches on GitHub ([how](../CONTRIBUTING.md#repository-settings-for-maintainers)) and check that the first CI run passes.
2. Ask someone new to install it and protect a first website, and time it (target under 15 minutes).
3. Try HTTPS certificates from Let's Encrypt, and notifications to a real Telegram, Discord, Prometheus, and SIEM.
4. Review the status of every feature in `xtask/features.toml`. Only `G4`, `NF-08`, `OP-18`, and `OP-19` are `done`.
5. An outside security audit (stage 8).

## Where we are

"Done" means the stage's requirement has been shown by tests on a developer machine.

| Stage | Contents | State |
|---|---|---|
| 1 | Forwarding visitors to a website safely (HTTPS) | Done |
| 2 | Recognizing attacks | Done |
| 3 | Keeping ordinary visitors from being blocked | Done |
| 4 | Management screens and server installation | Done, measured in a virtual machine of the size of the reference server |
| 5 | Holding back bots and repeated login attempts | Done |
| 6 | More kinds of applications and rules | Done |
| 7 | Running on many servers at once | Done, tried on a `k3s` cluster of virtual machines |
| 8 | Security audit, then the official release | Not started |

Last test run: 381 passed, 0 failed with Valkey for the scale test, plus the eBPF test on Ubuntu 24.04 (also through the installed service), and 33 web tests (Linux, December 28, 2026). The ACME test, which needs Pebble, was not run. Tests cannot guarantee that there are no bugs.

## Measurements

| What | Result | Target |
|---|---|---|
| Attacks caught (BlazeHTTP) | 92.25% | at least 70% |
| Ordinary visitors wrongly blocked | 0.042% | below 0.1% |
| GoTestWAF | 82.59% blocked, every ordinary request passed | for comparison |
| OWASP CRS v4.28.0 rule tests | 4766 passed, 54 failed | recorded |
| Load of 1,000 requests per second (Mac) | all served, 42 MB of memory | memory below 256 MB |
| Added p99 delay at 1,000 requests per second (reference size, see below) | GET 0.34 ms, HTTPS GET 2.47 ms, 10 KB JSON POST 1.80 ms; worst round 4.76 ms (HTTPS) | below 5 ms |
| Memory in that test | 55 MB at most | below 256 MB |
| Install the `.deb` to the first blocked attack, by script | 3 seconds | a person: under 15 minutes, not measured |
| Kubernetes test inside the cluster (`tests/k8s/e2e.sh`) | 24 of 24, on `k3s` 1.37.4 (3 nodes) and on `kind` | all pass |
| Kubernetes test from outside (`tests/k8s/external.sh`) | see below | pods and a node can go away |
| Random input tests (15 minutes per target) | no crashes | longer in stage 8 |

Most failing CRS tests come from stricter XML body inspection, from our own SQL detector (not libinjection), and from tests that depend on the settings of the CRS test tool.

Attacks that still get through most often: email injection, some NoSQL and shell commands, Windows UNC paths, and XXE in UTF-7.

### Repeating the measurements

```bash
cargo run --release -p xtask -- dataset <BlazeHTTP testcases folder> --list
cargo run --release -p xtask -- bench
tests/measure.sh <BlazeHTTP testcases folder> <GoTestWAF folder>
tests/load.sh <image of rakitra-waf>         # delay and memory at 1,000 requests per second, in containers
WAF_HOST=<ip> APP_HOST=<ip> tests/load.sh    # against an installed server, from another machine
tests/k8s/e2e.sh <image repository> <tag>    # on a test cluster, see the top of the file
tests/k8s/external.sh <image repository> <tag>  # from outside the cluster, through its load balancer
cargo xtask crs-regression <CRS folder>      # the report goes to target/
cargo +nightly fuzz run body                 # also: decode, config, crs
```

- BlazeHTTP: commit `afc88a94d03db1cd52156c34c3c9c58053c9f658`. GoTestWAF: v0.5.11. The test sets are not kept in this repository because their licenses differ.
- What is measured is `examples/rakitra-waf.yaml` in `block` mode, through the proxy.
- Rules are tuned with only half of the samples (folders `00` to `7f`). The other half is for measuring.
- No rule may name a host, path, or value from a single sample.
- Reference server: 2 vCPU x86-64, 4 GB RAM, Ubuntu 24.04. Speed targets only count when measured there.
- The delay above was measured in a KVM virtual machine with 2 vCPUs, 4 GB, and Ubuntu 24.04, with the installed `.deb` and its service. The host has an Intel Core Ultra 5 245K, and the machine was pinned to two of its efficiency cores. The application and the load ran in a second virtual machine, over a virtual network. Three rounds of 60 seconds for each kind of request, median shown. A physical or rented server has not been measured.

### Kubernetes from outside

Cluster: `k3s` 1.37.4 in virtual machines, one control plane and three workers, MetalLB 0.16.2 in layer 2 mode, two replicas. Ten requests per second.

| What happens | `externalTrafficPolicy: Local` (default), 2 runs | `Cluster`, 3 runs |
|---|---|---|
| One pod is deleted | 0 failed | 0 failed |
| Rolling restart | 9 and 10 failed | 0 failed |
| A node is drained | 10 and 10 failed | 0 failed |
| A node loses power | back after at most 9 s, at most 5 failed | back after 44 and 47 s, about half failed until then; once 98 s |

- With `Local`, the address moves to another node only when the old pod stops, which interrupts requests for about a second. Deleting the pod on the announcing node showed it each of three times, another pod never.
- With `Cluster`, Kubernetes keeps sending requests to the lost pod until it marks the node as failed. The 98 seconds did not repeat and were not explained.
- In one `kind` run, every HTTPS request of the test failed while HTTP worked. It did not happen again, and the cause is not known.
- Not tried: a cloud load balancer, cloud storage, and a lost node that holds a persistent volume.

## Not built yet, or limited

- CRS response rules are not run. Compressed WebSocket messages are not supported.
- ClickHouse is not built. PostgreSQL is not part of the built-in backup.
- Redis without TLS. Only rate limits are shared between servers; login locks, tokens, and the queue are not.
- Learned API schemas (before approval) and AI suggestions are lost when the service restarts.
- On Kubernetes older than 1.30, a rolling restart loses some requests.
- eBPF needs two more capabilities than the installed service has, see [ebpf/README.md](../ebpf/README.md).
- The "how many IPs would be affected" simulation for rate limits does not exist yet.
- LDAP cannot search for accounts or restrict groups yet.
- There is no release key or official release source yet. The offline package, SBOM, and `cosign` signing are written but have not been run.
- The design team still needs to approve the `card`, `border`, and `muted-foreground` colors.

More limits are listed in the [architecture](ARCHITECTURE.md#known-limits).

## Install packages

Built for Intel/AMD and ARM servers. Both have been installed, run, and removed on Debian, Ubuntu, and Fedora on a developer machine. Both were rebuilt on December 28, 2026. The `.deb` was installed on Ubuntu 24.04; the `.rpm` has not been installed since the rebuild.

## Decisions made

- **TLS uses OpenSSL** compiled into the program. Its API is stable, its license fits AGPL-3.0, and the result does not depend on the server's OpenSSL. The consequence is that OpenSSL security fixes must ship through Rakitra WAF releases. Building needs Perl, a C compiler, and `cmake`.
- **GeoIP:** users install their own `.mmdb` files.
- **Versions:** stages 1 to 7 use `0.1.0-alpha` to `0.7.0-alpha`, stage 8 uses `1.0.0-rc`. `1.0.0` is released only when `cargo xtask release-check --as-version 1.0.0` passes.
