# API: users and tokens

[Rakitra WAF documentation](../README.md) › [HTTP API](README.md)

These calls need the permission `accounts:write`. Only an admin has it, and a token can never have it. A script on the server can use the Unix socket, as in the examples. Run them as `root`, or put `sudo` in front.

The same tasks in the [CLI](../tutorial/cli/users-tokens-and-audit.md), the [TUI](../tutorial/tui/users-tokens-and-audit.md), and the [web panel](../tutorial/web/users-tokens-and-audit.md).

## List users

```
GET /api/v1/users
```

Permission: `accounts:write`.

```sh
curl --unix-socket /run/rakitra-waf/admin.sock "http://localhost/api/v1/users"
```

Example answer:

```json
[
  {
    "id": 1,
    "name": "Alex Doe",
    "email": "alex@example.com",
    "role": "admin",
    "apps": [],
    "state": "active",
    "created": 1798566192802,
    "last_login": null,
    "recovery_codes": 10,
    "sessions": 0
  },
  {
    "id": 2,
    "name": "Lee Park",
    "email": "lee@example.com",
    "role": "viewer",
    "apps": [],
    "state": "reset",
    "created": 1798566210716,
    "last_login": null,
    "recovery_codes": 0,
    "sessions": 0
  }
]
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `apps` | list of texts | The only applications they may use. All when empty. |
| `created` | number | When it was created, in Unix milliseconds. |
| `email` | text | Email address. |
| `id` | number | ID of this item. |
| `last_login` | number | Last sign-in, in Unix milliseconds. |
| `name` | text | Name. |
| `recovery_codes` | number | How many recovery codes are left. |
| `role` | text | `viewer`, `operator`, or `admin` |
| `sessions` | number | How many sessions are open. |
| `state` | text | `active`, `reset` until a new password is chosen, or `disabled`. |

Errors: `401` without a valid token or session, `403` without the permission.

## Invite a user

The answer has a token, once. Send it to the person, who opens the panel or runs `rakitra-waf init --token` with it and chooses a password. It works for 24 hours.

```
POST /api/v1/users/invite
```

Permission: `accounts:write`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `apps` | list of texts | optional | The only applications they may use. All when empty, and always for an admin. |
| `email` | text | optional | Email address. |
| `name` | text | optional | Name. |
| `role` | text | optional | `viewer`, `operator`, or `admin` |

```sh
curl --unix-socket /run/rakitra-waf/admin.sock \
  --json '{
    "email": "sam@example.com",
    "name": "Sam Lee",
    "role": "operator",
    "apps": ["shop"]
  }' \
  "http://localhost/api/v1/users/invite"
```

Example answer:

```json
{
  "token": "289d84f9fce34a69...",
  "expires": 1798652895425
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `expires` | number | When it ends, in Unix milliseconds. |
| `token` | text | Only shown once, and works once. |

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now.

An empty `apps` list means all applications, also those you add later.

## Change a role

```
POST /api/v1/users/{id}/role
```

Permission: `accounts:write`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | number | yes | ID of the item. |

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `apps` | list of texts | optional | The only applications they may use, or all when the list is empty. They stay the same when this is absent. |
| `role` | text | required | `viewer`, `operator`, or `admin` |

```sh
curl --unix-socket /run/rakitra-waf/admin.sock \
  --json '{"role": "operator", "apps": ["shop"]}' \
  "http://localhost/api/v1/users/2/role"
```

Example answer:

```json
{"message": "lee@example.com is now operator for shop."}
```

The answer has one field, `message`, with a sentence that says what happened.

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `422` when a value is not valid or the action is not possible now.

## Reset a user

For someone who lost their phone or forgot their password. All sessions end, and the old password and authenticator stop working. The answer has a new invitation token.

```
POST /api/v1/users/{id}/reset
```

Permission: `accounts:write`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | number | yes | ID of the item. |

```sh
curl --unix-socket /run/rakitra-waf/admin.sock -X POST "http://localhost/api/v1/users/2/reset"
```

Example answer:

```json
{
  "token": "0d787106d42e3de3...",
  "expires": 1798652895452
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `expires` | number | When it ends, in Unix milliseconds. |
| `token` | text | Only shown once, and works once. |

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `422` when a value is not valid or the action is not possible now.

## Disable a user

```
POST /api/v1/users/{id}/disable
```

Permission: `accounts:write`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | number | yes | ID of the item. |

```sh
curl --unix-socket /run/rakitra-waf/admin.sock -X POST "http://localhost/api/v1/users/2/disable"
```

Example answer:

```json
{"message": "lee@example.com disabled."}
```

The answer has one field, `message`, with a sentence that says what happened.

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `422` when a value is not valid or the action is not possible now.

## Enable a user

The person signs in with the password and authenticator they had before.

```
POST /api/v1/users/{id}/enable
```

Permission: `accounts:write`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | number | yes | ID of the item. |

```sh
curl --unix-socket /run/rakitra-waf/admin.sock -X POST "http://localhost/api/v1/users/2/enable"
```

Example answer:

```json
{"message": "lee@example.com enabled."}
```

The answer has one field, `message`, with a sentence that says what happened.

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `422` when a value is not valid or the action is not possible now.

## List tokens

Expired and revoked tokens stay in the list. The token itself is never shown again.

```
GET /api/v1/tokens
```

Permission: `accounts:write`.

```sh
curl --unix-socket /run/rakitra-waf/admin.sock "http://localhost/api/v1/tokens"
```

Example answer:

```json
[
  {
    "id": 1,
    "name": "ci",
    "scopes": ["events:read"],
    "apps": ["shop"],
    "creator": "alex (uid 1000)",
    "created": 1798566048584,
    "expires": 1806342048584,
    "last_used": null,
    "state": "revoked"
  }
]
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `apps` | list of texts | Names of the applications. |
| `created` | number | When it was created, in Unix milliseconds. |
| `creator` | text | Who created it. |
| `expires` | number | When it ends, in Unix milliseconds. |
| `id` | number | ID of this item. |
| `last_used` | number | When it was last used, in Unix milliseconds. |
| `name` | text | Name. |
| `scopes` | list of texts | What the token may do. |
| `state` | text | `active`, `expired` or `revoked`. |

Errors: `401` without a valid token or session, `403` without the permission.

## Create a token

```
POST /api/v1/tokens
```

Permission: `accounts:write`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `apps` | list of texts | optional | All applications when empty. |
| `expires_days` | number | `0` | How many days the token works. |
| `name` | text | optional | Name. |
| `scopes` | list of texts | optional | For example `events:read`. |

```sh
curl --unix-socket /run/rakitra-waf/admin.sock \
  --json '{"name": "ci", "scopes": ["events:read"], "apps": ["shop"], "expires_days": 90}' \
  "http://localhost/api/v1/tokens"
```

Example answer:

```json
{
  "token": "rkt_afb004db961d...",
  "details": {
    "id": 2,
    "name": "ci",
    "scopes": ["events:read"],
    "apps": ["shop"],
    "creator": "uid 1000",
    "created": 1798566495505,
    "expires": 1806342495505,
    "last_used": null,
    "state": "active"
  }
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `details` | object | The token without its secret. |
| `details.apps` | list of texts | Names of the applications. |
| `details.created` | number | When it was created, in Unix milliseconds. |
| `details.creator` | text | Who created it. |
| `details.expires` | number | When it ends, in Unix milliseconds. |
| `details.id` | number | ID of this item. |
| `details.last_used` | number | When it was last used, in Unix milliseconds. |
| `details.name` | text | Name. |
| `details.scopes` | list of texts | What the token may do. |
| `details.state` | text | `active`, `expired` or `revoked`. |
| `token` | text | Only shown once. |

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now.

The [table of permissions](README.md#permissions) lists what you can put in `scopes`.

## Revoke a token

The token stops working at once. This cannot be undone.

```
POST /api/v1/tokens/{id}/revoke
```

Permission: `accounts:write`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | number | yes | ID of the item. |

```sh
curl --unix-socket /run/rakitra-waf/admin.sock -X POST "http://localhost/api/v1/tokens/2/revoke"
```

Example answer:

```json
{"message": "Token 2 revoked."}
```

The answer has one field, `message`, with a sentence that says what happened.

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `422` when a value is not valid or the action is not possible now.

---

Previous: [API: sign-in](auth.md) · Next: [API: applications](apps.md)
