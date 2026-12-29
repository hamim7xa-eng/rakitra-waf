# API: false positives and exceptions

[Rakitra WAF documentation](../README.md) › [HTTP API](README.md)

A false positive is a normal request that a rule mistook for an attack. An exception turns a rule off for one place in one path, until a date.

The same tasks in the [CLI](../tutorial/cli/false-positives-and-exceptions.md), the [TUI](../tutorial/tui/false-positives-and-exceptions.md), and the [web panel](../tutorial/web/false-positives-and-exceptions.md).

## List possible mistakes

Each item is a group of events. `example` is the ID of one of them.

```
GET /api/v1/false-positives
```

Permission: `events:read`.

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/false-positives"
```

Example answer:

```json
[
  {
    "app": "shop",
    "rule": "traversal-001",
    "location": "query:note",
    "method": "GET",
    "path": "/checkout",
    "events": 4,
    "clients": 4,
    "first": 1798566042100,
    "last": 1798566042400,
    "example": "RKT-B31C-CCF1",
    "why": "4 of 4 IPs never triggered any other rule"
  }
]
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `app` | text | Name of the application. |
| `clients` | number | How many different visitors. |
| `events` | number | How many events. |
| `example` | text | Id of the newest event. |
| `first` | number | When it was first seen, in Unix milliseconds. |
| `last` | number | When it was last seen, in Unix milliseconds. |
| `location` | text | Where in the request, e.g. `query:q` |
| `method` | text | HTTP method. |
| `path` | text | Ends with `*` when the rest differs between requests. |
| `rule` | text | ID of the rule. |
| `why` | text | Why it is suspected, in the language of the user. |

Errors: `401` without a valid token or session, `403` without the permission.

## List exceptions

Also those that ended.

```
GET /api/v1/exceptions
```

Permission: `exceptions:read`.

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/exceptions"
```

Example answer, shortened:

```json
[
  {
    "id": 3,
    "app": "shop",
    "path": "/import",
    "methods": [],
    "rules": ["sqli-001"],
    "location": null,
    "owner": "alex (uid 1000)",
    "reason": "Data import tonight",
    "event": null,
    "created": 1798566048097,
    "expires": 1798609248097,
    "state": "revoked",
    "used": 0,
    "last_used": null
  },
  {
    "id": 2,
    "app": "shop",
    "path": "/admin/articles/*",
    "methods": ["POST"],
    "rules": ["xss-001"],
    "location": "body:content",
    "owner": "alex (uid 1000)",
    "reason": "Editors write HTML",
    "event": null,
    "created": 1798566048061,
    "expires": 1801158048061,
    "state": "active",
    "used": 0,
    "last_used": null
  },
  "..."
]
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `app` | text | Name of the application. |
| `created` | number | When it was created, in Unix milliseconds. |
| `event` | text | ID of the event. |
| `expires` | number | When it ends, in Unix milliseconds. |
| `id` | number | ID of this item. |
| `last_used` | number | When it was last used, in Unix milliseconds. |
| `location` | text | The only value the rules ignore. Absent when they are off for the whole request. |
| `methods` | list of texts | HTTP methods. Empty means all of them. |
| `owner` | text | Who added it. |
| `path` | text | Exact path, or a prefix that ends with `*` |
| `reason` | text | Why it was added. |
| `rules` | list of texts | IDs of the rules. |
| `state` | text | `active`, `expired` or `revoked`. |
| `used` | number | How often it was needed. |

Errors: `401` without a valid token or session, `403` without the permission.

## Add an exception

The easiest way is to give an `event`. The server takes the application, path, method, rules, and location from it. Without an event, send those fields yourself.

```
POST /api/v1/exceptions
```

Permission: `exceptions:write`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `app` | text | optional | Name of the application. |
| `dry_run` | true or false | `false` | Only show what would happen. |
| `event` | text | optional | Take the application, path, method, rules, and location from this event. |
| `expires_hours` | number | `0` | How many hours the exception lasts. |
| `location` | text | optional | Where in the request, e.g. `query:q` |
| `methods` | list of texts | optional | HTTP methods. Empty means all of them. |
| `path` | text | optional | Exact path, or a prefix that ends with `*` |
| `reason` | text | optional | Why it was added. |
| `rules` | list of texts | optional | IDs of the rules. |
| `whole_request` | true or false | `false` | Turn the rules off for the whole request instead of one value. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{
    "event": "RKT-B31C-CCF1",
    "expires_hours": 168,
    "reason": "Customers write notes with ../",
    "dry_run": true
  }' \
  "$WAF/api/v1/exceptions"
```

Example answer:

```json
{
  "exception": {
    "id": 0,
    "app": "shop",
    "path": "/checkout",
    "methods": ["GET"],
    "rules": ["traversal-001"],
    "location": "query:note",
    "owner": "uid 1000",
    "reason": "Customers write notes with ../",
    "event": "RKT-B31C-CCF1",
    "created": 1798566500282,
    "expires": 1799171300282,
    "state": "active",
    "used": 0,
    "last_used": null
  },
  "impact": {
    "sample_percent": 0,
    "available": 48,
    "examined": 48,
    "complete": true,
    "without_body": 0,
    "errors": 0,
    "newly_blocked": 0,
    "newly_allowed": 0,
    "allowed_attacks": 0,
    "newly_flagged": 0,
    "cleared": 0,
    "same": 48,
    "rules": [],
    "samples": []
  },
  "warnings": []
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `exception` | object | Its id is 0 in a dry run. |
| `exception.app` | text | Name of the application. |
| `exception.created` | number | When it was created, in Unix milliseconds. |
| `exception.event` | text | ID of the event. |
| `exception.expires` | number | When it ends, in Unix milliseconds. |
| `exception.id` | number | ID of this item. |
| `exception.last_used` | number | When it was last used, in Unix milliseconds. |
| `exception.location` | text | The only value the rules ignore. Absent when they are off for the whole request. |
| `exception.methods` | list of texts | HTTP methods. Empty means all of them. |
| `exception.owner` | text | Who added it. |
| `exception.path` | text | Exact path, or a prefix that ends with `*` |
| `exception.reason` | text | Why it was added. |
| `exception.rules` | list of texts | IDs of the rules. |
| `exception.state` | text | `active`, `expired` or `revoked`. |
| `exception.used` | number | How often it was needed. |
| `impact` | object | The exception applied to the recorded requests. |
| `impact.allowed_attacks` | number | Of `newly_allowed`, those known to be attacks. |
| `impact.available` | number | Recordings in the chosen period. |
| `impact.cleared` | number | Not blocked before, and does not match any rule now. |
| `impact.complete` | true or false | Whether all of them were examined. |
| `impact.errors` | number | Requests that could not be evaluated. |
| `impact.examined` | number | How many recordings were tried. |
| `impact.newly_allowed` | number | Requests that would no longer be blocked. |
| `impact.newly_blocked` | number | Requests that would be blocked from now on. |
| `impact.newly_flagged` | number | Matched a rule now, but not blocked. |
| `impact.rules` | list of objects | Requests matched by each rule. Only rules with a difference. |
| `impact.rules[].after` | number | How often the rule matched with the tried settings. |
| `impact.rules[].before` | number | How often the rule matched with the current settings. |
| `impact.rules[].rule` | text | ID of the rule. |
| `impact.same` | number | Requests with the same result as before. |
| `impact.sample_percent` | number | Of the ordinary requests, how many are recorded now. The others are not in the result. |
| `impact.samples` | list of objects | Some of the requests that became blocked or allowed. |
| `impact.samples[].app` | text | Name of the application. |
| `impact.samples[].change` | text | `blocked` or `allowed`. |
| `impact.samples[].event` | text | Id of the event, if there was one. |
| `impact.samples[].method` | text | HTTP method. |
| `impact.samples[].path` | text | Path of the request. |
| `impact.samples[].rules` | list of objects | The rules that matched. |
| `impact.samples[].time` | number | When it happened, in Unix milliseconds. |
| `impact.without_body` | number | Recordings whose body is missing, so the result may be different for them. |
| `warnings` | list of texts | Things to know before you continue. |

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now.

In a dry run, `impact` shows which recorded requests would get a different result.

## Extend an exception

The new time is counted from now.

```
POST /api/v1/exceptions/{id}/extend
```

Permission: `exceptions:write`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | number | yes | ID of the item. |

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `expires_hours` | number | required | Counted from now. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{"expires_hours": 336}' \
  "$WAF/api/v1/exceptions/1/extend"
```

Example answer:

```json
{"message": "Exception 1 is valid until 2027-01-12 17:48 UTC."}
```

The answer has one field, `message`, with a sentence that says what happened.

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `422` when a value is not valid or the action is not possible now.

## Revoke an exception

```
POST /api/v1/exceptions/{id}/revoke
```

Permission: `exceptions:write`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | number | yes | ID of the item. |

```sh
curl -H "Authorization: Bearer $TOKEN" -X POST "$WAF/api/v1/exceptions/2/revoke"
```

Example answer:

```json
{"message": "Exception 2 revoked."}
```

The answer has one field, `message`, with a sentence that says what happened.

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `422` when a value is not valid or the action is not possible now.

---

Previous: [API: incidents](incidents.md) · Next: [API: statistics and metrics](statistics.md)
