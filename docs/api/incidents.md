# API: incidents

[Rakitra WAF documentation](../README.md) › [HTTP API](README.md)

An incident is a chain of events from one visitor that belong together.

The same tasks in the [CLI](../tutorial/cli/incidents.md), the [TUI](../tutorial/tui/incidents.md), and the [web panel](../tutorial/web/incidents.md).

## Search incidents

The most serious come first.

```
POST /api/v1/incidents/search
```

Permission: `events:read`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `app` | text | optional | Only this application. |
| `client` | text | optional | IP address of the visitor. |
| `level` | text | optional | Only this level and what is more serious: `critical`, `high`, `medium`, or `low`. |
| `limit` | number | optional | Largest number of results. |
| `since_hours` | number | optional | 7 days when absent. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{"level": "high", "since_hours": 168}' \
  "$WAF/api/v1/incidents/search"
```

Example answer, shortened:

```json
[
  {
    "id": "INC-342D-EE2F-B61A",
    "client": "203.0.113.77",
    "country": null,
    "asn": null,
    "first": 1798566212047,
    "last": 1798566214343,
    "level": "high",
    "events": 5,
    "not_blocked": 1,
    "stages": [
      {
        "stage": "sign_in",
        "first": 1798566212047,
        "last": 1798566214343,
        "events": 5,
        "not_blocked": 1
      }
    ],
    "apps": ["shop"]
  },
  {
    "id": "INC-F8DF-C00C-F21D",
    "client": "203.0.113.9",
    "country": null,
    "asn": null,
    "first": 1798566043298,
    "last": 1798566044570,
    "level": "high",
    "events": 8,
    "not_blocked": 1,
    "stages": [
      {
        "stage": "exploit",
        "first": 1798566043298,
        "last": 1798566044551,
        "events": 7,
        "not_blocked": 1
      },
      {
        "stage": "plant",
        "first": 1798566044570,
        "last": 1798566044570,
        "events": 1,
        "not_blocked": 0
      }
    ],
    "apps": ["shop"]
  },
  "..."
]
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `apps` | list of texts | Names of the applications. |
| `asn` | number | Number of the network the visitor comes from. |
| `client` | text | IP address, or the `/64` network of an IPv6 address. |
| `country` | text | Two-letter country code of the visitor. |
| `events` | number | How many events. |
| `first` | number | When it was first seen, in Unix milliseconds. |
| `id` | text | ID of this item. |
| `last` | number | When it was last seen, in Unix milliseconds. |
| `level` | text | `critical`, `high`, `medium`, or `low`. |
| `not_blocked` | number | Events that were only recorded. That does not mean that the attack worked. |
| `stages` | list of objects | In the order of [`STAGES`]. Only those that were seen. |
| `stages[].events` | number | How many events. |
| `stages[].first` | number | When it was first seen, in Unix milliseconds. |
| `stages[].last` | number | When it was last seen, in Unix milliseconds. |
| `stages[].not_blocked` | number | How many of these requests reached the application. |
| `stages[].stage` | text | `probe`, `sign_in`, `exploit`, `plant`, `leak`, or `other`. |

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now.

## Get one incident

```
GET /api/v1/incidents/{id}
```

Permission: `events:read`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes | ID of the item. |

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/incidents/INC-342D-EE2F-B61A"
```

Example answer:

```json
{
  "incident": {
    "id": "INC-342D-EE2F-B61A",
    "client": "203.0.113.77",
    "country": null,
    "asn": null,
    "first": 1798566212047,
    "last": 1798566214343,
    "level": "high",
    "events": 5,
    "not_blocked": 1,
    "stages": [
      {
        "stage": "sign_in",
        "first": 1798566212047,
        "last": 1798566214343,
        "events": 5,
        "not_blocked": 1
      }
    ],
    "apps": ["shop"]
  },
  "steps": [
    {
      "stage": "sign_in",
      "first": 1798566212047,
      "last": 1798566212047,
      "app": "shop",
      "title": "Too many sign-in attempts",
      "rule": "login:login",
      "action": "flagged",
      "events": 1,
      "method": "POST",
      "path": "/login",
      "pages": 1,
      "event": "RKT-E9C7-97FF"
    },
    {
      "stage": "sign_in",
      "first": 1798566214304,
      "last": 1798566214343,
      "app": "shop",
      "title": "Too many sign-in attempts",
      "rule": "login:login",
      "action": "blocked",
      "events": 4,
      "method": "POST",
      "path": "/login",
      "pages": 1,
      "event": "RKT-79E7-850E"
    }
  ],
  "left_out": 0
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `incident` | object | The incident itself. |
| `incident.apps` | list of texts | Names of the applications. |
| `incident.asn` | number | Number of the network the visitor comes from. |
| `incident.client` | text | IP address, or the `/64` network of an IPv6 address. |
| `incident.country` | text | Two-letter country code of the visitor. |
| `incident.events` | number | How many events. |
| `incident.first` | number | When it was first seen, in Unix milliseconds. |
| `incident.id` | text | ID of this item. |
| `incident.last` | number | When it was last seen, in Unix milliseconds. |
| `incident.level` | text | `critical`, `high`, `medium`, or `low`. |
| `incident.not_blocked` | number | Events that were only recorded. That does not mean that the attack worked. |
| `incident.stages` | list of objects | In the order of [`STAGES`]. Only those that were seen. |
| `incident.stages[].events` | number | How many events. |
| `incident.stages[].first` | number | When it was first seen, in Unix milliseconds. |
| `incident.stages[].last` | number | When it was last seen, in Unix milliseconds. |
| `incident.stages[].not_blocked` | number | How many of these requests reached the application. |
| `incident.stages[].stage` | text | `probe`, `sign_in`, `exploit`, `plant`, `leak`, or `other`. |
| `left_out` | number | Events that are not in `steps`, because there are too many or they were deleted already. |
| `steps` | list of objects | The oldest first. |
| `steps[].action` | text | `blocked` or `flagged`. |
| `steps[].app` | text | Name of the application. |
| `steps[].event` | text | Id of the first event. |
| `steps[].events` | number | How many events. |
| `steps[].first` | number | When it was first seen, in Unix milliseconds. |
| `steps[].last` | number | When it was last seen, in Unix milliseconds. |
| `steps[].method` | text | Method and path of the first one. |
| `steps[].pages` | number | How many different pages were asked for. |
| `steps[].path` | text | Path of the request. |
| `steps[].rule` | text | Absent when the inspection failed. |
| `steps[].stage` | text | Stage of the attack. |
| `steps[].title` | text | What was found, in words. |

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it.

## Get a report

A report for people who do not use Rakitra WAF, such as a manager or a hosting company. `format` is `pdf`, `html`, or `md`.

```
GET /api/v1/incidents/{id}/report
```

Permission: `events:read`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes | ID of the item. |
| `format` | query | text | no | `pdf`, `html`, or `md`. |
| `time_zone` | query | text | no | Times are written for this time zone, such as `Asia/Jakarta` or `+07:00`. UTC when absent. |
| `language` | query | text | no | `en`, `id`, `zh`, `ru`, or `hi`. English when absent. |

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/incidents/INC-342D-EE2F-B61A/report?format=md&time_zone=Asia/Jakarta&language=en"
```

Example answer, shortened:

```
# Incident report INC-342D-EE2F-B61A

**Severity: High**

| Fact | Value |
|---|---|
| Visitor | `203.0.113.77` |
| Applications | shop |
| Started | 30 December 2026, 00:43 |
| Ended | 30 December 2026, 00:43 |
| Suspicious requests | 5, of which 1 not blocked |
| Time zone | Asia/Jakarta (UTC+07:00) |
| Report made | 30 December 2026, 00:48 by uid 1000 |

## Summary

On 30 December 2026, a visitor sent 5 suspicious requests to shop at 00:43. Rakitra WAF blocked 4 of them. It recorded the other one but let it through.

The visitor tried to sign in many times or repeated earlier requests, and not all of that was blocked. There was no attack on the application itself.

| Stage | Requests | Result |
|---|---|---|
| Looking around | 0 | Not seen |
| Trying to sign in | 5 | 1 not blocked |
…
```

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `422` when a value is not valid or the action is not possible now, `429` while too many exports are running.

---

Previous: [API: events](events.md) · Next: [API: false positives and exceptions](exceptions.md)
