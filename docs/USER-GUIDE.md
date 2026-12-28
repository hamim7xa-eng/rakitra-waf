# User guide

This guide takes you from an empty server to a protected application, then covers day-to-day work. Follow sections 1 to 6 in order the first time. The rest can be read when you need it.

> Rakitra WAF is in pre-alpha. Try it on a test server, not in front of a production application.

## Contents

1. [How it works](#1-how-it-works)
2. [Install](#2-install)
3. [Create the first account](#3-create-the-first-account)
4. [Add an application](#4-add-an-application)
5. [Turn on HTTPS](#5-turn-on-https)
6. [Move from detect to block](#6-move-from-detect-to-block)
7. [Events and false positives](#7-events-and-false-positives)
8. [Rules and virtual patches](#8-rules-and-virtual-patches)
9. [IP, country, and network lists](#9-ip-country-and-network-lists)
10. [Bots, login protection, and access gates](#10-bots-login-protection-and-access-gates)
11. [API protection, CRS, and feeds](#11-api-protection-crs-and-feeds)
12. [Users, roles, and tokens](#12-users-roles-and-tokens)
13. [Terminal interface and remote access](#13-terminal-interface-and-remote-access)
14. [Metrics, notifications, and SIEM](#14-metrics-notifications-and-siem)
15. [Data retention and export](#15-data-retention-and-export)
16. [Backup and restore](#16-backup-and-restore)
17. [Updates](#17-updates)
18. [Several servers](#18-several-servers)
19. [Plugins, AI suggestions, and eBPF](#19-plugins-ai-suggestions-and-ebpf)
20. [Troubleshooting](#20-troubleshooting)

## 1. How it works

Rakitra WAF is a reverse proxy. Visitors connect to it, it inspects each request, and it forwards the good ones to your application.

```
visitor  ──►  Rakitra WAF (ports 80, 443)  ──►  your application (e.g. 127.0.0.1:3000)
```

| Word | Meaning |
|---|---|
| Application | One website or API: its domains, its upstream servers, and its settings |
| Upstream | The server that actually runs your application |
| Mode | `detect` records attacks and lets them through, `block` rejects them, `off` inspects nothing |
| Rule | A check, either a built-in detector or one you write |
| Score | Each matching rule adds points. A request is blocked when the total reaches the application's `threshold` (default 5) |
| Block ID | A code such as `RKT-7F3A-91C2` shown on the block page. Use it to find out why a request was blocked |

Three interfaces do the same work: the web panel, the command line (`rakitra-waf`), and a terminal interface (`rakitra-waf tui`). Settings are kept in one YAML file, `/etc/rakitra-waf/rakitra-waf.yaml`. Changes made in the panel or CLI are written back to that file.

## 2. Install

There are no official releases yet, so you build the packages yourself. You need a machine with Docker.

### Debian, Ubuntu, Fedora, and similar

```sh
git clone https://github.com/rakitra-apps/rakitra-waf.git
cd rakitra-waf
docker build -f deploy/docker/Dockerfile --target packages --output dist .
```

The packages need glibc 2.36 or newer (Debian 12, Ubuntu 24.04, or later). Copy one to the server and install it:

```sh
sudo apt install ./rakitra-waf_*.deb       # Debian, Ubuntu
sudo dnf install ./rakitra-waf-*.rpm       # Fedora and relatives
sudo systemctl enable --now rakitra-waf
```

The service is not started for you, because ports 80 and 443 may already be in use. Stop your current web server or move it to another port first.

### Older Linux, or a server without internet

```sh
docker build -f deploy/docker/Dockerfile --target offline --output dist/offline .
```

Copy the `.tar.gz` file to the server:

```sh
tar -xzf rakitra-waf-*-musl.tar.gz
cd rakitra-waf-*-musl
sudo ./install.sh                       # also used to upgrade
sudo systemctl enable --now rakitra-waf
```

`sudo ./install.sh remove` removes the program. `sudo ./install.sh purge` also removes the configuration and data.

### Docker Compose

Copy `examples/rakitra-waf.yaml` to `deploy/docker/rakitra-waf.yaml`, point the upstream at your application (inside a container, `127.0.0.1` means the container itself), then:

```sh
cd deploy/docker
docker compose up --detach
docker compose exec rakitra-waf rakitra-waf status
```

The configuration is mounted read-only. Edit the file on the host and run `docker compose exec rakitra-waf rakitra-waf reload`. The web panel is not reachable from outside the container unless you set up [remote access](#remote-access).

### Kubernetes

See the [Helm chart](../deploy/helm/rakitra-waf/README.md). Kubernetes support has been tried on test clusters (`kind`, and `k3s` with MetalLB), not yet on a cloud provider.

### From source

See [Run from source](../README.md#run-from-source).

## 3. Create the first account

There is no default password. Create the first administrator on the server:

```sh
sudo rakitra-waf init
```

It asks for an email and a password, shows a QR code for your authenticator app, and prints backup codes. Save the codes somewhere safe. To finish in a browser instead, run `sudo rakitra-waf init --web`.

The web panel listens on `http://127.0.0.1:9180` and accepts only local connections. From your own computer, open an SSH tunnel and then visit that address:

```sh
ssh -L 9180:127.0.0.1:9180 you@your-server
```

After installing from a package, commands on the server need `sudo`. The examples below leave it out.

## 4. Add an application

Suppose your application runs on the same server at port 3000 and is served as `shop.example.com`.

**In the panel:** open **Applications**, choose **Add application**, and follow the five steps: address, type, certificate, protection, and test.

**On the command line:**

```sh
rakitra-waf app probe 127.0.0.1:3000        # does the upstream answer?
rakitra-waf app add shop --domain shop.example.com --upstream 127.0.0.1:3000 --profile general
rakitra-waf app check shop                  # DNS, a normal visit, and a harmless sample attack
```

Profiles are `wordpress`, `laravel`, `api`, and `general`. A new application starts in `detect` mode, so nothing is blocked yet.

`app check` works before you change DNS. You can also test with curl:

```sh
curl -i -H 'Host: shop.example.com' 'http://127.0.0.1/?file=../../etc/passwd'
```

When the request works as expected, point your domain's DNS record at the server.

Other useful commands:

```sh
rakitra-waf app list                        # state of upstreams and certificates
rakitra-waf app show shop                   # every setting and its name
rakitra-waf app set shop threshold=4 limits.depth=16
rakitra-waf app remove shop --dry-run
```

**In the configuration file:** every setting is explained in [examples/rakitra-waf.yaml](../examples/rakitra-waf.yaml). After editing:

```sh
rakitra-waf config check --config /etc/rakitra-waf/rakitra-waf.yaml
rakitra-waf reload
```

A reload keeps existing connections. If the new file has an error, the old settings stay active.

### Behind a CDN or load balancer

If something sits in front of Rakitra WAF, list its addresses, otherwise every visitor appears to come from it:

```yaml
client_ip: { trusted_proxies: ["10.0.0.0/8"], header: x-forwarded-for }
```

## 5. Turn on HTTPS

The package configuration already listens on port 443 (`proxy.listen_tls`). Choose one of:

```sh
# Automatic certificate from Let's Encrypt. DNS must already point to this server.
rakitra-waf app set shop --acme --accept-terms --email you@example.com

# Your own certificate
rakitra-waf app set shop --certificate shop.pem --key shop.key
```

HTTP is then redirected to HTTPS. Turn on HSTS only after HTTPS has been stable for a while, because browsers remember it for a year. Let's Encrypt is used with HTTP-01, so wildcard domains are not supported.

## 6. Move from detect to block

This is the step most people are nervous about, so work through it in order.

1. **Leave the application in `detect` for a while.** A few days of normal traffic is a good start.
2. **Look for gaps.** `rakitra-waf doctor` reports ways to get around the protection, such as an upstream that is reachable directly from the internet.
3. **Read what was flagged.**

   ```sh
   rakitra-waf stats --since 7d
   rakitra-waf events list --since 7d
   rakitra-waf events show RKT-7F3A-91C2      # which part of the request matched, and why
   rakitra-waf false-positive list
   ```

4. **Fix false positives** with [exceptions](#7-events-and-false-positives).
5. **Try the change on recorded traffic.** Replay sends nothing to your application.

   ```sh
   rakitra-waf replay --since 7d --enforce    # as if everything in detect mode blocked
   rakitra-waf readiness                      # rules that look safe to block
   ```

6. **Switch on blocking.**

   ```sh
   rakitra-waf app mode shop block
   ```

If something goes wrong, go back:

```sh
rakitra-waf app mode shop detect
# or turn protection off for a limited time
rakitra-waf app mode shop off --reason "release fix" --for 2h
```

`off` always needs a reason and a duration. The previous mode returns by itself.

### Configuration history

```sh
rakitra-waf config apply new.yaml      # shows the differences, asks, then applies
rakitra-waf config history
rakitra-waf config diff --help
rakitra-waf config rollback 3
```

Any change that weakens protection is pointed out and needs your approval. In scripts, add `--yes`, and also `--accept-loosening` for changes that weaken protection. Every command accepts `--json`.

## 7. Events and false positives

```sh
rakitra-waf events list --app shop --action blocked --since 24h
rakitra-waf events tail                                      # follow new events
rakitra-waf events export --since 7d --output events.jsonl
```

A visitor who is blocked sees a block ID. Ask them for it, then run `events show`.

If the request was legitimate, create a narrow exception. It must have a reason and an expiry:

```sh
rakitra-waf exception add --event RKT-7F3A-91C2 --expires 7d --reason "address field contains ../" --dry-run
rakitra-waf exception add --event RKT-7F3A-91C2 --expires 7d --reason "address field contains ../"
rakitra-waf exception list
rakitra-waf exception extend ID --expires 30d
rakitra-waf exception revoke ID
```

An exception taken from an event skips one value on one path. Attacks in other values are still blocked.

If the flagged request really was an attack, mark it so it leaves the false positive list:

```sh
rakitra-waf false-positive dismiss RKT-7F3A-91C2
```

## 8. Rules and virtual patches

A virtual patch closes one known hole while you wait to fix the application. Put a rule in a file, for example `patch.yaml`:

```yaml
id: patch-001
name: Format parameter on /report
mode: detect
action: block
apps: [shop]
note: CVE-2026-0001
expires: 2027-01-31
when:
  all:
    - { field: path, equals: /report }
    - { field: "param:format", regex: "[^a-z]" }
```

Test it, add it, watch it, then let it block:

```sh
rakitra-waf rule test --file patch.yaml --path "/report?format=a%3Bb"
rakitra-waf rule add patch.yaml
rakitra-waf rule list
rakitra-waf rule mode patch-001 block
```

Fields are `method`, `ip`, `country`, `asn`, `path`, `args`, `query`, `body`, `filename`, `header:name`, `cookie:name`, and `param:name`. Operators are `equals`, `contains`, `starts_with`, `ends_with`, `regex`, `in`, `greater_than`, `less_than`, and `exists`. New rules always start in `detect` or `off`.

A rule can also behave differently on some paths:

```yaml
endpoints:
  - path: /admin/articles/*
    methods: [POST]
    rules: { xss-001: detect }
```

## 9. IP, country, and network lists

Denying an address takes effect right away:

```sh
rakitra-waf access add 203.0.113.7 198.51.100.0/24 --reason "scanning" --expires 7d
rakitra-waf access list
rakitra-waf access remove --help
```

Use `--list allow` to let an address through even if it is on a deny list. Rules still inspect it. `--file addresses.csv` imports many values at once.

Country and network (ASN) lists need your own MaxMind-format (`.mmdb`) databases, which are not included because of their license:

```sh
rakitra-waf access geoip country country.mmdb
rakitra-waf access geoip asn asn.mmdb
rakitra-waf access add XX --kind country --app shop --reason "not serving this country"
```

## 10. Bots, login protection, and access gates

These are set per application, in the panel (the **Limits**, **Bot**, and **Access** tabs), in the TUI, or in the configuration file. The example configuration shows every option.

| Feature | Setting | What it does |
|---|---|---|
| Rate limit | `rate_limits` | Answers 429 when a visitor sends too many requests |
| Login protection | `login_protection` | Locks an address and username after repeated failed logins |
| Challenge | `challenge` | Makes the browser do a small proof of work, optionally with a CAPTCHA |
| Behavior detection | `behavior` | Reacts to scanning and error spikes |
| Waiting room | `waiting_room` | Queues visitors when too many are active |
| Anti-replay | `anti_replay` | Requires a one-time token on chosen paths |
| Access gate | `gate` | Puts a shared password, OIDC, or LDAP sign-in in front of the application |
| Dynamic protection | `dynamic` | Changes HTML and JavaScript on every visit |

Start with `mode: detect` where the feature has it. To see and release locked logins:

```sh
rakitra-waf app locks shop
rakitra-waf app unlock --help
```

## 11. API protection, CRS, and feeds

**GraphQL, gRPC, WebSocket, and API schemas** go under an application's `api` key:

```yaml
api:
  graphql: { path: /graphql, max_depth: 10, max_complexity: 1000, mode: detect }
  grpc: { descriptor: /etc/rakitra-waf/service.protoset, mode: detect }
  websocket: { max_message_bytes: 65536 }
  schema: { learn: true, mode: detect }
```

After learning from real traffic, review the schema and approve it:

```sh
rakitra-waf schema show shop > openapi.json
rakitra-waf schema approve shop --file openapi.json
```

**OWASP CRS and ModSecurity rules** are not bundled. Download them, check them, then add them:

```sh
rakitra-waf rule-set check /etc/rakitra-waf/crs
```

```yaml
rule_sets:
  - { id: crs, path: /etc/rakitra-waf/crs, mode: detect, paranoia: 1, threshold: 5 }
```

**Signed patch packages and threat feeds** are configured under `feeds`. Nothing installs itself:

```sh
rakitra-waf feed check
rakitra-waf feed list
rakitra-waf feed apply ID            # records only; add --block to block
```

## 12. Users, roles, and tokens

| Role | Can do |
|---|---|
| `viewer` | See applications, rules, events, and exceptions |
| `operator` | Also change application modes, judge events, manage exceptions and access lists, run replay and doctor, and read the configuration |
| `admin` | Everything, including rules, configuration, GeoIP databases, accounts, and the audit log |

```sh
rakitra-waf user invite alex@example.com --role operator    # prints a one-time token
rakitra-waf init --token TOKEN                              # the invited person finishes here
rakitra-waf user list
rakitra-waf user reset --help                               # lost password or MFA device
rakitra-waf token add ci --scope events:read --expires 90d
rakitra-waf audit --since 7d
```

The invited person can also enter the token in the web panel.

The CLI on the server itself connects through a Unix socket that only its owner and root can open, and has full rights. That is how an administrator who lost their MFA device gets back in.

## 13. Terminal interface and remote access

```sh
rakitra-waf tui
```

Keys: `1` to `7` switch screens, `Tab` switches sections, `:` opens the command palette, `?` shows help, `q` quits. The terminal needs at least 80x24. `NO_COLOR=1` turns colors off. Every change is shown before it is applied, and changes that weaken protection ask you to type the object's name.

### Remote access

Closed until you open it in the configuration and restart the service. It always uses TLS:

```yaml
admin:
  remote:
    listen: 0.0.0.0:9443
    names: [waf.example.com]      # the domain or IP you will use to reach it
    allow: [203.0.113.0/24]       # only these addresses can connect
```

Set `allow` to your office or VPN addresses. Without it, anyone can try to sign in, and can delay your account on purpose by entering wrong passwords.

Without `certificate` and `key` the server makes its own certificate. Browsers will warn about it. `rakitra-waf doctor` on the server shows the correct fingerprint.

```sh
rakitra-waf login https://waf.example.com:9443
export RAKITRA_WAF_SERVER=https://waf.example.com:9443
rakitra-waf events list --since 24h
rakitra-waf logout https://waf.example.com:9443
```

For scripts, put a token in `RAKITRA_WAF_TOKEN`, and set `RAKITRA_WAF_FINGERPRINT` if the certificate was made by the server.

## 14. Metrics, notifications, and SIEM

All of these are off until you turn them on.

```sh
rakitra-waf metrics set                                    # http://127.0.0.1:9100/metrics
rakitra-waf notification telegram --chat -100123 --token-file token.txt
rakitra-waf notification discord --url-file webhook.txt
rakitra-waf notification webhook --url-file webhook.txt
rakitra-waf notification when --every-block true --pause 30
rakitra-waf notification test telegram
rakitra-waf syslog set siem.example.com:6514 --format cef
rakitra-waf syslog status
```

Secrets are read from a file, or from standard input with `-`, so they do not show up in the process list. "Every block" notifications and syslog contain visitor IP addresses. Reaching metrics from another computer needs `--listen` and `--token new`, and the traffic is not encrypted.

## 15. Data retention and export

```sh
rakitra-waf data status
rakitra-waf data set --event-days 14 --sample 5 --mask national_id,tax_id
rakitra-waf events export --since 7d --output events.jsonl
rakitra-waf audit --export audit.jsonl
```

Passwords, tokens, and cookies are masked before anything is stored. `--mask` adds your own field names. Lowering retention or the disk limit deletes data permanently, so the amount is shown first and needs approval. Exports contain visitor IP addresses.

## 16. Backup and restore

```sh
rakitra-waf backup settings --passphrase --schedule daily --keep 7
rakitra-waf backup create
rakitra-waf backup status
rakitra-waf backup download NAME --output backup.rkbak
rakitra-waf backup restore NAME          # applied after: sudo systemctl restart rakitra-waf
```

On a new server, or when the panel will not open, stop the service and run:

```sh
rakitra-waf restore backup.rkbak --check       # check only
sudo rakitra-waf restore backup.rkbak --config /etc/rakitra-waf/rakitra-waf.yaml
```

> Without the passphrase nobody can open a backup. Keep the passphrase and a copy of the backup somewhere other than this server.

Certificates and other files outside the data folder are included, but are only written back by `restore --external`, and only if they do not exist yet.

## 17. Updates

```sh
rakitra-waf update status
rakitra-waf update check && rakitra-waf update download   # needs update.url in the configuration
rakitra-waf update upload rakitra-waf-VERSION.rkpkg       # servers without internet
sudo systemctl restart rakitra-waf                        # installs it
sudo /usr/bin/rakitra-waf.previous update rollback        # go back to the previous version
```

Only newer packages signed with the release key are installed. There is no official release source yet, and a program built without a release key installs nothing. See [Releasing](RELEASING.md) to make your own.

## 18. Several servers

One controller holds the configuration, and the nodes run it. Events go to PostgreSQL and shared rate limits to Redis.

```sh
# On the controller
rakitra-waf cluster init --host waf-controller.internal
rakitra-waf cluster add-node web1
```

Copy each node's certificate files to the node, then set the `cluster`, `storage.postgres_file`, and `shared_limits` sections as shown at the end of the [example configuration](../examples/rakitra-waf.yaml).

```sh
rakitra-waf cluster status
```

Nodes keep serving with the last configuration when the controller or database is down. PostgreSQL is not included in the built-in backup, so back it up with `pg_dump`. Redis connections do not use TLS, so keep them on a private network.

## 19. Plugins, AI suggestions, and eBPF

- **WebAssembly plugins** add your own checks with memory and instruction limits. Set them under `plugins`; see [examples/plugins](../examples/plugins/). The shipped systemd unit sets `MemoryDenyWriteExecute=true`, which plugins cannot run under, so change it if you use them.
- **AI rule suggestions** are off by default. Set up `ai` with a local model or the Claude API, then run `rakitra-waf suggest ask`, `suggest list`, and `suggest approve`. A suggestion is tried by replay first and installed in detect mode. With the `claude` provider, masked data is sent to Anthropic.
- **eBPF** adds TCP counters to the metrics on Linux. See [ebpf/README.md](../ebpf/README.md).

## 20. Troubleshooting

| Problem | What to do |
|---|---|
| The service does not start | `sudo rakitra-waf config check`, then `journalctl -u rakitra-waf`. Check that nothing else uses port 80 or 443 |
| `permission denied` on the admin socket | Run the command with `sudo` |
| Visitors get 421 | The domain they use is not in the application's `domains` |
| Visitors get 502 | The upstream is down. Run `rakitra-waf app probe ADDRESS` and `rakitra-waf app list` |
| Visitors get 503 | The inspection engine failed, or the memory limit for request bodies is full. Check the service log |
| Visitors get 413, 414, or 431 | The request is over a size limit. Raise it under `limits` |
| A real request is blocked | `rakitra-waf events show ID`, then add an [exception](#7-events-and-false-positives) |
| Every visitor has the same IP | Set `client_ip.trusted_proxies` |
| You cannot sign in | Wait for the delay to pass, or on the server run `rakitra-waf user reset` |

For the design and the known limits, see [Architecture](ARCHITECTURE.md#known-limits). To report a security problem, see [SECURITY.md](../SECURITY.md).
