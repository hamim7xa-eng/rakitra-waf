# API: backups

[Rakitra WAF documentation](../README.md) › [HTTP API](README.md)

A backup holds the configuration, the database, and the secrets, encrypted with your passphrase.

The same tasks in the [CLI](../tutorial/cli/backup-and-restore.md), the [TUI](../tutorial/tui/backup-and-restore.md), and the [web panel](../tutorial/web/backup-and-restore.md).

## List backups

```
GET /api/v1/backups
```

Permission: `backup:write`.

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/backups"
```

Example answer:

```json
{
  "schedule": "daily",
  "keep": 7,
  "passphrase_set": true,
  "directory": "/var/lib/rakitra-waf/backups",
  "files": [
    {
      "name": "rakitra-waf-20261229-174054-auto.rkbak",
      "time": 1798566055099,
      "bytes": 28690,
      "automatic": true
    }
  ],
  "pending": null,
  "error": null
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `directory` | text | Folder on the server with the backups. |
| `error` | text | Why the last backup did not work. |
| `files` | list of objects | The newest first. |
| `files[].automatic` | true or false | Made by the schedule. Only these are deleted by it. |
| `files[].bytes` | number | Size in bytes. |
| `files[].name` | text | Name. |
| `files[].time` | number | When it happened, in Unix milliseconds. |
| `keep` | number | Automatic backups that are kept. |
| `passphrase_set` | true or false | Whether a passphrase is set. |
| `pending` | object | A restore that waits for the next start. |
| `pending.apps` | number | How many applications the backup has. |
| `pending.missing` | list of texts | Files outside the data folder that are in the backup and are not on this server. |
| `pending.name` | text | Name. |
| `pending.time` | number | When the backup was made. |
| `pending.version` | text | Version of the program that made it. |
| `schedule` | `off` or `daily` or `weekly` | `off`, `daily`, or `weekly` |

Errors: `401` without a valid token or session, `403` without the permission.

## Make a backup now

Needs a passphrase, see the next call.

```
POST /api/v1/backups
```

Permission: `backup:write`.

```sh
curl -H "Authorization: Bearer $TOKEN" -X POST "$WAF/api/v1/backups"
```

Example answer:

```json
{
  "name": "rakitra-waf-20261229-174820.rkbak",
  "time": 1798566500630,
  "bytes": 35278,
  "automatic": false
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `automatic` | true or false | Made by the schedule. Only these are deleted by it. |
| `bytes` | number | Size in bytes. |
| `name` | text | Name. |
| `time` | number | When it happened, in Unix milliseconds. |

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now, `429` while another backup is being made.

## Change the schedule and passphrase

```
POST /api/v1/backups/settings
```

Permission: `backup:write`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `accept_loosening` | true or false | required | Also accept changes that weaken protection. Without it the call answers 409 when there are any. |
| `dry_run` | true or false | required | Only show the effect. Nothing changes. |
| `keep` | number | required | How many automatic backups to keep. |
| `passphrase` | text | optional | Absent to keep the present one. Backups that exist keep theirs. |
| `schedule` | `off` or `daily` or `weekly` | required | `off`, `daily`, or `weekly` |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{"schedule": "weekly", "keep": 4, "accept_loosening": false, "dry_run": true}' \
  "$WAF/api/v1/backups/settings"
```

Example answer:

```json
{
  "applied": false,
  "version": null,
  "diff": "--- active\n+++ new\n@@ -112,7 +112,8 @@\n   mask: [national_id]\n backup:\n   passphrase_file: /var/lib/rakitra-waf/secrets/backup-0784da8937706433\n-  schedule: daily\n+  schedule: weekly\n+  keep: 4\n notifications:\n   every_block: true\n   pause_minutes: 30\n",
  "loosened": [],
  "warnings": []
}
```

The answer is a [plan](README.md#plans-and-dry-runs).

Errors: `401` without a valid token or session, `403` without the permission, `409` when the change weakens protection and `accept_loosening` is not `true`, `422` when a value is not valid or the action is not possible now.

Leave `passphrase` out to keep the current one. Without the passphrase, nobody can open a backup, not even you. A new passphrase only counts for backups made from then on.

## Download a backup

```
GET /api/v1/backups/{name}/download
```

Permission: `backup:write`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `name` | path | text | yes | Name of the backup. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  -o rakitra-waf-20261229-174054-auto.rkbak \
  "$WAF/api/v1/backups/rakitra-waf-20261229-174054-auto.rkbak/download"
```

The answer is the encrypted file itself.

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it.

## Restore a backup

The server checks the passphrase and the content, and keeps the restore ready. Nothing changes until you restart the service.

```
POST /api/v1/backups/{name}/restore
```

Permission: `backup:write`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `name` | path | text | yes | Name of the backup. |

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `passphrase` | text | required | Passphrase the backup was made with. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{"passphrase": "YOUR_PASSPHRASE"}' \
  "$WAF/api/v1/backups/rakitra-waf-20261229-174054-auto.rkbak/restore"
```

Example answer:

```json
{
  "name": "rakitra-waf-20261229-174054-auto.rkbak",
  "time": 1798566054983,
  "version": "0.1.0-alpha.0",
  "apps": 2,
  "missing": []
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `apps` | number | How many applications the backup has. |
| `missing` | list of texts | Files outside the data folder that are in the backup and are not on this server. |
| `name` | text | Name. |
| `time` | number | When the backup was made. |
| `version` | text | Version of the program that made it. |

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `422` when a value is not valid or the action is not possible now.

`missing` lists files outside the data folder that the backup knows about and this server does not have, such as certificates.

## Cancel a restore

```
POST /api/v1/backups/cancel-restore
```

Permission: `backup:write`.

```sh
curl -H "Authorization: Bearer $TOKEN" -X POST "$WAF/api/v1/backups/cancel-restore"
```

Example answer:

```json
{"message": "Restore cancelled. Nothing changed."}
```

The answer has one field, `message`, with a sentence that says what happened.

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now.

## Delete a backup

```
POST /api/v1/backups/{name}/remove
```

Permission: `backup:write`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `name` | path | text | yes | Name of the backup. |

```sh
curl -H "Authorization: Bearer $TOKEN" -X POST "$WAF/api/v1/backups/rakitra-waf-20261229-174054-auto.rkbak/remove"
```

Example answer:

```json
{"message": "rakitra-waf-20261229-174054-auto.rkbak deleted."}
```

The answer has one field, `message`, with a sentence that says what happened.

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `422` when a value is not valid or the action is not possible now.

---

Previous: [API: data and audit log](data-and-audit.md) · Next: [API: updates](updates.md)
