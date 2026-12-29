# API: integrations

[Rakitra WAF documentation](../README.md) › [HTTP API](README.md)

Metrics for Prometheus, notifications, and syslog. The settings are explained in [Integrations](../configuration/integrations.md).

The same tasks in the [CLI](../tutorial/cli/notifications-metrics-and-syslog.md), the [TUI](../tutorial/tui/notifications-metrics-and-syslog.md), and the [web panel](../tutorial/web/notifications-metrics-and-syslog.md).

## Get settings and state

Tokens and webhook addresses are never in the answer.

```
GET /api/v1/integrations
```

Permission: `config:read`.

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/integrations"
```

Example answer:

```json
{
  "metrics": null,
  "notifications": {
    "telegram": null,
    "discord": null,
    "webhook": null,
    "block_spikes": true,
    "upstreams": true,
    "certificates": true,
    "every_block": true,
    "pause_minutes": 30
  },
  "syslog": null
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `metrics` | object | Absent while they are switched off. |
| `metrics.error` | text | What is wrong, when something is. |
| `metrics.listen` | text | IP address and port. |
| `metrics.listening` | true or false | Whether the address is open now. |
| `metrics.token` | true or false | Whether a token is needed. |
| `notifications` | object | Settings and state of the notifications. |
| `notifications.block_spikes` | true or false | Many more blocked requests than usual. |
| `notifications.certificates` | true or false | Whether problems with certificates are reported. |
| `notifications.discord` | object | The Discord channel. |
| `notifications.discord.server` | text | The address without its path, which is a secret. Absent when it cannot be read. |
| `notifications.discord.status` | object | State of the channel. |
| `notifications.every_block` | true or false | Whether every blocked request is reported. |
| `notifications.pause_minutes` | number | Minutes between two messages about the same thing. |
| `notifications.telegram` | object | The Telegram channel. |
| `notifications.telegram.chat_id` | text | Telegram chat ID, or `@channel_name` |
| `notifications.telegram.status` | object | State of the channel. |
| `notifications.upstreams` | true or false | Whether an upstream that goes down or comes back is reported. |
| `notifications.webhook` | object | The webhook channel. |
| `notifications.webhook.server` | text | The address without its path, which is a secret. Absent when it cannot be read. |
| `notifications.webhook.status` | object | State of the channel. |
| `syslog` | object | Absent while it is switched off. |
| `syslog.address` | text | `host:port` |
| `syslog.ca` | text | File on the server with the authority to trust. |
| `syslog.format` | `json` or `cef` | How messages are written. |
| `syslog.protocol` | `tls` or `tcp` or `udp` | `tls`, `tcp`, or `udp` |
| `syslog.status` | object | State of the channel. |
| `syslog.status.connected` | true or false | Whether there is a connection now. |
| `syslog.status.dropped` | number | Messages that did not fit in the queue. |
| `syslog.status.error` | text | What is wrong, when something is. |
| `syslog.status.sent` | number | Messages sent since the start. |
| `syslog.status.waiting` | number | Messages that still have to be sent. |

Errors: `401` without a valid token or session, `403` without the permission.

## Set up the metrics endpoint

`token` is `keep`, `new`, or `none`. With `new`, the answer of the real call has the token once.

```
POST /api/v1/integrations/metrics
```

Permission: `config:write`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `accept_loosening` | true or false | optional | Also accept changes that weaken protection. Without it the call answers 409 when there are any. |
| `dry_run` | true or false | optional | Only show what would change. |
| `enabled` | true or false | required | Whether the endpoint is open. |
| `listen` | text | required | IP address and port. |
| `token` | text | required | `keep`, `new` or `none`. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{"enabled": true, "listen": "127.0.0.1:9100", "token": "new", "dry_run": true}' \
  "$WAF/api/v1/integrations/metrics"
```

Example answer:

```json
{
  "plan": {
    "applied": false,
    "version": null,
    "diff": "--- active\n+++ new\n@@ -116,4 +116,6 @@\n notifications:\n   every_block: true\n   pause_minutes: 30\n+metrics:\n+  token_file: /var/lib/rakitra-waf/secrets/metrics-f467be78edb334c3\n exception 1: shop GET /checkout rules traversal-001 in query:note, until 2027-01-12 17:48 UTC\n",
    "loosened": [],
    "warnings": []
  },
  "token": null
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `plan` | object | The change, as a plan. |
| `plan.applied` | true or false | Whether the change was made. `false` for a dry run. |
| `plan.diff` | text | Unified diff. Empty when nothing changes. |
| `plan.loosened` | list of texts | How it protects less, in the language of the user. |
| `plan.version` | number | The new version. |
| `plan.warnings` | list of texts | Things to know before you continue. |
| `token` | text | A new token. It cannot be read again. |

Errors: `401` without a valid token or session, `403` without the permission, `409` when the change weakens protection and `accept_loosening` is not `true`, `422` when a value is not valid or the action is not possible now.

## Set up notifications

Send the complete settings each time. A channel that you leave out is removed. To keep a channel without knowing its secret, send it without the secret: `"discord": {}`, `"webhook": {}`, or `"telegram": {"chat_id": "-1001234567890"}`.

```
POST /api/v1/integrations/notifications
```

Permission: `config:write`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `accept_loosening` | true or false | optional | Also accept changes that weaken protection. Without it the call answers 409 when there are any. |
| `block_spikes` | true or false | required | Whether a spike in blocked requests is reported. |
| `certificates` | true or false | required | Whether problems with certificates are reported. |
| `discord` | object | optional | The Discord channel. Without it, the channel is removed. |
| `discord.url` | text | optional | The present one stays when it is absent. |
| `dry_run` | true or false | optional | Only show what would change. |
| `every_block` | true or false | required | Whether every blocked request is reported. |
| `pause_minutes` | number | required | Minutes between two messages about the same thing. |
| `telegram` | object | optional | The Telegram channel. Without it, the channel is removed. |
| `telegram.chat_id` | text | required | Telegram chat ID, or `@channel_name` |
| `telegram.token` | text | optional | The present one stays when it is absent. |
| `upstreams` | true or false | required | Whether an upstream that goes down or comes back is reported. |
| `webhook` | object | optional | The webhook channel. Without it, the channel is removed. |
| `webhook.url` | text | optional | The present one stays when it is absent. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{
    "block_spikes": true,
    "certificates": true,
    "upstreams": true,
    "every_block": false,
    "pause_minutes": 15,
    "dry_run": true
  }' \
  "$WAF/api/v1/integrations/notifications"
```

Example answer:

```json
{
  "applied": false,
  "version": null,
  "diff": "--- active\n+++ new\n@@ -113,7 +113,4 @@\n backup:\n   passphrase_file: /var/lib/rakitra-waf/secrets/backup-0784da8937706433\n   schedule: daily\n-notifications:\n-  every_block: true\n-  pause_minutes: 30\n exception 1: shop GET /checkout rules traversal-001 in query:note, until 2027-01-12 17:48 UTC\n",
  "loosened": [],
  "warnings": []
}
```

The answer is a [plan](README.md#plans-and-dry-runs).

Errors: `401` without a valid token or session, `403` without the permission, `409` when the change weakens protection and `accept_loosening` is not `true`, `422` when a value is not valid or the action is not possible now.

## Set up syslog

```
POST /api/v1/integrations/syslog
```

Permission: `config:write`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `accept_loosening` | true or false | optional | Also accept changes that weaken protection. Without it the call answers 409 when there are any. |
| `address` | text | required | `host:port` of the syslog server. |
| `ca` | text | optional | Path on the server of the certificate of the CA that signed the certificate of the syslog server. |
| `dry_run` | true or false | optional | Only show what would change. |
| `enabled` | true or false | required | Whether messages are sent. |
| `format` | `json` or `cef` | optional | How messages are written. |
| `protocol` | `tls` or `tcp` or `udp` | optional | `tls`, `tcp`, or `udp` |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{
    "enabled": true,
    "address": "siem.example.com:6514",
    "protocol": "tls",
    "format": "json",
    "dry_run": true
  }' \
  "$WAF/api/v1/integrations/syslog"
```

Example answer:

```json
{
  "applied": false,
  "version": null,
  "diff": "--- active\n+++ new\n@@ -116,4 +116,6 @@\n notifications:\n   every_block: true\n   pause_minutes: 30\n+syslog:\n+  address: \"siem.example.com:6514\"\n exception 1: shop GET /checkout rules traversal-001 in query:note, until 2027-01-12 17:48 UTC\n",
  "loosened": [],
  "warnings": []
}
```

The answer is a [plan](README.md#plans-and-dry-runs).

Errors: `401` without a valid token or session, `403` without the permission, `409` when the change weakens protection and `accept_loosening` is not `true`, `422` when a value is not valid or the action is not possible now.

## Send a test message

`target` is `telegram`, `discord`, `webhook`, or `syslog`. The test uses the settings that are saved.

```
POST /api/v1/integrations/test
```

Permission: `config:write`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `target` | text | required | `telegram`, `discord`, `webhook` or `syslog`. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{"target": "telegram"}' \
  "$WAF/api/v1/integrations/test"
```

Example answer:

```json
{"message": "Test message sent to Telegram."}
```

The answer has one field, `message`, with a sentence that says what happened.

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now.

---

Previous: [API: AI Advisor and AI chat](advisor-and-chat.md) · Next: [API: data and audit log](data-and-audit.md)
