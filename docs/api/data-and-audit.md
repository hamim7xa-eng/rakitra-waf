# API: data and audit log

[Rakitra WAF documentation](../README.md) › [HTTP API](README.md)

How long data is kept, and who changed what.

The same tasks for data in the [CLI](../tutorial/cli/data-and-privacy.md), the [TUI](../tutorial/tui/data-and-privacy.md), and the [web panel](../tutorial/web/data-and-privacy.md).

## Get retention and size

```
GET /api/v1/data
```

Permission: `config:read`.

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/data"
```

Example answer:

```json
{
  "settings": {
    "event_days": 30,
    "recording": true,
    "recording_days": 7,
    "sample_percent": 100,
    "audit_days": 365,
    "max_mb": 1024,
    "mask": ["national_id"]
  },
  "bytes": 393216,
  "events": 25,
  "recordings": 49,
  "audit_entries": 96
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `audit_entries` | number | How many audit entries are stored. |
| `bytes` | number | Size in bytes. |
| `events` | number | How many events. |
| `recordings` | number | How many recordings are stored. |
| `settings` | object | The settings. |
| `settings.audit_days` | number | Days to keep the audit log, at least 30. |
| `settings.event_days` | number | Days to keep events. |
| `settings.mask` | list of texts | Names whose values are masked in addition to the built-in ones. |
| `settings.max_mb` | number | The oldest recordings and events are deleted once the database is larger than this. |
| `settings.recording` | true or false | Whether requests are recorded for replay. |
| `settings.recording_days` | number | Days to keep recordings. |
| `settings.sample_percent` | number | Share of ordinary requests that are recorded. |

Errors: `401` without a valid token or session, `403` without the permission.

## Change retention

Send all settings, not only the ones you change.

```
POST /api/v1/data
```

Permission: `config:write`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `accept_loosening` | true or false | required | Also accept changes that weaken protection. Without it the call answers 409 when there are any. |
| `dry_run` | true or false | required | Only show the effect. Nothing changes. |
| `settings` | object | required | The settings. |
| `settings.audit_days` | number | required | Days to keep the audit log, at least 30. |
| `settings.event_days` | number | required | Days to keep events. |
| `settings.mask` | list of texts | required | Names whose values are masked in addition to the built-in ones. |
| `settings.max_mb` | number | required | The oldest recordings and events are deleted once the database is larger than this. |
| `settings.recording` | true or false | required | Whether requests are recorded for replay. |
| `settings.recording_days` | number | required | Days to keep recordings. |
| `settings.sample_percent` | number | required | Share of ordinary requests that are recorded. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{
    "settings": {
      "event_days": 60,
      "recording": true,
      "recording_days": 7,
      "sample_percent": 100,
      "audit_days": 365,
      "max_mb": 1024,
      "mask": ["national_id"]
    },
    "accept_loosening": false,
    "dry_run": true
  }' \
  "$WAF/api/v1/data"
```

Example answer:

```json
{
  "applied": false,
  "version": null,
  "diff": "--- active\n+++ new\n@@ -87,6 +87,7 @@\n   path: /var/lib/rakitra-waf/rakitra-waf.db\n   recording:\n     sample_percent: 100\n+  event_days: 60\n \n apps:\n   - name: blog\n",
  "loosened": [],
  "warnings": []
}
```

The answer is a [plan](README.md#plans-and-dry-runs).

Errors: `401` without a valid token or session, `403` without the permission, `409` when the change weakens protection and `accept_loosening` is not `true`, `422` when a value is not valid or the action is not possible now.

Keeping data for a shorter time counts as weakening, because older events and entries are deleted.

## Search the audit log

The newest entries come first. To get older ones, send the `number` of the last entry you have as `before`.

```
POST /api/v1/audit/search
```

Permission: `audit:read`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `action` | text | optional | The start of the action, such as `user.`. |
| `actor` | text | optional | Only changes by this person or token. |
| `before` | number | optional | Only entries before the one with this number. |
| `limit` | number | optional | Largest number of results. |
| `since_hours` | number | optional | Only the last so many hours. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{"action": "config", "since_hours": 24, "limit": 2}' \
  "$WAF/api/v1/audit/search"
```

Example answer:

```json
[
  {
    "number": 58,
    "time": 1798566050662,
    "actor": "alex (uid 1000)",
    "interface": "cli",
    "action": "config.apply",
    "object": "Stricter",
    "address": "local",
    "result": "ok",
    "detail": "version 27"
  },
  {
    "number": 57,
    "time": 1798566050593,
    "actor": "alex (uid 1000)",
    "interface": "cli",
    "action": "config.reload",
    "object": "from file",
    "address": "local",
    "result": "ok",
    "detail": ""
  }
]
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `action` | text | For example `config.apply`. |
| `actor` | text | Who made the change. |
| `address` | text | IP address, or `local` for the Unix socket. |
| `detail` | text | More about the result, in the language of the user. |
| `interface` | text | `web`, `cli`, `tui`, `api` or `system`. |
| `number` | number | Number of the entry. |
| `object` | text | What was changed. |
| `result` | text | `ok`, `refused` or `denied`. |
| `time` | number | When it happened, in Unix milliseconds. |

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now.

`action` is the start of a name, so `config` finds `config.apply` and `config.reload`.

## Export the audit log

Each line is one JSON object.

```
GET /api/v1/audit/export
```

Permission: `audit:read`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `actor` | query | text | no | Only changes by this person or token. |
| `action` | query | text | no | Start of the name of an action, e.g. `config`. |
| `since_hours` | query | number | no | Only the last so many hours. |

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/audit/export?action=config&since_hours=24"
```

Example answer:

```json
{"number":58,"time":1798566050662,"actor":"alex (uid 1000)","interface":"cli","action":"config.apply","object":"Stricter","address":"local","result":"ok","detail":"version 27"}
{"number":57,"time":1798566050593,"actor":"alex (uid 1000)","interface":"cli","action":"config.reload","object":"from file","address":"local","result":"ok","detail":""}

```

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now, `429` while too many exports are running.

---

Previous: [API: integrations](integrations.md) · Next: [API: backups](backups.md)
