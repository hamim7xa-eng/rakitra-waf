# Architecture

[Rakitra WAF documentation](../README.md) › [Development](README.md)

How the code works today, for people who want to change it. [Concepts](../concepts.md) explains the words from the user's side.

## The path of a request

Everything here is in `rakitra-proxy`, except step 7, which calls `rakitra-engine`.

1. The visitor's TLS handshake names a domain (SNI). It picks the certificate. An unknown name gets none.
2. `framing.rs` refuses a request whose length can be read in two ways, with status 400.
3. The application is found from the Host header. An unknown Host, or one that differs from the name in the handshake, gets 421.
4. The IP of the visitor is worked out. Headers such as `X-Forwarded-For` only count when the connection comes from `trusted_proxies`.
5. A request over HTTP is sent to HTTPS if the application has a certificate.
6. The lists of IPs, countries, and networks are checked.
7. `rakitra-engine` splits the request into values, runs the rules on them, and adds up the score. The answer is one of three: forward, forward and record, or block with an ID.
8. `pool.rs` picks a healthy upstream and sends the request there. If it cannot connect, it tries another one, up to three in total.

If the engine fails or panics, the visitor gets 503. With `on_engine_error: pass` the request goes on without inspection.

A request uses the same snapshot of the configuration from start to end, even when the configuration changes in the meantime.

## Request smuggling

An attacker can send a request that two servers read differently, and so hide a second request inside the first. These are refused:

- a `Content-Length` that is repeated or invalid
- any `Transfer-Encoding` other than a single `chunked`
- `Transfer-Encoding` in HTTP/1.0 and HTTP/2
- header names with an underscore, such as `Transfer_Encoding`

One case is different: `Content-Length` together with `Transfer-Encoding`. Pingora, the library we use for HTTP, removes `Content-Length` before our code sees the request, as RFC 9112 asks, and closes the connection afterwards. The application gets one clear request. All cases are in `tests/integration/smuggling.rs`.

## Bodies of requests

A body with a `Content-Length` is read and inspected in full before the upstream is contacted.

A body without a known length (chunked, or HTTP/2 without `Content-Length`) is held back. The upstream already has the headers, but gets no byte of the body until the inspection is done. If the body is refused, the connection is cut.

`proxy.body_memory_mb` limits the memory for all bodies together. When it is used up, new requests with a body get 503.

`Inspection::new` in `rakitra-engine` splits a request into fields. Each field keeps its value after up to three rounds of decoding, and other ways to read it: HTML and JavaScript escapes, and Base64 that contains text. A body that is broken is still inspected as text, and the rule `malformed_body` reports it.

What lies beyond the `limits` of an application is not inspected. Block mode therefore refuses such a request, with 413, 414, 431, 415, or 400. Detect mode records it and lets it through.

## Responses

Responses are inspected only when a rule with `data_leak` or `error_leak` exists. The start of a text response is held back, up to `limits.response_bytes`, and the upstream is asked not to compress it. The status may already be on its way when a leak is found. Then the connection is cut without a body, because the block page can no longer be sent.

## Load a new configuration

`rakitra-waf reload` builds the new rules, certificates, and upstream pools completely, and then swaps them in one step. If anything fails, the old state stays. Running requests finish with the old state.

The addresses in `proxy` and everything in `admin` need a restart. The command says so.

## Change the configuration

The YAML file is the only source of the settings. Each change from the CLI, TUI, panel, or API goes through the same steps: check it, activate it, write the file, and save the version. If a step fails, the state from before comes back. A change is refused when the file on disk has edits that were not loaded, so nobody's work is overwritten.

| File | What it does |
|---|---|
| `edit.rs` in `rakitra-rules` | Finds the keys in the YAML text and replaces only what changed, so comments stay. It reads the result again and refuses the change if it does not match exactly, for example because of a shared anchor |
| `compare.rs` in `rakitra-rules` | Finds what weakens protection. The server refuses such a change until someone accepts it. `reload` only warns, because the person who edited the file on the server has already decided |

Every change carries a `revision`, so two people cannot overwrite each other. A version holds the YAML text and the exceptions that were active. A rollback makes a new version, and does not bring back exceptions that have ended.

Mode `off` through `app mode` always has an end, at most 30 days away. The end is saved in the table `pauses` before the mode changes, and is checked every 30 seconds, also after a restart. If you write `mode: off` in the file yourself, it has no end.

## Storage

The code is in `rakitra-control/src/store`. It uses SQLite, in a file that only its owner can read.

- `Recorder` copies a request into a queue in memory, so the request does not wait. The queue holds 4096 entries or 32 MB. When it is full, entries are dropped, and `doctor` shows how many. Another thread masks and writes them.
- Every blocked or flagged request is recorded, and `sample_percent` of the others. A body is left out if it is longer than `body_bytes`, contains a file, or cannot be masked for certain.
- After masking, the parser of the engine reads the result once more. If it still finds a secret, the body is thrown away.
- When the database reaches its size limit, the oldest recordings go first, then the oldest events. History and exceptions always stay.
- The proxy still inspects requests when the database cannot be opened. Exceptions are missing then, so more is blocked. The lists that were added with the CLI or panel are missing too, so an IP that was refused there can get in again. The log has an error about it. Put addresses that must always be refused under `access` in the file.

Retention is applied by the same thread, within a minute after a change. An export reads the database page by page, so it needs little memory. At most four run at once.

## Statistics

`Observer::finish` runs at the end of every request that reaches an application. The numbers are added up in memory and written to the table `statistics` every second.

| Data | Kept |
|---|---|
| Per minute | 3 days |
| Per hour | 100 days |
| Per hour by country, status, browser, operating system, referring site, and page | 31 days |

- Durations are kept as a histogram with four steps for each power of two. Percentiles can be off by about 12%.
- Inspection is the time in the engine. Response time goes from the headers of the request to the end of the response, with the upstream and the visitor's network. A WebSocket connection has none.
- Blocked requests do not count as 4xx or 5xx errors.
- Kinds of attack, IPs, paths, and rules are counted from events, so they disappear together with the events.
- An application can have 250 names of each kind in an hour, because visitors choose most of them. Later names are not counted.
- The number of different visitors is an estimate (HyperLogLog, about 3% off), so no addresses are stored for it.
- The live view uses Server-Sent Events, with at most 32 streams. The server closes each after 60 seconds, and the browser connects again. This way the permissions are checked again.

## Rules, lists, and exceptions

A new rule is accepted only as `detect` or `off`. A new `allow` rule goes to the top, because it only skips the rules after it. `expires` counts until the end of that day in UTC and is checked for each request.

The lists of IPs, countries, and networks come from two places:

| Place | Who changes it | History |
|---|---|---|
| `access` in the YAML file | Whoever may change the configuration. The panel only shows it | Versions of the configuration |
| The table `access_entries` | CLI, TUI, and panel, also by an operator | Audit log. A rollback does not change it |

The table is separate because it changes often and can hold up to 10,000 entries. An IP is looked up in a hash table for each length of network, so more entries do not make it slower. `allow` wins over every refusal, and the request is still inspected by the rules.

An exception names a rule, a path, and usually one place such as `query:q`. The engine runs the rule again without that value, so an attack in another place still counts.

Replay (`replay.rs`) runs recorded requests through two snapshots with the same engine as live traffic. It takes 60 seconds at most, one at a time. The result can differ from real traffic for requests without a recorded body and for masked values. Responses are not part of it.

## Add an application

A profile (`profile.rs`) writes normal rules into the YAML file, in detect mode and only for that application. After that there is no link to the profile, so an update of Rakitra WAF does not change them. `technology.rs` has the list of names, and the signs that give a technology away. The guess is shown, and never chosen by itself.

The test of an upstream (`probe.rs`) connects with the same settings as the proxy. It makes the server visit an address that a user chose, so only an admin may use it, it is in the audit log, and it returns nothing but a status, a time, or a reason. The proxy's own address is refused, because the request would go in circles.

The check of an application visits the proxy itself with the domain of the application, so it works before the DNS record is changed. Its attack is a GET request to a random path with `<script>` in the query. In detect mode this request reaches the application.

An uploaded certificate is checked and stored in the folder `tls` next to the database. The file name has the fingerprint in it and is never overwritten, so a rollback finds the old one. Private keys are never in the history, the log, or an answer of the API.

## Block page

The page is put together once, when the configuration is loaded. When a request is blocked, only the ID is filled in. The allowed placeholders are `id`, `title`, `message`, `logo`, and `contact`, so the page can never show which rule matched. Custom HTML and JSON must contain `{{id}}`.

The logo is part of the page itself, because the proxy has no other address for it. The logo and the HTML may each have 32 KB. The preview in the panel is shown in a sandbox, so its HTML cannot use the panel.

## Accounts and permissions

The Unix socket, the panel, and remote access have the same API. `identify.rs` finds out who is calling:

| Way in | How the caller is known | What the caller may do |
|---|---|---|
| Unix socket | User ID from the operating system | Everything, because this person can also edit the configuration file |
| Panel or remote access | Session cookie, at most 12 hours, or 1 hour without activity | What the role allows, and only for the chosen applications |
| Panel or remote access | `Authorization: Bearer rkt_...` | The scopes of the token, never accounts |

- Every route names its permission with `only(scope, ...)` in `lib.rs`. `access.rs` has the list of scopes and roles.
- Code that returns data of one application also has to ask `Caller::sees`, `choose_app`, or `chosen_apps`.
- An empty list of applications means all of them. The name of a deleted application therefore stays in the list of a person.
- Passwords are stored with Argon2id, tokens and sessions only as hashes. The TOTP secret is stored as it is, because it is needed to check a code. Protect the database file and its backups.
- An unknown email address gets the same delay after five failures as a known one, so nobody can find out who has an account.
- A request with a cookie that changes something must come from the panel's own page.
- Triggers in SQLite refuse to change the audit log, and to delete entries younger than 30 days. They cannot stop someone who can write the database file.

The name of someone who uses the socket is what the CLI says. The user ID next to it comes from the operating system and cannot be faked.

## Remote access

`admin.remote` opens a second address for the same API and panel (`remote.rs`), with TLS 1.2 or newer. Without it, no port is open.

- An address outside `allow` is dropped before TLS starts. A connection from `client_ip.trusted_proxies` is let in, and each request is checked for the visitor that it names. Only the names in `names` get an answer.
- There can be 256 connections, 32 for each address that is not a trusted proxy. The handshake and the headers have 10 seconds each.
- A certificate from a file is checked every minute, so a renewed one needs no restart. A broken new file is not used.
- A certificate that the server made is in `remote/panel.pem` next to the database. It is valid for 10 years, and is made again when `names` changes.

`rakitra-client` checks the certificate before it sends anything. With a fingerprint, only that certificate is accepted. Without one, the computer has to trust the issuer and the name has to match. Fingerprints and sessions are in `~/.config/rakitra-waf/servers.json`.

## Terminal interface

`rakitra-tui` uses the same API as the CLI.

- Screens are a stack in `app.rs`. Answers of the server arrive in the background, so keys work even when the server is slow.
- Every change goes through `Review`: try it, show the differences and warnings, then apply. A new screen must not skip this.
- Control characters are removed from the text of requests, so an attacker cannot send commands to the terminal of an administrator.

## Metrics, notifications, and syslog

- Bot tokens, webhook addresses, and the token for metrics are in files in the folder `secrets` next to the database. The YAML only has the path, so a secret never gets into the history or the audit log.
- All three get their data after masking, from queues with a fixed size. What does not fit is dropped and counted.
- Metrics have their own port, so Prometheus does not need to reach the panel. An address that others can reach requires a token.
- A spike is at least 50 blocked requests in a minute, and at least 5 times the average of the last hour.
- A message is tried again after 2, 10, and 30 seconds. The same thing is not reported again for `pause_minutes`.
- Syslog follows RFC 5424, with the length in front of each message over TCP and TLS, or one message for each packet over UDP. Up to 5,000 messages wait while the log server is down.

## Incidents and reports

An incident is a group of events of one visitor. For IPv6, a visitor is a `/64` network.

- `manager/incidents.rs` looks every second for events that belong to no incident yet, so requests never wait for it. After a restart it goes on where it stopped.
- `Meanings` decides the stage of an event from its rules. A new detector needs a stage there.
- The level is calculated from the events that a person may see, so nobody can tell from it that there is more.
- `report/story.rs` has all the words of a report and makes one document. `pdf.rs`, `html.rs`, and `markdown.rs` only write it down. Reports are not stored.

## AI Advisor and AI chat

The code is in `rakitra-control/src/advisor`. It runs beside the proxy, and no request ever waits for it.

| File | What it does |
|---|---|
| `ask.rs`, `chat.rs` | Run one question or message in the background, at most one for each person |
| `mask.rs` | Replaces everything that is not known to be harmless. Only this file can make the types `Safe` and `Masked`, and `provider/` accepts nothing else, so code that forgets to mask does not compile |
| `provider/` | One file for each company, with its fixed address |
| `look.rs` | The fixed list of things the model may look up. Before each one, it checks again what the person may see |
| `check.rs`, `chat_check.rs` | Decide what of an answer is shown. Facts that we look up decide what weakens protection. The model does not |
| `tasks.rs` | The list for "What should I do first?", and how urgent each task is. A new problem in the security check needs a task here |
| `ready.rs` | What "Can this rule start to block?" is about. When Rakitra WAF says that it is too early, a "yes" of the model becomes "wait" |

A conversation remembers which rights and applications it needed. A person who lost one of them can only delete it. Its text is stored masked.

## Backups

A backup has the configuration, a copy of the database at one moment, and the folders and files that belong to them. It is compressed and encrypted with AES-256-GCM, in blocks of 64 KB, with a key made from the passphrase by scrypt. The number of a block is part of its encryption, so a block that was removed, swapped, or cut off is noticed.

A restore has two steps. The backup is opened, checked, and put in `restore/pending`. The next start puts it in place before anything else opens, and moves the files that were there to `before-restore-<time>/`. If it is interrupted, the next start does it again.

The service never writes files outside its data folder. Only `restore --external` does, and only files that are missing.

## Signed updates

A package has a manifest, a signature over it (ECDSA P-256), and the compressed program. Nothing is unpacked before the signature is found valid. The public key is built into the program and is never read from the configuration, because whoever chooses the key chooses what runs on the server.

The service only puts a valid package into the folder `updates`. At the next start, systemd runs `update install-staged` as `root`. It checks everything again, refuses a version that is not newer, and replaces the program. If it refuses, the installed version starts and keeps protecting.

Rakitra WAF looks for updates only when someone asks. It sends no usage data.

## Certificates from Let's Encrypt

`acme.rs` orders certificates with an HTTP-01 check and stores them in `acme.storage`. It renews them when less than a third of their time is left. After a failure it tries again after 5 minutes, then less and less often, up to 12 hours apart, to stay within the limits of the issuer.

## Several servers

The controller serves no visitors. It checks the configuration and packs it together with its certificates, lists, schemas, rules, and plugins. The folder `secrets` is not in the package. Nodes ask for it over gRPC, and both sides prove who they are with a certificate. Only names in `cluster.nodes` get an answer.

A node keeps the last package on disk, so it can restart while the controller is down. It refuses changes to the configuration.

Events are shared through PostgreSQL, and rate limits through Redis. The proxy goes on without them, and then counts limits for each node. [Cluster](../configuration/cluster.md) explains how to set it up.

## Languages and times

Times are stored and sent in UTC. The browser, or `rakitra-client/src/text.rs` for the CLI and TUI, turns them into the time of the person. The server, CLI, and TUI are in English. [Web panel](web-panel.md#texts-and-translations) explains the translations.

## Crates

| Crate | What it does |
|---|---|
| `rakitra-waf` | The program itself: starts the parts, restores, and installs updates |
| `rakitra-proxy` | Takes requests and sends them on: TLS, Let's Encrypt, upstreams, IP of the visitor, bodies, and locations |
| `rakitra-engine` | Splits and decodes a request, runs rules, adds up the score, and masks. It reads no files and uses no network |
| `rakitra-detect` | Finds attacks and leaks in a value |
| `rakitra-rules` | Reads and checks the YAML file, compares two versions, and compiles them into a snapshot |
| `rakitra-seclang` | Reads and runs ModSecurity rules, such as OWASP CRS |
| `rakitra-bot` | Rate limits, challenges, login protection, waiting room, and gate |
| `rakitra-api` | OpenAPI, GraphQL, gRPC, and WebSocket |
| `rakitra-control` | Storage, accounts, API, replay, reports, advisor, backups, and the web panel |
| `rakitra-client` | Client for the API, and the types that both sides use |
| `rakitra-cli` | The commands |
| `rakitra-tui` | The terminal interface |
| `rakitra-cluster` | Sends the configuration to other servers |
| `rakitra-plugin` | Runs WASM plugins |
| `rakitra-ebpf` | Reads TCP numbers from the Linux kernel. The kernel part is in `ebpf/` |

## Rules for new code

- The engine does no input or output. Replay and live traffic depend on the same code.
- A new configuration that fails to compile never replaces the active one.
- Logs and events are masked. The query in the access log goes through `Masker`. Headers and bodies are only in recordings, after masking. Paths are not masked, so a token inside a path is recorded.
- The proxy does not depend on the panel, socket, or database.
- Without signing in, the panel only answers health, version, and the pages for signing in. A new route names its permission, and a change is written to the audit log.

## Known limits

[Progress](../../xtask/PROGRESS.md) says which parts have not been proven on real servers.

### Detection

- Known holes: email injection, some NoSQL and shell commands, Windows network paths, and XXE in UTF-7.
- WebSocket messages are inspected only when `api.websocket` is set. The first request of a connection always is. Compressed messages are not supported.
- Bodies may be compressed with gzip or deflate. Others count as over the limit.
- SSRF rules do not look up domain names, so a name that points to an internal IP is not noticed.
- Only the start of a long response is inspected.
- Response rules of OWASP CRS are not run.
- Inspection runs on the network thread. A text body of 1 MB holds it for about 20 to 40 ms.
- The WordPress profile has no exception for the post editor, so its HTML can look like XSS. Add an [exception](../tutorial/cli/false-positives-and-exceptions.md#exception-add).
- An API schema that is still being learned is lost when the service restarts.

### Network and certificates

- Wildcard certificates from Let's Encrypt are not possible.
- A certificate file is read again on `reload`, and not by itself when it changes. The one for remote access is.
- `admin.listen` accepts only addresses of the server itself, over HTTP. Other computers use `admin.remote` or an SSH tunnel.
- HTTP/2 from visitors works only over TLS.
- The metrics port has no TLS. Close it in the firewall for others, or use a private network.
- Notifications and syslog cannot go through an outgoing proxy (`HTTPS_PROXY`).
- `doctor` runs on the server, so it cannot tell whether the firewall stops connections from outside.
- Redis works only without TLS. Servers share rate limits, but no login locks or queues.
- On Kubernetes older than 1.30, a rolling restart loses some requests.

### Accounts

- The delay after wrong passwords counts for the account. Anyone who can reach the sign-in page can make someone else wait. Use `admin.remote.allow` to limit who can reach it.
- LDAP in the gate cannot search for accounts or limit groups.

### Data

- Backups stay on the same server until you copy them. They do not count toward the disk limit, and the folders `before-restore-*` are not deleted. PostgreSQL is not part of a backup.
- With systemd, a `backup.directory` outside `/var/lib/rakitra-waf` needs an extra `ReadWritePaths`.
- A slow download of an export, or a scheduled backup, delays the stop of the service until it is done.
- Requests that are refused before the application is known, such as an unknown domain, are not in the statistics.
- Statistics over a longer time follow hours in UTC, so a day starts at 00:00 UTC.
- The retention of statistics cannot be changed.
- Waiting syslog messages and the list of notices are lost when the service stops.
- Old files with secrets are not deleted, so that a rollback works. Withdraw tokens you no longer use at Telegram or Discord.

### Operation

- Rakitra WAF cannot tell you that it is down itself. Watch `up` in Prometheus.
- An update does not check that the new version runs. If it does not start, use `rakitra-waf.previous update rollback`.
- With Docker, replace the image to update.
- Nobody is told about a new version until they look for one.
- `config apply` and `config rollback` need to write the configuration folder. In Docker it is read-only: edit the file, then run `reload`.
- Copying text in the TUI needs a terminal that supports OSC 52.
- eBPF needs two more capabilities than the installed service has. See the [README](../../ebpf/README.md).

---

Previous: [Development](README.md) · Next: [Testing](testing.md)
