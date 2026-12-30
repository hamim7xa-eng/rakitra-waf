# API: configuration

[Rakitra WAF documentation](../README.md) › [HTTP API](README.md)

The whole configuration file and its history. Every change through the CLI, TUI, panel, or API makes a new version.

The same tasks in the [CLI](../tutorial/cli/configuration-and-history.md), the [TUI](../tutorial/tui/configuration-and-history.md), and the [web panel](../tutorial/web/configuration-and-history.md).

## Reload the file

Use this after you edit the file with an editor. When the file has a mistake, the call fails and the current configuration stays active.

```
POST /api/v1/config/reload
```

Permission: `config:write`.

```sh
curl -H "Authorization: Bearer $TOKEN" -X POST "$WAF/api/v1/config/reload"
```

Example answer:

```json
{"apps": 2, "warnings": []}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `apps` | number | How many applications are protected now. |
| `warnings` | list of texts | Problems that did not prevent the new configuration from being used. |

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now.

## Apply a new file

Checks a whole configuration file, writes it to disk, and uses it. The example uses `jq` to put the file in JSON.

```
POST /api/v1/config/apply
```

Permission: `config:write`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `accept_loosening` | true or false | `false` | Needed when the change protects less (BR-01). |
| `dry_run` | true or false | `false` | Only show what would change. |
| `note` | text | optional | Note for the history. |
| `yaml` | text | optional | The whole new configuration file as text. |

```sh
jq -n --rawfile yaml new.yaml '{yaml: $yaml, note: "New limits", dry_run: true}' |
  curl -H "Authorization: Bearer $TOKEN" --json @- "$WAF/api/v1/config/apply"
```

Example answer:

```json
{
  "applied": false,
  "version": null,
  "diff": "--- active\n+++ new\n@@ -100,12 +100,6 @@\n     client_ip:\n       trusted_proxies: [\"127.0.0.0/8\"]\n     mode: block\n-    api:\n-      schema:\n-        learn: true\n-        mode: detect\n-    login_protection:\n-      - { name: login, path: /login, attempts: 3, failure_status: [401, 403], lock_seconds: 900, methods: [POST], mode: block, seconds: 600 }\n geoip:\n   country: /var/lib/rakitra-waf/geoip/country.mmdb\n logging:\n@@ -116,4 +110,5 @@\n notifications:\n   every_block: true\n   pause_minutes: 30\n-exception 1: shop GET /checkout rules traversal-001 in query:note, until 2027-01-12 17:48 UTC\n+exception 2: shop POST /admin/articles/* rules xss-001 in body:content, until 2027-01-28 17:40 UTC\n+exception 1: shop GET /checkout rules traversal-001 in query:note, until 2027-01-28 17:40 UTC\n",
  "loosened": [
    "application shop: login protection login was loosened",
    "exception 2 is active again",
    "exception 1 lasts longer"
  ],
  "warnings": []
}
```

The answer is a [plan](README.md#plans-and-dry-runs).

Errors: `401` without a valid token or session, `403` without the permission, `409` when the change weakens protection and `accept_loosening` is not `true`, `422` when a value is not valid or the action is not possible now.

## List versions

```
GET /api/v1/config/versions
```

Permission: `config:read`.

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/config/versions"
```

Example answer, shortened:

```json
[
  {"id": 31, "time": 1798566500339, "actor": "uid 1000", "note": "revoked exception 2"},
  {"id": 30, "time": 1798566500319, "actor": "uid 1000", "note": "changed the expiry of exception 1"},
  "..."
]
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `actor` | text | Who made the change. |
| `id` | number | ID of this item. |
| `note` | text | Note for the history. |
| `time` | number | When it happened, in Unix milliseconds. |

Errors: `401` without a valid token or session, `403` without the permission.

## Get one version

```
GET /api/v1/config/versions/{id}
```

Permission: `config:read`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | number | yes | ID of the item. |

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/config/versions/2"
```

Example answer, shortened:

```json
{
  "version": {
    "id": 2,
    "time": 1798565995151,
    "actor": "alex (uid 1000)",
    "note": "added application blog"
  },
  "yaml": "# Rakitra WAF configuration. Copied to /etc/rakitra-waf/ when the package is first installed.\n# The easiest way to add an application is the panel or `rakitra-waf app add`.\n# Full example: /usr/share/doc/rakitra-waf/example.yaml\n# Check: rakitra-waf config check\nversion: 1\n\nproxy:\n  listen: [\"127.0.0.1:80\"]\n  listen_tls: [\"127.0.0.1:443\"]\n\nadmin:\n  socket: /run/rakitra-waf/admin.sock\n  # The web panel can only be opened from this server. See admin.remote in the example.\n  listen: 127.0.0.1:9180\n\n# Attack detectors. Without this list, no attack is recognized.\n# An application in detect mode only records, block mode rejects.\nrules:\n  - { id: sqli-001, name: SQL and NoSQL injection, detector: sql_injection, mode: block }\n  - { id: xss-001, name: Cross-site scripting, detector: xss, mode: block }\n…",
  "exceptions": []
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `exceptions` | list of texts | Exceptions that were active, one per line. |
| `version` | object | Number, time, author, and note of the version. |
| `version.actor` | text | Who made the change. |
| `version.id` | number | ID of this item. |
| `version.note` | text | Note for the history. |
| `version.time` | number | When it happened, in Unix milliseconds. |
| `yaml` | text | The configuration as text. |

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it.

## Go back to a version

The old content becomes a new version, so the history stays complete.

```
POST /api/v1/config/rollback
```

Permission: `config:write`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `accept_loosening` | true or false | `false` | Also accept changes that weaken protection. Without it the call answers 409 when there are any. |
| `dry_run` | true or false | `false` | Only show the effect. Nothing changes. |
| `version` | number | `0` | Number of the version to go back to. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{"version": 27, "dry_run": true}' \
  "$WAF/api/v1/config/rollback"
```

Example answer:

```json
{
  "applied": false,
  "version": null,
  "diff": "--- active\n+++ new\n@@ -100,12 +100,6 @@\n     client_ip:\n       trusted_proxies: [\"127.0.0.0/8\"]\n     mode: block\n-    api:\n-      schema:\n-        learn: true\n-        mode: detect\n-    login_protection:\n-      - { name: login, path: /login, attempts: 3, failure_status: [401, 403], lock_seconds: 900, methods: [POST], mode: block, seconds: 600 }\n geoip:\n   country: /var/lib/rakitra-waf/geoip/country.mmdb\n logging:\n@@ -116,4 +110,5 @@\n notifications:\n   every_block: true\n   pause_minutes: 30\n-exception 1: shop GET /checkout rules traversal-001 in query:note, until 2027-01-12 17:48 UTC\n+exception 2: shop POST /admin/articles/* rules xss-001 in body:content, until 2027-01-28 17:40 UTC\n+exception 1: shop GET /checkout rules traversal-001 in query:note, until 2027-01-28 17:40 UTC\n",
  "loosened": [
    "application shop: login protection login was loosened",
    "exception 2 is active again",
    "exception 1 lasts longer"
  ],
  "warnings": []
}
```

The answer is a [plan](README.md#plans-and-dry-runs).

Errors: `401` without a valid token or session, `403` without the permission, `409` when the change weakens protection and `accept_loosening` is not `true`, `422` when a value is not valid or the action is not possible now.

---

Previous: [API: updates](updates.md) · Next: [API: server](server.md)
