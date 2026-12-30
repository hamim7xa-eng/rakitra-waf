# API: IPs and countries

[Rakitra WAF documentation](../README.md) › [HTTP API](README.md)

The deny and allow lists. Entries that you add here take effect at once and are not written to the configuration file.

The same tasks in the [CLI](../tutorial/cli/ips-and-countries.md), the [TUI](../tutorial/tui/ips-and-countries.md), and the [web panel](../tutorial/web/ips-and-countries.md).

## List entries

```
GET /api/v1/access
```

Permission: `access:read`.

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/access"
```

Example answer, shortened:

```json
{
  "entries": [
    {
      "id": 5,
      "app": null,
      "kind": "ip",
      "list": "deny",
      "value": "203.0.113.51",
      "owner": "alex (uid 1000)",
      "reason": "Imported",
      "created": 1798566018492,
      "expires": null,
      "used": 0,
      "last_used": null
    },
    {
      "id": 4,
      "app": null,
      "kind": "ip",
      "list": "deny",
      "value": "203.0.113.50",
      "owner": "alex (uid 1000)",
      "reason": "Reported by hosting",
      "created": 1798566018492,
      "expires": null,
      "used": 0,
      "last_used": null
    },
    "..."
  ],
  "databases": [{"kind": "country", "name": "Tst-Country-ASN", "built": 1790000000000}]
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `databases` | list of objects | The GeoIP databases in use. |
| `databases[].built` | number | When the database was made, in Unix milliseconds. |
| `databases[].kind` | text | `country` or `asn`. |
| `databases[].name` | text | What its maker calls it. |
| `entries` | list of objects | All entries. |
| `entries[].app` | text | All applications when absent. |
| `entries[].created` | number | When it was created, in Unix milliseconds. |
| `entries[].expires` | number | Stays until someone removes it when absent. |
| `entries[].id` | number | Absent when it is in the configuration file, and can only be changed there. |
| `entries[].kind` | text | `ip`, `country` or `asn`. |
| `entries[].last_used` | number | When it was last used, in Unix milliseconds. |
| `entries[].list` | text | `deny`, `allow`, or `only` for countries that are the only ones allowed. |
| `entries[].owner` | text | Who added it. |
| `entries[].reason` | text | Why it was added. |
| `entries[].used` | number | How often it refused a request. |
| `entries[].value` | text | The address, network, country code, or network number. |

Errors: `401` without a valid token or session, `403` without the permission.

An entry without an `id` comes from the configuration file. Change it there.

## Deny or allow visitors

```
POST /api/v1/access
```

Permission: `access:write`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `app` | text | optional | All applications when absent. |
| `csv` | text | optional | More of them, one per line, each perhaps with its own reason in the second column. |
| `dry_run` | true or false | `false` | Only show what would happen. |
| `expires_hours` | number | optional | Counted from now. Without an end when absent. |
| `kind` | text | optional | `ip`, `country` or `asn`. |
| `list` | text | optional | `deny`, `allow` or `only`. |
| `own_address` | text | optional | The address the person works from, if the server cannot see it. |
| `reason` | text | optional | Why it was added. |
| `values` | list of texts | optional | Addresses, networks, country codes, or network numbers. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{
    "kind": "ip",
    "list": "deny",
    "values": ["203.0.113.9"],
    "app": "shop",
    "reason": "Attack on 30 December",
    "expires_hours": 168,
    "dry_run": true
  }' \
  "$WAF/api/v1/access"
```

Example answer, shortened:

```json
{
  "entries": [
    {
      "id": null,
      "app": "shop",
      "kind": "ip",
      "list": "deny",
      "value": "203.0.113.9",
      "owner": "uid 1000",
      "reason": "Attack on 30 December",
      "created": 1798566495744,
      "expires": 1799171295744,
      "used": 0,
      "last_used": null
    }
  ],
  "impact": {
    "sample_percent": 0,
    "available": 46,
    "examined": 46,
    "complete": true,
    "without_body": 0,
    "errors": 0,
    "newly_blocked": 0,
    "newly_allowed": 0,
    "allowed_attacks": 0,
    "newly_flagged": 0,
    "cleared": 0,
    "same": 46,
    "rules": [
      {"rule": "access-deny", "before": 0, "after": 8},
      {"rule": "body-001", "before": 1, "after": 0},
      "..."
    ],
    "samples": []
  },
  "warnings": []
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `entries` | list of objects | What is added or removed. New entries have no id in a dry run. |
| `entries[].app` | text | All applications when absent. |
| `entries[].created` | number | When it was created, in Unix milliseconds. |
| `entries[].expires` | number | Stays until someone removes it when absent. |
| `entries[].id` | number | Absent when it is in the configuration file, and can only be changed there. |
| `entries[].kind` | text | `ip`, `country` or `asn`. |
| `entries[].last_used` | number | When it was last used, in Unix milliseconds. |
| `entries[].list` | text | `deny`, `allow`, or `only` for countries that are the only ones allowed. |
| `entries[].owner` | text | Who added it. |
| `entries[].reason` | text | Why it was added. |
| `entries[].used` | number | How often it refused a request. |
| `entries[].value` | text | The address, network, country code, or network number. |
| `impact` | object | The change applied to the recorded requests. Only in a dry run. |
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

`list` is one of these:

- `deny` refuses the visitor.
- `allow` lets the visitor in, even when another entry denies them. Rules still apply.
- `only` works for countries. Everyone from another country is refused.

Without `expires_hours`, the entry is permanent. The answer of a dry run also shows in `impact` how the entry would have changed recorded requests.

## Remove entries

Only entries with an `id` can be removed.

```
POST /api/v1/access/remove
```

Permission: `access:write`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `dry_run` | true or false | `false` | Only show the effect. Nothing changes. |
| `ids` | list of numbers | optional | Numbers of the entries to remove. |
| `own_address` | text | optional | Your own IP address. The answer then warns you when the change would lock you out. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{"ids": [5], "dry_run": true}' \
  "$WAF/api/v1/access/remove"
```

Example answer:

```json
{
  "entries": [
    {
      "id": 5,
      "app": null,
      "kind": "ip",
      "list": "deny",
      "value": "203.0.113.51",
      "owner": "alex (uid 1000)",
      "reason": "Imported",
      "created": 1798566018492,
      "expires": null,
      "used": 0,
      "last_used": null
    }
  ],
  "impact": {
    "sample_percent": 0,
    "available": 47,
    "examined": 47,
    "complete": true,
    "without_body": 0,
    "errors": 0,
    "newly_blocked": 0,
    "newly_allowed": 0,
    "allowed_attacks": 0,
    "newly_flagged": 0,
    "cleared": 0,
    "same": 47,
    "rules": [],
    "samples": []
  },
  "warnings": []
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `entries` | list of objects | What is added or removed. New entries have no id in a dry run. |
| `entries[].app` | text | All applications when absent. |
| `entries[].created` | number | When it was created, in Unix milliseconds. |
| `entries[].expires` | number | Stays until someone removes it when absent. |
| `entries[].id` | number | Absent when it is in the configuration file, and can only be changed there. |
| `entries[].kind` | text | `ip`, `country` or `asn`. |
| `entries[].last_used` | number | When it was last used, in Unix milliseconds. |
| `entries[].list` | text | `deny`, `allow`, or `only` for countries that are the only ones allowed. |
| `entries[].owner` | text | Who added it. |
| `entries[].reason` | text | Why it was added. |
| `entries[].used` | number | How often it refused a request. |
| `entries[].value` | text | The address, network, country code, or network number. |
| `impact` | object | The change applied to the recorded requests. Only in a dry run. |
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

## Install a GeoIP database

Rules for countries and networks need a database in MMDB format. `kind` is `country` or `asn`. The new database is used at once.

```
POST /api/v1/geoip/{kind}
```

Permission: `config:write`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `kind` | path | text | yes | `country` or `asn`. |

The body is the file itself, as `application/octet-stream`.

```sh
curl -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/octet-stream" \
  --data-binary @country.mmdb \
  "$WAF/api/v1/geoip/country"
```

Example answer:

```json
{"message": "Country database is now in use."}
```

The answer has one field, `message`, with a sentence that says what happened.

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `422` when a value is not valid or the action is not possible now.

---

Previous: [API: rules](rules.md) · Next: [API: events](events.md)
