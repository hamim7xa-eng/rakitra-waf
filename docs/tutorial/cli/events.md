# Events in the CLI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [CLI tutorial](README.md)

An event is a request that matched a rule. The commands start with `rakitra-waf events`. The same topic for the [TUI](../tui/events.md) and the [web panel](../web/events.md).

## A customer was blocked

A customer sees a block page with the ID `RKT-6821-082E` and calls you.

1. Look up the ID:

   ```sh
   rakitra-waf events show RKT-6821-082E
   ```

2. Read the part under "Why". It names the rule, and which part of the request matched.
3. If it was an attack, you are done. If the customer did something normal, [report it and make an exception](false-positives-and-exceptions.md).

## events list

Shows events, the newest first.

```
rakitra-waf events list [OPTIONS]
```

| Argument or option | Default | Meaning |
|---|---|---|
| `--app <APP>` | not set | Only this application. |
| `--rule <RULE>` | not set | Rule ID. |
| `--category <CATEGORY>` | not set | Attack category, e.g. sql_injection or xss. |
| `--client <CLIENT>` | not set | Client IP address. |
| `--country <COUNTRY>` | not set | Country of the client, two letters, e.g. ID. |
| `--action <ACTION>` | not set | Only requests that were blocked, or only those that were recorded. One of `blocked`, `flagged` |
| `--incident <INCIDENT>` | not set | Only events of this incident, e.g. INC-7F3A-91C2-04BD. |
| `--since <SINCE>` | not set | Time range, e.g. 12h or 7d. |
| `--limit <LIMIT>` | `50` | Largest number of events to show. |

```console
$ rakitra-waf events list --app shop --limit 8
2026-12-30 00:40 +07:00  RKT-6821-082E  ✕ blocked  203.0.113.9  shop  POST /upload  webshell-001 (file:file), upload-001 (filename:file)
2026-12-30 00:40 +07:00  RKT-A88C-9FB2  ✕ blocked  203.0.113.9  shop  GET /search  xss-001 (query:q)
2026-12-30 00:40 +07:00  RKT-75F5-23C0  ✕ blocked  203.0.113.9  shop  GET /ping  rce-001 (query:host), traversal-001 (query:host)
2026-12-30 00:40 +07:00  RKT-8B70-59A5  ✕ blocked  203.0.113.9  shop  GET /search  sqli-001 (query:q)
2026-12-30 00:40 +07:00  RKT-2F52-B997  ✕ blocked  203.0.113.9  shop  GET /search  sqli-001 (query:q)
2026-12-30 00:40 +07:00  RKT-F0CD-A70E  ✕ blocked  203.0.113.9  shop  GET /.git/config  traversal-001 (path), shop-secret-files (path)
2026-12-30 00:40 +07:00  RKT-7BC1-3ADB  ✕ blocked  203.0.113.9  shop  GET /.env  traversal-001 (path), shop-secret-files (path)
2026-12-30 00:40 +07:00  RKT-15CC-2900  ◐ flagged  203.0.113.9  shop  GET /download  traversal-001 (query:file)
```

The columns are the time, the event ID, what happened, the address of the visitor, the application, the request, and the rules that matched. The part between parentheses is where they matched: `query:q` is the parameter `q` in the address, `body:email` a field in the body, `path` the address itself, and `file:file` an uploaded file.

`✕ blocked` was refused. `◐ flagged` was recorded and still reached your application.

Options can be combined. All of them must fit:

```console
$ rakitra-waf events list --client 203.0.113.9 --action blocked --since 24h
2026-12-30 00:40 +07:00  RKT-6821-082E  ✕ blocked  203.0.113.9  shop  POST /upload  webshell-001 (file:file), upload-001 (filename:file)
2026-12-30 00:40 +07:00  RKT-A88C-9FB2  ✕ blocked  203.0.113.9  shop  GET /search  xss-001 (query:q)
2026-12-30 00:40 +07:00  RKT-75F5-23C0  ✕ blocked  203.0.113.9  shop  GET /ping  rce-001 (query:host), traversal-001 (query:host)
2026-12-30 00:40 +07:00  RKT-8B70-59A5  ✕ blocked  203.0.113.9  shop  GET /search  sqli-001 (query:q)
2026-12-30 00:40 +07:00  RKT-2F52-B997  ✕ blocked  203.0.113.9  shop  GET /search  sqli-001 (query:q)
2026-12-30 00:40 +07:00  RKT-F0CD-A70E  ✕ blocked  203.0.113.9  shop  GET /.git/config  traversal-001 (path), shop-secret-files (path)
2026-12-30 00:40 +07:00  RKT-7BC1-3ADB  ✕ blocked  203.0.113.9  shop  GET /.env  traversal-001 (path), shop-secret-files (path)
```

More examples:

```sh
rakitra-waf events list --category sql_injection --since 7d
rakitra-waf events list --rule sqli-001
rakitra-waf events list --country ID --app shop
rakitra-waf events list --incident INC-F8DF-C00C-F21D
```

The categories are `sql_injection`, `xss`, `command_injection`, `path_traversal`, `ssrf`, `xxe`, `ldap_injection`, `xpath_injection`, `crlf`, `webshell`, `upload`, `malformed_body`, `data_leak`, and `error_leak`. Your own rules are `custom`.

When nothing fits, the answer is `No events.`

## events show

Explains one event: what happened, why, and what the visitor sent.

```
rakitra-waf events show [OPTIONS] <ID>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<ID>` | required | ID from the block page, e.g. RKT-7F3A-91C2. |

```console
$ rakitra-waf events show RKT-6821-082E
RKT-6821-082E  blocked with status 403
Time         2026-12-30 00:40 +07:00
Application  shop
Client       203.0.113.9
Request      POST /upload
Score        10 of a limit of 5

Why
  webshell-001  Webshells and backdoors
    File uploads or opens a webshell.
  upload-001  Dangerous uploads
    File name is a file type that is not allowed.

Recorded request, secret data masked
  POST /upload
  host: shop.example.com
  user-agent: Mozilla/5.0
  accept: */*
  x-forwarded-for: 203.0.113.9
  content-length: 235
  content-type: multipart/form-data; boundary=REDACTED

  REDACTED\r
  Content-Disposition: form-data; name="file"; filename="shell.php"\r
  Content-Type: application/x-php\r
  \r
  <?php system($_GET["c"]); ?>
  \r
  REDACTED\r
```

The score is the sum of the rules that matched. "10 of a limit of 5" means that two rules with 5 points matched, and 5 was enough to block.

`REDACTED` replaces values that may be secret. In the reason, `»` and `«` show which part of the value matched:

```console
$ rakitra-waf events show RKT-B31C-CCF1
RKT-B31C-CCF1  flagged, not blocked
Time         2026-12-30 00:40 +07:00
Application  shop
Client       192.0.2.21
Request      GET /checkout
Score        5 of a limit of 5

Why
  traversal-001  Path traversal
    Parameter "note" points to a file outside the intended folder.
    »../«gate left side/../etc

Recorded request, secret data masked
  GET /checkout?note=../gate%20left%20side/../etc
  host: shop.example.com
  user-agent: Mozilla/5.0
  accept: */*
  x-forwarded-for: 192.0.2.21
```

`--json` gives the same data for a program. An ID that does not exist, or that is older than the [retention](data-and-privacy.md), gives:

```console
$ rakitra-waf events show RKT-0000-0000
Failed: there is no event RKT-0000-0000
```

## events tail

Shows new events as they happen, until you press Ctrl+C. Keep it open while you test a change.

```
rakitra-waf events tail [OPTIONS]
```

| Argument or option | Default | Meaning |
|---|---|---|
| `--app <APP>` | not set | Only this application. |
| `--rule <RULE>` | not set | Rule ID. |
| `--category <CATEGORY>` | not set | Attack category, e.g. sql_injection or xss. |
| `--client <CLIENT>` | not set | Client IP address. |
| `--country <COUNTRY>` | not set | Country of the client, two letters, e.g. ID. |
| `--action <ACTION>` | not set | Only requests that were blocked, or only those that were recorded. One of `blocked`, `flagged` |
| `--incident <INCIDENT>` | not set | Only events of this incident, e.g. INC-7F3A-91C2-04BD. |

```console
$ rakitra-waf events tail --app shop
2026-12-30 00:40 +07:00  RKT-15CC-2900  ◐ flagged  203.0.113.9  shop  GET /download  traversal-001 (query:file)
2026-12-30 00:40 +07:00  RKT-7BC1-3ADB  ✕ blocked  203.0.113.9  shop  GET /.env  traversal-001 (path), shop-secret-files (path)
```

With `--json`, each line is one event, so another program can read along:

```sh
rakitra-waf events tail --action blocked --json | jq -r '.client'
```

## events export

Writes all events that fit to a file. Each line is one event as JSON, a format that is called JSON Lines.

```
rakitra-waf events export [OPTIONS] --output <OUTPUT>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `-o, --output <OUTPUT>` | required | A new file, or - for stdout. |
| `--app <APP>` | not set | Only this application. |
| `--rule <RULE>` | not set | Rule ID. |
| `--category <CATEGORY>` | not set | Attack category, e.g. sql_injection or xss. |
| `--client <CLIENT>` | not set | Client IP address. |
| `--country <COUNTRY>` | not set | Country of the client, two letters, e.g. ID. |
| `--action <ACTION>` | not set | Only requests that were blocked, or only those that were recorded. One of `blocked`, `flagged` |
| `--incident <INCIDENT>` | not set | Only events of this incident, e.g. INC-7F3A-91C2-04BD. |
| `--since <SINCE>` | not set | Time range, e.g. 12h or 7d. |

```console
$ rakitra-waf events export --since 7d --output events.jsonl
✓ Events written: 19, to events.jsonl
```

The export does not overwrite a file:

```console
$ rakitra-waf events export --since 7d --output events.jsonl
Failed: cannot create events.jsonl: File exists (os error 17)
```

Use `-` to send it to another program. This counts the events of each address:

```sh
rakitra-waf events export --since 7d --output - | jq -r .client | sort | uniq -c | sort -rn
```

The file has addresses of visitors. Only you can read it at first, and you decide who else gets it. An export is written to the [audit log](users-tokens-and-audit.md#audit).

---

Previous: [API protection in the CLI](api-protection.md) · Next: [Incidents in the CLI](incidents.md)
