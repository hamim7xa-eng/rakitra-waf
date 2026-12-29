# Architecture

Section 10 of the [business requirements](BUSINESS-REQUIREMENTS.md) gives the big picture. This document explains the code that exists today.

## Request flow

1. The TLS handshake picks a certificate from the name the client asks for (SNI). An unknown name gets no certificate.
2. `framing.rs` rejects requests with an ambiguous length with a 400.
3. The application is found from the Host header. An unknown Host, or one that differs from the name in the handshake, gets a 421.
4. The client IP is worked out. Forwarding headers are trusted only when the connection comes from `trusted_proxies`.
5. HTTP requests are redirected to HTTPS when the application has a certificate.
6. The IP, country, and ASN lists are checked. Then `rakitra-engine` splits the request into values, runs the rules, and adds up the score. The result is one of: forward, flag (forward and record), or block with an ID. See "Body inspection".
7. If the engine fails or panics, the request gets a 503, unless the application sets `on_engine_error: pass`.
8. `pool.rs` picks a healthy upstream. If the connection cannot be made, another upstream is tried, at most three times.

## Request smuggling

Rejected: a repeated or invalid `Content-Length`, any `Transfer-Encoding` other than a single `chunked`, `Transfer-Encoding` in HTTP/1.0 and HTTP/2, and header names with underscores (`Transfer_Encoding`).

There is one exception: `Content-Length` together with `Transfer-Encoding`. Pingora removes `Content-Length` before Rakitra WAF code sees the request, as RFC 9112 requires, and then closes the connection. The application receives one unambiguous request. All cases are in `tests/integration/smuggling.rs`.

## Body inspection

- A body with `Content-Length` is read and inspected in full before the upstream is contacted.
- A body without a known length (chunked, or HTTP/2 without `Content-Length`) is held in `request_body_filter`. The upstream has the headers already, but receives no byte of the body until inspection finishes. If the body is rejected, the connection is cut.
- Memory for all held bodies is capped by `proxy.body_memory_mb`. When it runs out, new requests with a body get a 503.

`Inspection::new` in `rakitra-engine` splits the request into fields. Each field has its decoded value (at most three layers) plus other readings of it: HTML and JavaScript escapes, and Base64 that contains text. A broken body is still inspected as text, and the `malformed_body` rule reports it.

Anything past `limits` is not inspected. That is why block mode rejects it (413, 414, 431, 415, or 400), while detect mode forwards and records it.

## Response inspection

This runs when a `data_leak` or `error_leak` rule exists. The start of a text response is held up to `limits.response_bytes`, and the upstream is asked not to compress it. The status may already have been sent when a leak is found. In that case the connection is cut without a body instead of showing the block page.

## Reload

`rakitra-waf reload` asks the server to read its file again. The new state (rules, certificates, pools) is built completely first and then swapped in one step. If anything fails, the old state stays active. Requests in progress finish with the old state. Changes to the proxy addresses and the `admin` section need a restart, and the command says so.

## Storage

`rakitra-control/src/store` uses SQLite (`storage.path`, readable only by its owner).

- **Requests do not wait.** `Recorder` copies the request into a queue (4096 entries, 32 MB). When the queue is full, entries are dropped and `doctor` shows how many. Masking and writing happen on another thread.
- **What is recorded:** every blocked or flagged request, and `sample_percent` of the rest. A body that is longer than `body_bytes`, contains a file, or cannot be masked reliably is not stored.
- **Masking is checked again.** The result is read back with the engine's parser. If a secret is still readable, the body is thrown away.
- **Size limit:** the oldest recordings are removed first, then the oldest events. Configuration history and exceptions are never removed.
- **Without a database the proxy still inspects requests.** Exceptions are not loaded, so the rules are stricter. IP, country, and ASN lists added through the panel or CLI are not loaded either, so what they denied can get in again. This is logged as an error. Denials that must always apply belong under `access` in the configuration file.

## Statistics

`Observer::finish` is called at the end of every request that reaches an application, including uninspected ones. `Recorder` adds them up in memory and writes them to the `statistics` table every second, per minute (kept for 3 days) and per hour (100 days). Long ranges use the hourly numbers.

- **Latency** is stored as a histogram with four steps per power of two, so periods can be added together. Percentiles are off by about 12% at most. *Inspection* is time in the engine. *Response time* runs from receiving the request headers to finishing the reply, including the upstream and the client's network. WebSocket has no response time.
- **4xx and 5xx errors** do not count blocked requests.
- **Categories, countries, IPs, paths, and rules** are counted from events, not from all requests, so they disappear together with the events. The list is reused for 20 times as long as it took to compute, so an open page does not load the server when there are very many events.
- **The change from the previous period** is shown only if that whole period was counted.
- **Audience** (`GET /api/v1/statistics/audience`) counts requests by country, status, browser, operating system, referring site, and page, per hour, for 31 days (`breakdowns` table). It is written every 10 seconds. An application can have at most 250 names of each kind in an hour, because visitors choose most of them; later ones are not counted. Unique IPs and visitors are HyperLogLog estimates with an error of about 3% (`sketches` table), so no addresses are stored for them. Query strings and the path of a referring page are never stored.
- **Live** (`GET /api/v1/statistics/live`) uses Server-Sent Events: one message per second from the last 60 seconds in memory. The server closes it after 60 seconds and the browser reconnects, so permissions are checked again. At most 32 streams at once.

Links from statistics to Events put their filter after `#`, which is not sent to the server and does not end up in logs.

## Configuration changes

The YAML file is the source of truth. `config apply` and `rollback` write it atomically, and refuse if the file holds changes that have not been loaded. The order is: validate, activate, write the file, save the version. If a step fails, the previous state is restored.

A version holds the YAML text and the exceptions active at that moment. A rollback creates a new version and does not bring back expired exceptions.

A change to one application takes the same route. `edit.rs` in `rakitra-rules` finds the keys in the YAML text and replaces only what changed, so comments stay. The result is parsed again and must match the request exactly. If it does not, for example because of a shared anchor, the change is rejected and the file is left alone. Every change carries a `revision`, so two people cannot overwrite each other.

Mode `off` set with `app mode` always has a time limit (30 days at most), stored in the `pauses` table. The limit is saved before the mode changes and is checked every 30 seconds, also after a restart. A `mode: off` written directly in the file has no time limit.

`compare.rs` in `rakitra-rules` finds changes that loosen protection (BR-01). The server refuses such a change without approval. `reload` is different: whoever edits the file on the server has already decided, so loosening is only shown as a warning.

## Adding applications

A profile (`profile.rs`) only produces ordinary rules in the YAML, with ids like `{application}-…`, `apps: [application]`, and mode `detect`. There is no link to the profile after that, so updating Rakitra WAF does not change rules already added. Deleting an application also deletes the rules that exist only for it.

`technology.rs` lists the names people search for, the profile of each, and the signs that give it away. The upstream test reads the headers and at most 128 KB of the page (2 seconds) to guess. The guess is only shown, and never chosen by itself.

The upstream test (`probe.rs`) connects with the same application settings as the proxy. Because it makes the server contact an address chosen by a user, it is for administrators only, goes into the audit log, and returns only a status, a time, or the reason for failure. The proxy's own address is refused because the request would loop.

The application check visits the proxy's own listener with the application's domain, so it works before DNS points to the server. Its sample attack is a GET to a random path with `<script>` in the query. In detect mode that request reaches the application.

An uploaded certificate is checked (it matches its key and has not expired) and then stored in the `tls` folder next to the database: folder 0700, files 0600. The file name includes the fingerprint and is never overwritten, so a rollback can still find the previous certificate. Old files are not deleted automatically. Private keys never appear in history, logs, or API responses.

## Block page

An application's `block_page` is assembled once, when the configuration is loaded. At block time only the ID is filled in. The known placeholders are fixed: `id`, `title`, `message`, `logo`, and `contact`. Anything else is rejected at validation, so rule details cannot appear (EZ-05). Custom HTML and JSON must contain `{{id}}`. Plain text is always escaped.

The logo is inlined into the page because the proxy has no other address to serve it from. Every blocked request gets the full page, so the logo and the HTML are each limited to 32 KB. An uploaded logo is stored in the `block` folder next to the database, named after its content. If the file is missing, the page is shown without a logo and a warning is raised. `status` applies only to requests treated as attacks; requests over a size limit still get a status such as 413.

The preview is rendered by the server and shown in an iframe with a CSP `sandbox`, because its HTML must not be able to use the panel. The content is sent as a form. That is why the panel uses `Referrer-Policy: same-origin`: with `no-referrer` the browser sends `Origin: null` and the origin check rejects it.

## Rules and access lists

Rules stay in the YAML and use the same change path (`edit_rule`). A new rule is accepted only in `detect` or `off` mode. A new `allow` rule goes to the top, because it only skips the rules after it. `expires` lasts until the end of that day in UTC and is checked by the engine on every request. The quick test (`trial.rs`) runs a single rule with the same engine, then each of its comparisons on its own.

IP, country, and ASN lists can come from two places:

| Source | Changed through | History |
|---|---|---|
| `access` in the YAML | The configuration file. Read-only in the panel | Configuration versions |
| The `access_entries` table | Panel and CLI, with an owner, reason, and expiry | Audit log. A rollback does not change it |

The database list is separate because it changes often, can hold thousands of entries (10,000 at most), and may be changed by an operator who has no rights to the configuration. The engine combines both. `allow` wins over every deny list, but the request is still inspected by the rules. IP lookup uses a hash table per prefix length, so it does not slow down as entries are added.

An uploaded GeoIP database is stored in the `geoip` folder next to the database, after it has been read and its type checked. If it cannot be activated, the previous file is put back.

## Accounts and permissions

The panel and the Unix socket serve the same API. The difference is how the caller is identified (`identify.rs`):

| Way in | Identified by | Permissions |
|---|---|---|
| Unix socket | UID from the operating system | Full. This person can also edit the configuration file |
| Panel or remote | Session cookie, 12 hours at most, or 1 hour without activity | According to role, optionally limited to applications. Then without everything that is about the whole server |
| Panel or remote | `Authorization: Bearer rkt_...` | According to the token's scopes, optionally limited to applications, never including accounts |

The name of a socket caller is written with the UID, such as "ana (uid 1000)". The name is only what the CLI claims; the UID cannot be faked.

- Every route names its permission with `only(scope, ...)` in `lib.rs`. The list of scopes and roles is in `access.rs`. A handler for data of one application also has to ask `Caller::sees`, `choose_app`, or `chosen_apps`. An empty list of applications means all, so names of deleted applications stay in the list of a person.
- The first administrator, invitations, and resets use the same flow: a one-time token valid for 24 hours, a password, then MFA. Resetting the last administrator is only possible through the socket.
- Passwords are stored as Argon2id. Tokens and sessions are stored only as hashes. The TOTP secret is stored as it is in the database, because it is needed to check codes. Protect the database file and its backups.
- After five failures, sign-in is delayed for 1 to 15 minutes. Unregistered addresses are treated the same way.
- A cookie request that changes something must come from the panel's own page (`Origin` equal to `Host`).

The audit log is in SQLite. Triggers refuse changes, and refuse deleting entries younger than 30 days. This stops changes through the application, not by someone who can write the database file.

## AI Advisor

`rakitra-control/src/advisor` answers "Was this a real visitor?", "What should I do first?", and "Can this rule start to block?" with a language model of an official provider ([plan](AI-ADVISOR.md)). It runs beside the proxy and is never part of a request.

- `ask.rs` runs one question in the background, at most one for each person, and stores the answer in the `advice` table with the rights that someone needs to read it.
- `provider/` has one file per company, with its fixed address. It only accepts text that `mask.rs` made.
- `check.rs` decides what of an answer is shown. What weakens protection depends on facts that we look up, not on the model.
- The panel, CLI, and TUI ask through the API, and then ask every second whether there is an answer. The words for verdicts and steps are in `rakitra-client` (`AdviceAnswer::title`, `AdviceStep::title`), and for the panel in `advisor.svelte.ts`.
- `tasks.rs` makes the list for "What should I do first?" and decides how urgent each task is. The model answers with task numbers, and `check.rs` puts urgent tasks back in front. A new problem in the security check needs a task there, and a test fails when it is missing.
- `ready.rs` says what "Can this rule start to block?" is about. `readiness` in `manager.rs` is the limit: `check.rs` turns a "yes" into "wait" when it says that it is too early.
- `look.rs` has the fixed list of questions. Before every one, it looks up again what the person may do. What that person may not see is answered as if it did not exist.
- `mask.rs` is the only file that can make a `Safe` or a `Masked`. New code can only send data through it, so forgetting to mask does not compile.
- What is not known to be harmless is replaced by its kind. A new kind of value has to be allowed there, not forbidden.

## AI chat

The chat ([plan](AI-ASSISTANT.md)) is in the same folder and uses the same `look.rs`, `mask.rs`, and `provider/`.

- `chat.rs` runs one message in the background, at most one for each person. A conversation remembers which rights and applications it needed (`chats.scopes`, `chats.apps`). Whoever lacks one of them can only delete it.
- `store/chat.rs` asks for the person in every query about a conversation. The texts are stored masked, with a list of who is who. `named` puts real names back for the owner.
- `Cloak::message` masks what someone types. `Cloak::again` masks old text once more before it is sent, because a name can be new since then.
- `chat_check.rs` checks the answer. It has no list of actions, because the chat has none.
- `FOR_CHAT` in `prompt.rs` lists the looks that only the chat has. The three questions of the Advisor were measured without them.

## Incidents and reports

An incident is a group of events of one visitor ([plan](AI-ASSISTANT.md)). An IPv6 visitor is a `/64` network.

- `manager/incidents.rs` runs beside the proxy. Every second it looks for stored events that belong to no incident yet (`events.stage IS NULL`), so requests and the storage of events never wait for it. After a restart it goes on where it stopped.
- `Meanings` decides the stage of an event from its rules. A new detector needs a stage there. CRS rules go by their number.
- `store/incidents.rs` keeps the counts per application and stage. The level is calculated from the counts that a person may see, so nobody can tell from it that there is more.
- With several servers and PostgreSQL, a lock lets one of them group at a time.
- `report/story.rs` has all the words of a report and makes one document of it. `pdf.rs`, `html.rs`, and `markdown.rs` only write that document down. Reports are made when someone asks, and are not stored. What a visitor sent is escaped, and the HTML file has no scripts and loads nothing.
- The words of a report are in `report/words/`, one file for each language. `letters.rs` puts the letters into a PDF: English and Indonesian use the fonts that every reader has, and the other languages a part of Noto Sans, which is in the program.

## Languages and times

- Everything is stored and sent in UTC. Only what a person reads is turned into their time: by the browser in the panel, and by `rakitra-client/src/text.rs` on the command line and in the TUI. A report gets `time_zone` and `language` with its request.
- Only the panel and its reports have other languages. In the panel, English texts are the keys (`t('Save')`), and `web/src/lib/languages/` has the translations. A language is only loaded when someone uses it. `tests/languages.test.ts` fails when a translation is missing.
- The server answers in English. The panel translates the sentences it knows (`said`), and shows others as they are. A new sentence of the server needs a line under `server` in each language file.

## Terminal interface

`rakitra-tui` uses the same API as the CLI, over the Unix socket or remote access. The audit log records it as `tui`, from the `x-rakitra-waf-interface` header.

- Screens form a stack (`app.rs`). Server replies arrive in the background, so keys always respond even when the server is slow.
- Every change goes through `Review`: try it first, show the differences and warnings, then apply. New screens must not skip it.
- An application draft remembers the version number it was opened with. If someone else changed the configuration first, the server rejects the draft.
- Text from requests has control characters removed before it is shown, so an attacker cannot send commands to an administrator's terminal.
- The terminal is also restored on panic, SIGTERM, and SIGHUP. YAML is edited in a temporary file readable only by its owner.

## Remote access

`admin.remote` opens a second address for the same API and panel (`remote.rs`), with TLS 1.2 or newer. Without that section no port is opened (SC-03).

- Only names in `names` are answered. Addresses outside `allow` are dropped before TLS starts.
- At most 256 connections, 32 per address. The handshake and the headers each have 10 seconds.
- Session cookies are marked `Secure`.
- A certificate from a file is checked every minute, so renewing it needs no restart. A broken new file is not used.
- A certificate made by the server is stored in `remote/panel.pem` next to the database, is valid for 10 years, and is made again when `names` changes.
- Opening access, or adding an address to `allow`, counts as loosening and needs approval.

The client (`rakitra-client`) checks the certificate before sending anything. With a fingerprint, only that certificate is accepted. Without one, the issuer must be trusted by the computer and the name must match. Fingerprints and sessions are stored in `~/.config/rakitra-waf/servers.json`, readable only by its owner. The audit log records the account, the IP address, and the client type (`cli` or `tui`) as reported by the client.

## Metrics, notifications, and syslog

All three are set in the `metrics`, `notifications`, and `syslog` sections and change without a restart.

- **Secrets live in their own files.** Bot tokens, webhook addresses, and the metrics token are written to `secrets/` next to the database with mode 0600, like certificate keys. The YAML only names the path, so secrets do not get into history, diffs, the audit log, or API responses. Error messages leave out the address and token.
- **Requests do not wait.** Metrics are added up from numbers the recorder already collects, at most once a second. Events are sent to syslog and notifications after masking, while they are written to the database. All of it uses bounded queues. What does not fit is dropped and counted.
- **Without a database** all three still work, but their settings can only be changed in the file.
- **Metrics** use their own port so Prometheus does not need to reach the panel. Any address other than loopback requires a token, and opening one counts as loosening. At most 16 connections, 10 seconds each. An API token with `events:read` can also read `/api/v1/metrics`, and sees only its own applications.
- **A spike** means at least 50 blocked requests in one minute, and at least 5 times the average of the previous hour. The state is checked every 5 seconds. The same thing is not reported again for `pause_minutes`, and certificates at most once a day.
- **Messages** are retried after 2, 10, and 30 seconds. Redirects are not followed. Telegram messages are sent without markup and Discord messages in a code block without mentions, because a visitor can choose the path.
- **Syslog** uses RFC 5424 with a length in front of every message (RFC 5425 and 6587), or one message per datagram over UDP. At most 5,000 messages wait while the server is down, and failed ones are sent again.

## Retention and export

- **Retention** is in the `storage` section, the masked names in `logging.mask`. Both change through the normal change path. Lowering an age or size limit counts as loosening, also through `apply`. The recorder removes old data within a minute afterwards.
- **Export** (`GET /api/v1/events/export` and `/api/v1/audit/export`) reads the database page by page and streams the output, so memory does not limit it. Events are ordered oldest first, audit entries newest first. Anything that arrives after the export starts is not included. At most 4 at once.
- **An interrupted export** is an error, not a shorter file. The CLI and TUI delete incomplete files.

## Backup and restore

- **Contents:** the configuration, a copy of the database (`VACUUM INTO`, so it is consistent at one moment), the `tls`, `secrets`, `geoip`, `block`, `remote`, and `acme` folders next to the database, and other files named in the configuration.
- **Format** (`backup/archive.rs`): gzip, encrypted with AES-256-GCM in 64 KB chunks with a key from scrypt. The chunk number and a last-chunk marker are in the nonce, so a removed, swapped, or cut chunk is detected.
- **Restore happens in two steps.** The backup is opened, checked, and placed in `restore/pending`. `run` applies it before opening anything. Existing files are moved to `before-restore-<time>/`. If it is interrupted, it is applied again at the next start.
- **Files outside the data folder** are never written by the service. Only `restore --external` writes them, and only ones that are missing and named in the restored configuration.
- **Permission:** `backup:write` (Admin). Whoever holds it can download every secret, encrypted with a passphrase that they can change themselves.

## Signed updates

- **Package** (`update/mod.rs`): a manifest (version, target, hash, notes), an ECDSA P-256 signature over the manifest, and the program in gzip. Nothing is unpacked before the signature is valid.
- **The public key** is built in at compile time (`RAKITRA_WAF_RELEASE_KEY`). It is never read from the configuration, because whoever picks the key picks what runs as the service.
- **Two steps.** The service only places a valid package in `updates/` next to the database. `ExecStartPre=+` runs `update install-staged` as `root`, which checks everything again, refuses a version that is not newer, and replaces the program. `root` writes nothing into folders owned by the service.
- **A rejected package** does not stop the start: the installed version keeps protecting.
- **Update checks** run only when someone asks. There is no telemetry.

## Exceptions and replay

An exception names a rule, a path, and usually one location such as `query:q`. The engine runs the rule again without that value, so attacks elsewhere still count. The engine checks expiry on every request, not through a scheduled task.

Replay runs recordings through two `Snapshot`s with the same engine, for 60 seconds at most. Only one runs at a time. If the client disconnects, the replay stops. Results can differ from real traffic for recordings without a body and for masked values. Response inspection is not included.

## Automatic certificates

`acme.rs` orders certificates with HTTP-01, stores them in `acme.storage` (readable only by its owner), and renews them when less than a third of their lifetime is left. A failure is retried after 5 minutes, then less and less often up to 12 hours, to stay within the issuer's limits.

## Multiple servers

- **The controller** (`cluster.role: controller`) serves no traffic. It compiles the configuration and packages it with its supporting files (certificates, GeoIP, lists, feeds, schemas, rules, plugins). The secrets folder is not included.
- **Nodes** poll over gRPC with mTLS, and only names in `cluster.nodes` are served. The last package is kept on disk, so a node can restart while the controller is down. Configuration changes are refused on a node.
- **Shared data:** events in PostgreSQL, rate limits in Redis. Both may go down: the proxy keeps inspecting, and limits are counted per node.

## Crates

| Crate | Responsibility | Status |
|---|---|---|
| `rakitra-engine` | Parsing, limits, evaluation, scoring, decoding, exceptions, and masking, without I/O | M3 |
| `rakitra-detect` | Attack and leak detectors | M2 |
| `rakitra-rules` | YAML format, validation, custom rules, comparison, compilation into a `Snapshot` | M3 |
| `rakitra-proxy` | Pingora data plane: TLS, ACME, upstreams, client IP, bodies, GeoIP | M2 |
| `rakitra-control` | Storage, replay, management, doctor, accounts, API, and the embedded web panel | Storage M3, accounts and panel partly M4 |
| `rakitra-client` | API client and shared data types | Unix socket and TLS |
| `rakitra-cli` | CLI commands | Partly M4 |
| `rakitra-tui` | Terminal interface on top of `rakitra-client` | Partly M4 |
| `rakitra-waf` | Binary, Lite mode | Early |
| `rakitra-bot` | See the crate documentation | Written (M5), not yet tested |
| `rakitra-seclang`, `-api` | SecLang and CRS; GraphQL, gRPC, WebSocket, OpenAPI | Written (M6), not yet tested |
| `rakitra-cluster`, `-plugin`, `-ebpf` | Node synchronization; WASM plugins; eBPF observation (the kernel program is in `ebpf/`) | Written (M7), not yet tested |

## Rules to keep

- **The engine does no I/O.** Replay (EZ-03) uses the same logic as live traffic.
- **Configuration is a snapshot.** A request uses the same snapshot from start to end. A new snapshot that fails to compile does not replace the active one.
- **Logs are masked.** Events record the location and parameter name, not the content. The access log includes the query after it passes through `Masker`: values with secret names, or that look like tokens, become `***`. Headers and bodies are not written to the log, only to recordings, after masking. Paths are not masked, so a token inside a path is recorded. Pingora's log does not include the query, see `request_summary` in `gateway.rs`.
- **The data plane does not depend on the control plane.** A failing socket or panel does not stop the proxy.
- **Without signing in, the panel only answers health, version, and the sign-in endpoints.** A new route must name its permission, and changes must go into the audit log.

## Known limits

- `admin.listen` accepts only loopback addresses, over HTTP. Other computers use `admin.remote` or an SSH tunnel.
- The panel certificate is not ordered through ACME. Point `certificate` and `key` at files that another tool renews.
- Sign-in delays are counted per account, so anyone who can reach the sign-in page can delay someone else's account. Existing sessions and the Unix socket are not affected. Limit this with `admin.remote.allow`.
- An export that is downloaded slowly holds up stopping the service until it finishes or the connection drops.
- Backups are stored on the same server and are not copied elsewhere. Their size does not count toward the database disk limit, and `before-restore-*` folders are not deleted automatically.
- Backups cannot be uploaded through the panel. For a file from another server, use `rakitra-waf restore`.
- A scheduled backup in progress holds up expiring exceptions and stopping the service until it finishes.
- Under systemd, a `backup.directory` outside `/var/lib/rakitra-waf` needs an extra `ReadWritePaths`.
- An update does not check that the new version runs. If it fails to start, go back with `rakitra-waf.previous update rollback`.
- With Docker, update by replacing the image, not with this feature.
- There is no automatic notice of new versions yet, and signed rule packages (DT-14) follow in M6.
- Statistics charts have a fixed retention (90 days for daily counts) that does not follow the retention settings.
- The metrics endpoint does not use TLS. Restrict its port in the firewall, or read it over a private network.
- Notifications and syslog do not support an outgoing proxy (`HTTPS_PROXY`).
- Waiting syslog messages and the notice list are lost when the service stops. When a TCP connection drops, the last message can be lost or sent twice. Events and the audit log stay in the database.
- Rakitra WAF cannot report that it is down itself. Watch it with `up` in Prometheus.
- Old secret files are not deleted automatically, so rollback keeps working. Revoke unused tokens in Telegram or Discord.
- Copying text from the TUI depends on the terminal supporting OSC 52.
- `doctor` runs on this server, so it cannot tell whether the firewall refuses connections from outside.
- `config apply` and `rollback` need write access to the configuration folder. In Docker the file is mounted read-only: edit the file, then `reload`.
- WebSocket messages are inspected only when `api.websocket` is set. The opening request is always inspected.
- Compressed bodies are supported for gzip and deflate only. Others count as over the limit.
- SSRF rules do no DNS lookups, so a domain name that points to an internal IP is not recognized.
- A response longer than `limits.response_bytes` is only inspected at the start.
- Detection runs on the network thread. A 1 MB text body holds it for about 20 to 40 ms.
- Certificates from files are read again on `reload`, not automatically when the file changes.
- The WordPress profile does not exempt the post editor. HTML from the editor can be taken for XSS by the base rules and needs an exception.
- ACME supports HTTP-01 only, so wildcard domains are not possible yet.
- Statistics points longer than an hour follow UTC hours, so daily points start at 00:00 UTC, not at your local midnight.
- Requests rejected before the application is known, such as an unknown domain, are not in the statistics.
- HTTP/2 from clients works over TLS only.
