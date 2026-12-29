# API: rules

[Rakitra WAF documentation](../README.md) › [HTTP API](README.md)

A rule says what to look for in a request and what to do then. The settings of a rule are explained in [Rules](../configuration/rules.md).

The same tasks in the [CLI](../tutorial/cli/rules.md), the [TUI](../tutorial/tui/rules.md), and the [web panel](../tutorial/web/rules.md).

## List rules

```
GET /api/v1/rules
```

Permission: `rules:read`.

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/rules"
```

Example answer, shortened:

```json
[
  {
    "id": "sqli-001",
    "name": "SQL and NoSQL injection",
    "detector": "sql_injection",
    "mode": "block",
    "action": "score",
    "score": 5,
    "apps": [],
    "note": null,
    "expires": null,
    "ended": false,
    "hits": 3
  },
  {
    "id": "xss-001",
    "name": "Cross-site scripting",
    "detector": "xss",
    "mode": "block",
    "action": "score",
    "score": 5,
    "apps": [],
    "note": null,
    "expires": null,
    "ended": false,
    "hits": 3
  },
  "..."
]
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `action` | `score` or `block` or `allow` | What happens when the rule matches. |
| `apps` | list of texts | All applications when empty. |
| `detector` | `command_injection` or `crlf` or `data_leak` or `error_leak` or `ldap_injection` or `malformed_body` or `path_traversal` or `sql_injection` or `ssrf` or `upload` or `webshell` or `xpath_injection` or `xss` or `xxe` | Absent for rules with their own condition. |
| `ended` | true or false | Whether the expiry date of the rule has passed. |
| `expires` | text | The last day it has an effect, in UTC. |
| `hits` | number | Events in the last 7 days. Absent when they cannot be read. |
| `id` | text | ID of this item. |
| `mode` | `off` or `detect` or `block` | `off`, `detect`, or `block` |
| `name` | text | Name. |
| `note` | text | Note for the history. |
| `score` | number | Points the rule adds. |

Errors: `401` without a valid token or session, `403` without the permission.

## Get one rule

The answer has the settings as JSON and the same rule as YAML.

```
GET /api/v1/rules/{id}
```

Permission: `config:read`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes | ID of the item. |

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/rules/xss-001"
```

Example answer:

```json
{
  "settings": {
    "id": "xss-001",
    "name": "Cross-site scripting",
    "detector": "xss",
    "when": null,
    "mode": "block",
    "action": "score",
    "score": 5,
    "apps": [],
    "upload": null,
    "note": null,
    "expires": null
  },
  "revision": "9101d143e829d8ec",
  "yaml": "id: xss-001\nname: \"Cross-site scripting\"\ndetector: xss\nmode: block\n"
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `revision` | text | Goes with a change, so that it does not overwrite changes of others. |
| `settings` | object | All settings of the rule, see [Rules](../configuration/rules.md) |
| `yaml` | text | The rule as YAML. |

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it.

## Add a rule

The rule starts in detect mode. To let it block, change it afterwards.

```
POST /api/v1/rules
```

Permission: `config:write`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `accept_loosening` | true or false | `false` | Also accept changes that weaken protection. Without it the call answers 409 when there are any. |
| `dry_run` | true or false | `false` | Only show what would change. |
| `note` | text | optional | Note for the history. |
| `revision` | text | optional | The one the change is based on. Not checked when absent. |
| `settings` | object | optional | All settings of the rule, see [Rules](../configuration/rules.md) |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{
    "settings": {
      "id": "block-old-export",
      "name": "Old export page",
      "when": {"field": "path", "equals": "/export.php"},
      "score": 5,
      "apps": ["shop"]
    },
    "note": "Old page is gone",
    "dry_run": true
  }' \
  "$WAF/api/v1/rules"
```

Example answer:

```json
{
  "applied": false,
  "version": null,
  "diff": "--- active\n+++ new\n@@ -82,6 +82,12 @@\n       field: path\n       regex: \"(?i)/\\\\.(?:env|git|svn|hg|aws|ssh|htpasswd|DS_Store)(?:[./]|$)|\\\\.(?:sql|bak|old|swp)(?:\\\\.(?:gz|zip))?$\"\n     apps: [shop]\n+  - id: block-old-export\n+    name: \"Old export page\"\n+    when:\n+      equals: /export.php\n+      field: path\n+    apps: [shop]\n \n storage:\n   path: /var/lib/rakitra-waf/rakitra-waf.db\n",
  "loosened": [],
  "warnings": []
}
```

The answer is a [plan](README.md#plans-and-dry-runs).

Errors: `401` without a valid token or session, `403` without the permission, `409` when the change weakens protection and `accept_loosening` is not `true`, `422` when a value is not valid or the action is not possible now.

## Change a rule

Send all settings of the rule. The example reads them first and changes the score.

```
POST /api/v1/rules/{id}
```

Permission: `config:write`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes | ID of the item. |

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `accept_loosening` | true or false | `false` | Also accept changes that weaken protection. Without it the call answers 409 when there are any. |
| `dry_run` | true or false | `false` | Only show what would change. |
| `note` | text | optional | Note for the history. |
| `revision` | text | optional | The one the change is based on. Not checked when absent. |
| `settings` | object | optional | All settings of the rule, see [Rules](../configuration/rules.md) |

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/rules/xss-001" |
  jq '{settings: (.settings | .score = 4), revision, dry_run: true}' |
  curl -H "Authorization: Bearer $TOKEN" --json @- "$WAF/api/v1/rules/xss-001"
```

Example answer:

```json
{
  "applied": false,
  "version": null,
  "diff": "--- active\n+++ new\n@@ -17,7 +17,7 @@\n # An application in detect mode only records, block mode rejects.\n rules:\n   - { id: sqli-001, name: SQL and NoSQL injection, detector: sql_injection, mode: block }\n-  - { id: xss-001, name: Cross-site scripting, detector: xss, mode: block }\n+  - { id: xss-001, name: Cross-site scripting, detector: xss, mode: block, score: 4 }\n   - { id: rce-001, name: Command and code execution, detector: command_injection, mode: block }\n   - { id: traversal-001, name: Path traversal, detector: path_traversal, mode: block }\n   - { id: ssrf-001, name: Server-side request forgery, detector: ssrf, mode: block }\n",
  "loosened": ["rule xss-001: score 5 becomes 4"],
  "warnings": []
}
```

The answer is a [plan](README.md#plans-and-dry-runs).

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `409` when the change weakens protection and `accept_loosening` is not `true`, `422` when a value is not valid or the action is not possible now.

## Remove a rule

```
POST /api/v1/rules/{id}/remove
```

Permission: `config:write`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes | ID of the item. |

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `accept_loosening` | true or false | `false` | Also accept changes that weaken protection. Without it the call answers 409 when there are any. |
| `dry_run` | true or false | `false` | Only show the effect. Nothing changes. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{"dry_run": true}' \
  "$WAF/api/v1/rules/body-001/remove"
```

Example answer:

```json
{
  "applied": false,
  "version": null,
  "diff": "--- active\n+++ new\n@@ -32,7 +32,6 @@\n     mode: block\n     # upload: { max_bytes: 5242880, allow_extensions: [jpg, png, pdf], deny_extensions: [svg] }\n   # Bodies that break their own format. Record first, some clients really send these.\n-  - { id: body-001, name: Broken body, detector: malformed_body, mode: detect }\n   - id: blog-secret-files\n     name: \"Secret and backup files\"\n     note: \"Profile WordPress\"\n",
  "loosened": ["rule body-001 was removed"],
  "warnings": []
}
```

The answer is a [plan](README.md#plans-and-dry-runs).

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `409` when the change weakens protection and `accept_loosening` is not `true`, `422` when a value is not valid or the action is not possible now.

Rules `graphql`, `grpc`, and `openapi`, and rules of a rule set, cannot be changed here. They belong to other settings.

## Convert a rule between JSON and YAML

Send `settings` to get YAML, or `yaml` to get settings. When the YAML has a mistake, `error` and `line` say where.

```
POST /api/v1/rule-text
```

Permission: `config:read`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `settings` | object | optional | The rule to write as YAML. |
| `yaml` | text | optional | The rule as YAML. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{
    "settings": {
      "id": "block-old-export",
      "name": "Old export page",
      "when": {"field": "path", "equals": "/export.php"},
      "score": 5,
      "apps": ["shop"]
    }
  }' \
  "$WAF/api/v1/rule-text"
```

Example answer:

```json
{
  "settings": {
    "id": "block-old-export",
    "name": "Old export page",
    "detector": null,
    "when": {"field": "path", "equals": "/export.php"},
    "mode": "detect",
    "action": "score",
    "score": 5,
    "apps": ["shop"],
    "upload": null,
    "note": null,
    "expires": null
  },
  "yaml": "id: block-old-export\nname: \"Old export page\"\nwhen:\n  equals: /export.php\n  field: path\napps: [shop]\n",
  "line": null,
  "error": null
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `error` | text | What is wrong, when something is. |
| `line` | number | Where the text is wrong, counted from 1. |
| `settings` | object | Absent when the text is wrong. |
| `yaml` | text | The rule as YAML. |

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now.

## Try a rule

Compares a rule with a request you make up. Nothing is sent to an application, and the rule does not have to exist.

```
POST /api/v1/rule-test
```

Permission: `config:read`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `body` | text | optional | Body of the made-up request. |
| `client` | text | optional | IP address. |
| `headers` | list of pairs | optional | Headers as pairs of name and value. |
| `method` | text | optional | HTTP method. |
| `settings` | object | optional | The rule to try, see [Rules](../configuration/rules.md) |
| `target` | text | optional | Path and query. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{
    "settings": {
      "id": "block-old-export",
      "name": "Old export page",
      "when": {"field": "path", "equals": "/export.php"},
      "score": 5,
      "apps": ["shop"]
    },
    "method": "GET",
    "target": "/export.php"
  }' \
  "$WAF/api/v1/rule-test"
```

Example answer:

```json
{"matched": true, "location": "path", "comparisons": [{"place": "1", "holds": true}]}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `comparisons` | list of objects | Each comparison in the condition, whether the rule matched or not. |
| `comparisons[].holds` | true or false | Whether the comparison is true for the request. |
| `comparisons[].place` | text | Its number in the condition: `2`, or `2.1` inside a group. |
| `location` | text | For example `query:id`. Absent when no single value matched. |
| `matched` | true or false | Whether the rule matches the request. |

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now.

`comparisons` shows each condition of the rule, so you can see which one failed.

## List rule sets

Rule sets are files with ModSecurity rules, such as the OWASP Core Rule Set. `skipped` lists lines that have no effect.

```
GET /api/v1/rule-sets
```

Permission: `config:read`.

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/rule-sets"
```

Example answer:

```json
[
  {
    "id": "crs",
    "path": "/etc/rakitra-waf/crs",
    "mode": "detect",
    "paranoia": 1,
    "rules": 612,
    "skipped": [
      {
        "file": "REQUEST-922-MULTIPART-ATTACK.conf",
        "line": 34,
        "rule": 922100,
        "reason": "operator @inspectFile is not supported"
      }
    ],
    "error": null
  }
]
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `error` | text | Why the set cannot be read. |
| `id` | text | ID of this item. |
| `mode` | text | `off`, `detect`, or `block` |
| `paranoia` | number | Paranoia level, from 1 to 4. |
| `path` | text | Path of the file or folder on the server. |
| `rules` | number | Rules that are used. |
| `skipped` | list of objects | Lines that have no effect. |
| `skipped[].file` | text | Name of the file. |
| `skipped[].line` | number | Line number in the file. |
| `skipped[].reason` | text | Why the line has no effect. |
| `skipped[].rule` | number | ID of the rule on that line. |

Errors: `401` without a valid token or session, `403` without the permission.

## List feeds

Threat feeds and virtual patches that are set up under [`feeds`](../configuration/rules.md#feeds).

```
GET /api/v1/feeds
```

Permission: `config:read`.

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/feeds"
```

Example answer:

```json
{
  "threat": [{"name": "bad-addresses", "mode": "detect", "addresses": 1204, "updated": 1798566600000}],
  "patch_version": 3,
  "patches": [
    {
      "id": "cve-2026-0001",
      "name": "Example plugin upload",
      "note": null,
      "applied": "detect",
      "changed": false
    }
  ]
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `patch_version` | number | Version of the patch package. |
| `patches` | list of objects | Patches in the package. |
| `patches[].applied` | text | The mode it is applied in, when it is. |
| `patches[].changed` | true or false | The package has another condition than the applied one. |
| `patches[].id` | text | ID of this item. |
| `patches[].name` | text | Name. |
| `patches[].note` | text | What the patch author wrote about it. |
| `threat` | list of objects | Lists of known bad addresses. |
| `threat[].addresses` | number | How many addresses the feed has. |
| `threat[].mode` | text | `off`, `detect`, or `block` |
| `threat[].name` | text | Name. |
| `threat[].updated` | number | Seconds since 1970 of the last download. |

Errors: `401` without a valid token or session, `403` without the permission.

## Download the patch package

Downloads the package and checks its signature. Nothing is applied.

```
POST /api/v1/feeds/patches/check
```

Permission: `config:write`.

```sh
curl -H "Authorization: Bearer $TOKEN" -X POST "$WAF/api/v1/feeds/patches/check"
```

The answer is the same list as `GET /feeds`. Without `feeds.patches` in the configuration file, the call fails:

```json
{"error": "feeds.patches is not set"}
```

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now.

## Apply or remove a patch

`mode` is `detect` or `block`. Send `null` to remove the patch.

```
POST /api/v1/feeds/patches/{id}
```

Permission: `config:write`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes | ID of the item. |

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `mode` | text | optional | `block` or `detect`. Absent removes the patch. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{"mode": "detect"}' \
  "$WAF/api/v1/feeds/patches/cve-2026-0001"
```

The answer is the same list as `GET /feeds`, with the new state of the patch. When there is no such patch, the call fails:

```json
{"error": "there is no patch \"cve-2026-0001\""}
```

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `422` when a value is not valid or the action is not possible now.

---

Previous: [API: applications](apps.md) · Next: [API: IPs and countries](access.md)
