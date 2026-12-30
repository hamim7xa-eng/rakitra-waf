# API: updates

[Rakitra WAF documentation](../README.md) › [HTTP API](README.md)

An update is a signed package. The server only installs packages with a valid signature, at the next start of the service. There is no official address with such packages yet, so today these calls are only useful with [your own release key](../development/releasing.md). [Upgrade and uninstall](../installation/upgrade-and-uninstall.md) says how to upgrade an ordinary installation.

The same tasks in the [CLI](../tutorial/cli/updates.md), the [TUI](../tutorial/tui/updates.md), and the [web panel](../tutorial/web/updates.md).

## Get the state

`trusted` is `false` when this build has no release key, so it cannot check packages.

```
GET /api/v1/updates
```

Permission: `update:write`.

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/updates"
```

Example answer:

```json
{
  "version": "1.0.0",
  "target": "linux-x86_64",
  "trusted": false,
  "source": null,
  "available": null,
  "pending": null
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `available` | object | Found by the last check, and newer than what runs. |
| `available.bytes` | number | Size of the program. |
| `available.notes` | text | What is new in this version. |
| `available.version` | text | Version of the program. |
| `pending` | object | Installed at the next start of the service. |
| `pending.bytes` | number | Size of the program. |
| `pending.notes` | text | What is new in this version. |
| `pending.version` | text | Version of the program. |
| `source` | text | Where releases are looked for, without what may be secret in it. Set in the file. |
| `target` | text | Name of the build that fits this server. |
| `trusted` | true or false | `false` when the program was built without a release key, so it installs nothing. |
| `version` | text | Version that runs. |

Errors: `401` without a valid token or session, `403` without the permission.

## Look for an update

Asks the address in `update.url`.

```
POST /api/v1/updates/check
```

Permission: `update:write`.

```sh
curl -H "Authorization: Bearer $TOKEN" -X POST "$WAF/api/v1/updates/check"
```

The answer is the same object as `GET /updates`. Without `update.url` in the configuration file, the call fails:

```json
{"error": "no release address is set (update.url). Upload an offline package instead"}
```

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now.

## Download the update

Downloads what was found, checks the signature, and prepares it.

```
POST /api/v1/updates/download
```

Permission: `update:write`.

```sh
curl -H "Authorization: Bearer $TOKEN" -X POST "$WAF/api/v1/updates/download"
```

Call `POST /updates/check` first. Without it, the call fails:

```json
{"error": "check for updates first"}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `bytes` | number | Size of the program. |
| `notes` | text | What is new in this version. |
| `version` | text | Version of the program. |

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now.

## Upload a package

For a server without internet access. The body is the `.rkpkg` file.

```
POST /api/v1/updates/upload
```

Permission: `update:write`.

The body is the file itself, as `application/octet-stream`.

```sh
curl -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/octet-stream" \
  --data-binary @rakitra-waf.rkpkg \
  "$WAF/api/v1/updates/upload"
```

The server checks the signature before it keeps the file, and the update is installed at the next start of the service.

| Field of the answer | Type | Meaning |
|---|---|---|
| `bytes` | number | Size of the program. |
| `notes` | text | What is new in this version. |
| `version` | text | Version of the program. |

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now.

## Cancel an update

```
POST /api/v1/updates/cancel
```

Permission: `update:write`.

```sh
curl -H "Authorization: Bearer $TOKEN" -X POST "$WAF/api/v1/updates/cancel"
```

When no update is waiting, the call fails:

```json
{"error": "there is no pending update"}
```

The answer has one field, `message`, with a sentence that says what happened.

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now.

---

Previous: [API: backups](backups.md) · Next: [API: configuration](configuration.md)
