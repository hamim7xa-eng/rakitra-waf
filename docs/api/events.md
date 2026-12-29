# API: events

[Rakitra WAF documentation](../README.md) › [HTTP API](README.md)

An event is one request that matched a rule. It was blocked, or it was only recorded, which is called flagged.

The same tasks in the [CLI](../tutorial/cli/events.md), the [TUI](../tutorial/tui/events.md), and the [web panel](../tutorial/web/events.md).

## Search events

The newest come first. To follow new events, send the `number` of the newest one you have as `after`, every few seconds.

```
POST /api/v1/events/search
```

Permission: `events:read`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `action` | text | optional | `blocked` or `flagged`. |
| `after` | number | optional | Only events after the one with this number, oldest first. |
| `app` | text | optional | Only this application. |
| `category` | text | optional | Kind of rule, as in the statistics. |
| `client` | text | optional | Only this IP address. |
| `country` | text | optional | Two letters, for example `ID`. |
| `incident` | text | optional | Only events of this incident. |
| `limit` | number | optional | Largest number of results. |
| `rule` | text | optional | Only this rule. |
| `since_hours` | number | optional | Only the last so many hours. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{"app": "shop", "action": "blocked", "since_hours": 24, "limit": 1}' \
  "$WAF/api/v1/events/search"
```

Example answer:

```json
[
  {
    "id": "RKT-42F6-7280",
    "number": 25,
    "time": 1798566496070,
    "app": "shop",
    "action": "blocked",
    "status": 403,
    "client": "127.0.0.1",
    "country": "ID",
    "asn": null,
    "method": "GET",
    "path": "/rakitra-waf-test-e60b50dc",
    "score": 5,
    "threshold": 4,
    "rules": [{"rule": "xss-001", "location": "query:q"}],
    "error": null,
    "incident": null
  }
]
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `action` | text | `blocked` or `flagged`. |
| `app` | text | Name of the application. |
| `asn` | number | Number of the network the visitor comes from. |
| `client` | text | IP address of the visitor. |
| `country` | text | Two-letter country code of the visitor. |
| `error` | text | Why the inspection failed. |
| `id` | text | The id visitors see. |
| `incident` | text | The attack chain it belongs to. Absent for a moment after it happened. |
| `method` | text | HTTP method. |
| `number` | number | Increases with each event. |
| `path` | text | Path of the request. |
| `rules` | list of objects | The rules that matched. |
| `rules[].location` | text | For example `query:id`. |
| `rules[].rule` | text | ID of the rule. |
| `score` | number | Sum of the points of the rules that matched. |
| `status` | number | The status it was refused with. |
| `threshold` | number | Score at which the application blocks. |
| `time` | number | When it happened, in Unix milliseconds. |

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now.

## Get one event

Shows why the request was blocked, and the request itself when it was recorded. Passwords, cookies, and tokens are masked before anything is stored.

```
GET /api/v1/events/{id}
```

Permission: `events:read`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes | ID of the event, from the block page or the list. |

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/events/RKT-6821-082E"
```

Example answer, shortened:

```json
{
  "event": {
    "id": "RKT-6821-082E",
    "number": 19,
    "time": 1798566044570,
    "app": "shop",
    "action": "blocked",
    "status": 403,
    "client": "203.0.113.9",
    "country": null,
    "asn": null,
    "method": "POST",
    "path": "/upload",
    "score": 10,
    "threshold": 5,
    "rules": [
      {"rule": "webshell-001", "location": "file:file"},
      {"rule": "upload-001", "location": "filename:file"}
    ],
    "error": null,
    "incident": "INC-F8DF-C00C-F21D"
  },
  "reasons": [
    {
      "rule": "webshell-001",
      "name": "Webshells and backdoors",
      "location": "file:file",
      "text": "File uploads or opens a webshell.",
      "before": "",
      "matched": "",
      "after": ""
    },
    {
      "rule": "upload-001",
      "name": "Dangerous uploads",
      "location": "filename:file",
      "text": "File name is a file type that is not allowed.",
      "before": "",
      "matched": "",
      "after": ""
    }
  ],
  "request": {
    "method": "POST",
    "target": "/upload",
    "headers": [["host", "shop.example.com"], ["user-agent", "Mozilla/5.0"], "..."],
    "body": "REDACTED\\r\nContent-Disposition: form-data; name=\"file\"; filename=\"shell.php\"\\r\nContent-Type: application/x-php\\r\n\\r\n<?php system($_GET[\"c\"]); ?>\n\\r\nREDACTED\\r\n"
  }
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `event` | object | The event itself. |
| `event.action` | text | `blocked` or `flagged`. |
| `event.app` | text | Name of the application. |
| `event.asn` | number | Number of the network the visitor comes from. |
| `event.client` | text | IP address of the visitor. |
| `event.country` | text | Two-letter country code of the visitor. |
| `event.error` | text | Why the inspection failed. |
| `event.id` | text | The id visitors see. |
| `event.incident` | text | The attack chain it belongs to. Absent for a moment after it happened. |
| `event.method` | text | HTTP method. |
| `event.number` | number | Increases with each event. |
| `event.path` | text | Path of the request. |
| `event.rules` | list of objects | The rules that matched. |
| `event.rules[].location` | text | For example `query:id`. |
| `event.rules[].rule` | text | ID of the rule. |
| `event.score` | number | Sum of the points of the rules that matched. |
| `event.status` | number | The status it was refused with. |
| `event.threshold` | number | Score at which the application blocks. |
| `event.time` | number | When it happened, in Unix milliseconds. |
| `reasons` | list of objects | What matched, and where. |
| `reasons[].after` | text | The text right after the part that matched. |
| `reasons[].before` | text | The value around the part that matched, without secrets. |
| `reasons[].location` | text | Where in the request, e.g. `query:q` |
| `reasons[].matched` | text | The text that matched. |
| `reasons[].name` | text | Name of the rule, when it still exists. |
| `reasons[].rule` | text | ID of the rule. |
| `reasons[].text` | text | In the language of the user. |
| `request` | object | Absent when the request was not recorded, or not anymore. |
| `request.body` | text | Absent when it was too long, a file, or could not be masked. |
| `request.headers` | list of pairs | Headers as pairs of name and value. |
| `request.method` | text | HTTP method. |
| `request.target` | text | Path and query. |

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it.

## Export events

All events that match, the oldest first. Each line is one JSON object, also called JSON Lines.

```
GET /api/v1/events/export
```

Permission: `events:read`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `app` | query | text | no | Only this application. |
| `rule` | query | text | no | Only this rule. |
| `category` | query | text | no | Only this kind of attack, e.g. `sql_injection`. |
| `client` | query | text | no | Only this IP address. |
| `country` | query | text | no | Two letters. |
| `action` | query | text | no | Only `blocked` or `flagged` events. |
| `incident` | query | text | no | Only events of this incident. |
| `since_hours` | query | number | no | Only the last so many hours. |

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/events/export?app=shop&action=blocked"
```

Example answer, shortened:

```json
{"id":"RKT-7BC1-3ADB","number":13,"time":1798566044467,"app":"shop","action":"blocked","status":403,"client":"203.0.113.9","country":null,"asn":null,"method":"GET","path":"/.env","score":5,"threshold":5,"rules":[{"rule":"traversal-001","location":"path"},{"rule":"shop-secret-files","location":"path"…
{"id":"RKT-F0CD-A70E","number":14,"time":1798566044491,"app":"shop","action":"blocked","status":403,"client":"203.0.113.9","country":null,"asn":null,"method":"GET","path":"/.git/config","score":5,"threshold":5,"rules":[{"rule":"traversal-001","location":"path"},{"rule":"shop-secret-files","location"…
{"id":"RKT-2F52-B997","number":15,"time":1798566044509,"app":"shop","action":"blocked","status":403,"client":"203.0.113.9","country":null,"asn":null,"method":"GET","path":"/search","score":5,"threshold":5,"rules":[{"rule":"sqli-001","location":"query:q"}],"error":null,"incident":"INC-F8DF-C00C-F21D"…
{"id":"RKT-8B70-59A5","number":16,"time":1798566044524,"app":"shop","action":"blocked","status":403,"client":"203.0.113.9","country":null,"asn":null,"method":"GET","path":"/search","score":5,"threshold":5,"rules":[{"rule":"sqli-001","location":"query:q"}],"error":null,"incident":"INC-F8DF-C00C-F21D"…
{"id":"RKT-75F5-23C0","number":17,"time":1798566044537,"app":"shop","action":"blocked","status":403,"client":"203.0.113.9","country":null,"asn":null,"method":"GET","path":"/ping","score":10,"threshold":5,"rules":[{"rule":"rce-001","location":"query:host"},{"rule":"traversal-001","location":"query:ho…
{"id":"RKT-A88C-9FB2","number":18,"time":1798566044551,"app":"shop","action":"blocked","status":403,"client":"203.0.113.9","country":null,"asn":null,"method":"GET","path":"/search","score":5,"threshold":5,"rules":[{"rule":"xss-001","location":"query:q"}],"error":null,"incident":"INC-F8DF-C00C-F21D"}
{"id":"RKT-6821-082E","number":19,"time":1798566044570,"app":"shop","action":"blocked","status":403,"client":"203.0.113.9","country":null,"asn":null,"method":"POST","path":"/upload","score":10,"threshold":5,"rules":[{"rule":"webshell-001","location":"file:file"},{"rule":"upload-001","location":"file…
{"id":"RKT-79E7-850E","number":21,"time":1798566214304,"app":"shop","action":"blocked","status":429,"client":"203.0.113.77","country":null,"asn":null,"method":"POST","path":"/login","score":0,"threshold":4,"rules":[{"rule":"login:login","location":"request:ip"}],"error":null,"incident":"INC-342D-EE2…
{"id":"RKT-FC44-259C","number":22,"time":1798566214317,"app":"shop","action":"blocked","status":429,"client":"203.0.113.77","country":null,"asn":null,"method":"POST","path":"/login","score":0,"threshold":4,"rules":[{"rule":"login:login","location":"request:ip"}],"error":null,"incident":"INC-342D-EE2…
{"id":"RKT-8A6A-239D","number":23,"time":1798566214330,"app":"shop","action":"blocked","status":429,"client":"203.0.113.77","country":null,"asn":null,"method":"POST","path":"/login","score":0,"threshold":4,"rules":[{"rule":"login:login","location":"request:ip"}],"error":null,"incident":"INC-342D-EE2…
{"id":"RKT-1DCC-C6EE","number":24,"time":1798566214343,"app":"shop","action":"blocked","status":429,"client":"203.0.113.77","country":null,"asn":null,"method":"POST","path":"/login","score":0,"threshold":4,"rules":[{"rule":"login:login","location":"request:ip"}],"error":null,"incident":"INC-342D-EE2…
{"id":"RKT-42F6-7280","number":25,"time":1798566496070,"app":"shop","action":"blocked","status":403,"client":"127.0.0.1","country":"ID","asn":null,"method":"GET","path":"/rakitra-waf-test-e60b50dc","score":5,"threshold":4,"rules":[{"rule":"xss-001","location":"query:q"}],"error":null,"incident":null…

```

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now, `429` while too many exports are running.

## Mark events as attacks or mistakes

`verdict` is `attack` or `mistake`. It applies to the whole group: the same rule, place, path, and application.

```
POST /api/v1/events/{id}/judge
```

Permission: `events:write`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes | ID of the item. |

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `verdict` | text | required | `attack`, or `mistake` when a visitor reported it. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{"verdict": "attack"}' \
  "$WAF/api/v1/events/RKT-B31C-CCF1/judge"
```

Example answer:

```json
{"message": "This group is marked as an attack."}
```

The answer has one field, `message`, with a sentence that says what happened.

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `422` when a value is not valid or the action is not possible now.

## List alerts

What was noticed since the service started, such as a spike in blocked requests or an upstream that went down. It works without any notification channel.

```
GET /api/v1/alerts
```

Permission: `events:read`.

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/alerts"
```

Example answer:

```json
[
  {
    "time": 1798566215035,
    "kind": "block",
    "app": "shop",
    "text": "4 requests blocked in shop, the last one RKT-1DCC-C6EE POST /login from 203.0.113.77"
  }
]
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `app` | text | Name of the application. |
| `kind` | text | `spike`, `upstream`, `recovered`, `certificate`, `block` or `test`. |
| `text` | text | The text. |
| `time` | number | When it happened, in Unix milliseconds. |

Errors: `401` without a valid token or session, `403` without the permission.

---

Previous: [API: IPs and countries](access.md) · Next: [API: incidents](incidents.md)
