# API: applications

[Rakitra WAF documentation](../README.md) › [HTTP API](README.md)

An application is one site or service behind the firewall. Its settings are explained in [Applications](../configuration/apps.md).

The same tasks in the [CLI](../tutorial/cli/applications.md), the [TUI](../tutorial/tui/applications.md), and the [web panel](../tutorial/web/applications.md).

## List applications

```
GET /api/v1/apps
```

Permission: `apps:read`.

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/apps"
```

Example answer:

```json
[
  {
    "name": "blog",
    "domains": ["blog.example.com"],
    "mode": "detect",
    "upstreams": [{"address": "127.0.0.1:3000", "backup": false, "healthy": true, "active": 0}],
    "requests_per_second": 0.0,
    "blocked": 0
  },
  {
    "name": "shop",
    "domains": ["shop.example.com"],
    "mode": "block",
    "upstreams": [{"address": "127.0.0.1:3000", "backup": false, "healthy": true, "active": 0}],
    "requests_per_second": 0.0,
    "blocked": 11
  }
]
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `blocked` | number | In the last 24 hours. |
| `certificate` | object | Absent when the application does not use TLS. |
| `certificate.acme` | true or false | Whether it is issued and renewed automatically. |
| `certificate.days_left` | number | Absent while there is no certificate yet. |
| `certificate.error` | text | Why the last attempt to get a certificate failed. |
| `certificate.fingerprint` | text | SHA-256 of the certificate. |
| `domains` | list of texts | Domains of the application. |
| `mode` | text | `block`, `detect` or `off`. |
| `name` | text | Name. |
| `paused_until` | number | When protection comes back, while it is off for a limited time. |
| `requests_per_second` | number | Average of the last seconds. |
| `upstreams` | list of objects | Where requests are sent, and whether they answer. |
| `upstreams[].active` | number | Requests in progress. |
| `upstreams[].address` | text | Address of the upstream. |
| `upstreams[].backup` | true or false | Whether this upstream is only used when the others are down. |
| `upstreams[].healthy` | true or false | Whether the upstream answers. |

Errors: `401` without a valid token or session, `403` without the permission.

## Get the settings of an application

```
GET /api/v1/apps/{name}
```

Permission: `config:read`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `name` | path | text | yes | Name of the application. |

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/apps/shop"
```

Example answer, shortened:

```json
{
  "settings": {
    "name": "shop",
    "domains": ["shop.example.com"],
    "upstreams": [{"address": "127.0.0.1:3000", "weight": 1, "backup": false}],
    "balance": "round_robin",
    "upstream_http2": false,
    "upstream_tls": {"verify": true, "server_name": null, "ca": null},
    "health_check": null,
    "timeouts": {"connect_seconds": 5, "read_seconds": 60},
    "client_ip": {"trusted_proxies": ["127.0.0.0/8"], "header": "x-forwarded-for"},
    "websocket": true,
    "tls": null,
    "mode": "block",
    "threshold": 4,
    "on_engine_error": "reject",
    "limits": {
      "url_bytes": 32768,
      "headers": 100,
      "header_bytes": 16384,
      "parameters": 1000,
      "depth": 32,
      "body_bytes": 8388608,
      "text_bytes": 1048576,
      "response_bytes": 262144,
      "inspection_ms": 250
    },
    "access": {
      "default": "allow",
      "allow": [],
      "deny": [],
      "deny_countries": [],
      "only_countries": [],
      "deny_asns": []
    },
    "endpoints": [],
    "login_protection": [
      {
        "name": "login",
        "path": "/login",
        "methods": ["POST"],
        "failure_status": [401, 403],
        "attempts": 3,
        "seconds": 600,
        "lock_seconds": 900,
        "mode": "block"
      }
    ],
    "api": {"schema": {"learn": true, "mode": "detect"}},
    "block_page": {
      "status": 403,
      "title": null,
      "message": null,
      "contact": null,
      "logo": null,
      "html": null,
      "json": null
    }
  },
  "revision": "c43481420ba73c5b",
  "rules": [
    {"id": "sqli-001", "name": "SQL and NoSQL injection", "mode": "block"},
    {"id": "xss-001", "name": "Cross-site scripting", "mode": "block"},
    "..."
  ]
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `revision` | text | Goes with a change, so that it does not overwrite changes of others. |
| `rules` | list of objects | The rules that apply to it. |
| `rules[].id` | text | ID of this item. |
| `rules[].mode` | text | `block`, `detect` or `off`. |
| `rules[].name` | text | Name. |
| `settings` | object | All settings of the application, see [Applications](../configuration/apps.md) |

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it.

Keep `revision` when you want to change something.

## Add an application

A new application starts in detect mode, so it records attacks and blocks nothing.

```
POST /api/v1/apps
```

Permission: `config:write`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `accept_loosening` | true or false | `false` | Also accept changes that weaken protection. Without it the call answers 409 when there are any. |
| `acme` | object | optional | Sets up automatic certificates for the server, when that was not done yet. |
| `acme.accept_terms` | true or false | `false` | Agreement to the terms of service of the certificate authority. |
| `acme.email` | text | optional | Where the authority sends warnings. May be empty. |
| `certificate` | object | optional | Used from then on, instead of what `settings` says about the source of the certificate. |
| `certificate.certificate` | text | required | The certificate, followed by its intermediates. |
| `certificate.key` | text | required | The private key as PEM text. |
| `dry_run` | true or false | `false` | Only show what would change. |
| `logo` | text | optional | An image for the block page, in base64. Used from then on instead of the one in `settings`. |
| `note` | text | optional | Note for the history. |
| `profile` | `wordpress` or `laravel` or `symfony` or `codeigniter` or `php` or `joomla` or `drupal` or `magento` or `nextjs` or `node` or `python` or `rails` or `spring` or `aspnet` or `api` or `general` | optional | Also adds the rules for this kind of application, which only record. |
| `revision` | text | optional | The one the change is based on. Not checked when absent. |
| `secrets` | object | optional | Passwords and secrets of the gate and the CAPTCHA. They are stored apart from the configuration, or only as a hash. |
| `secrets.captcha_secret` | text | optional | The secret key of the CAPTCHA provider. |
| `secrets.gate_password` | text | optional | The shared password of the gate. |
| `secrets.gate_secret` | text | optional | The client secret for OIDC. |
| `settings` | object | optional | All settings of the application, see [Applications](../configuration/apps.md) |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{
    "settings": {"name": "docs", "domains": ["docs.example.com"], "upstreams": ["127.0.0.1:3000"]},
    "profile": "general",
    "note": "New site",
    "dry_run": true
  }' \
  "$WAF/api/v1/apps"
```

Example answer, shortened:

```json
{
  "applied": false,
  "version": null,
  "diff": "--- active\n+++ new\n@@ -82,6 +82,13 @@\n       field: path\n       regex: \"(?i)/\\\\.(?:env|git|svn|hg|aws|ssh|htpasswd|DS_Store)(?:[./]|$)|\\\\.(?:sql|bak|old|swp)(?:\\\\.(?:gz|zip))?$\"\n     apps: [shop]\n+  - id: docs-secret-files\n+    name: \"Secret and backup files\"\n+    note: \"Profile General site\"\n+    when:\n+      field: path\n+      regex: \"(?i)/\\\\.(?:env|git|svn|hg|aws|ssh|htpasswd|DS_Store)(?:[./]|$)|\\\\.(?:sql|bak|old|swp)(?:\\\\.(?:gz|zip))?$\"\n+    apps: [docs]\n \n storage:\n   path: /var/lib/rakitra-waf/rakitra-waf.db\n@@ -106,6 +113,10 @@\n         mode: detect\n     login_protection:\n       - { name: login, path: /login, attempts: 3, failure_status: [401, 403], lock_seconds: 900, methods: [POST], mode: block, seconds: 600 }\n+\n+  - name: docs\n+    domains: [docs.example.com]\n+    upstreams: [\"127.0.0.1:3000\"]\n geoip:\n…",
  "loosened": [],
  "warnings": []
}
```

The answer is a [plan](README.md#plans-and-dry-runs).

Errors: `401` without a valid token or session, `403` without the permission, `409` when the change weakens protection and `accept_loosening` is not `true`, `422` when a value is not valid or the action is not possible now.

Only `name`, `domains`, and `upstreams` are needed in `settings`. All other settings have a default.

To use a certificate from Let's Encrypt, set `settings.tls` to `{"acme": true}`. The first time, also send `acme` with your email address and `accept_terms`. To use your own certificate, send both texts in `certificate`.

## Change an application

Send all settings, not only the ones you change. A setting you leave out goes back to its default. The example reads the settings, changes the threshold, and sends everything back.

```
POST /api/v1/apps/{name}
```

Permission: `config:write`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `name` | path | text | yes | Name of the application. |

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `accept_loosening` | true or false | `false` | Also accept changes that weaken protection. Without it the call answers 409 when there are any. |
| `acme` | object | optional | Sets up automatic certificates for the server, when that was not done yet. |
| `acme.accept_terms` | true or false | `false` | Agreement to the terms of service of the certificate authority. |
| `acme.email` | text | optional | Where the authority sends warnings. May be empty. |
| `certificate` | object | optional | Used from then on, instead of what `settings` says about the source of the certificate. |
| `certificate.certificate` | text | required | The certificate, followed by its intermediates. |
| `certificate.key` | text | required | The private key as PEM text. |
| `dry_run` | true or false | `false` | Only show what would change. |
| `logo` | text | optional | An image for the block page, in base64. Used from then on instead of the one in `settings`. |
| `note` | text | optional | Note for the history. |
| `profile` | `wordpress` or `laravel` or `symfony` or `codeigniter` or `php` or `joomla` or `drupal` or `magento` or `nextjs` or `node` or `python` or `rails` or `spring` or `aspnet` or `api` or `general` | optional | Also adds the rules for this kind of application, which only record. |
| `revision` | text | optional | The one the change is based on. Not checked when absent. |
| `secrets` | object | optional | Passwords and secrets of the gate and the CAPTCHA. They are stored apart from the configuration, or only as a hash. |
| `secrets.captcha_secret` | text | optional | The secret key of the CAPTCHA provider. |
| `secrets.gate_password` | text | optional | The shared password of the gate. |
| `secrets.gate_secret` | text | optional | The client secret for OIDC. |
| `settings` | object | optional | All settings of the application, see [Applications](../configuration/apps.md) |

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/apps/shop" |
  jq '{settings: (.settings | .threshold = 6), revision, note: "Fewer mistakes", dry_run: true}' |
  curl -H "Authorization: Bearer $TOKEN" --json @- "$WAF/api/v1/apps/shop"
```

Example answer:

```json
{
  "applied": false,
  "version": null,
  "diff": "--- active\n+++ new\n@@ -96,7 +96,7 @@\n   - name: shop\n     domains: [shop.example.com]\n     upstreams: [\"127.0.0.1:3000\"]\n-    threshold: 4\n+    threshold: 6\n     client_ip:\n       trusted_proxies: [\"127.0.0.0/8\"]\n     mode: block\n",
  "loosened": ["application shop: threshold 4 becomes 6"],
  "warnings": []
}
```

The answer is a [plan](README.md#plans-and-dry-runs).

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `409` when the change weakens protection and `accept_loosening` is not `true`, `422` when a value is not valid or the action is not possible now.

## Change the mode

`mode` is `block`, `detect`, or `off`. For `off` you must give a reason and a number of hours. The previous mode returns by itself after that time.

```
POST /api/v1/apps/{name}/mode
```

Permission: `apps:mode`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `name` | path | text | yes | Name of the application. |

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `accept_loosening` | true or false | `false` | Also accept changes that weaken protection. Without it the call answers 409 when there are any. |
| `dry_run` | true or false | `false` | Only show the effect. Nothing changes. |
| `hours` | number | optional | Needed for `off`: when the present mode comes back. |
| `mode` | text | optional | `block`, `detect` or `off`. |
| `reason` | text | optional | Needed for `off`. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{"mode": "off", "reason": "Test the upload page", "hours": 2, "dry_run": true}' \
  "$WAF/api/v1/apps/shop/mode"
```

Example answer:

```json
{
  "applied": false,
  "version": null,
  "diff": "--- active\n+++ new\n-mode: block\n+mode: off\n",
  "loosened": ["application shop: mode block becomes off"],
  "warnings": []
}
```

The answer is a [plan](README.md#plans-and-dry-runs).

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `409` when the change weakens protection and `accept_loosening` is not `true`, `422` when a value is not valid or the action is not possible now.

## Remove an application

Its own rules are removed too. Visitors of its domains are refused from then on.

```
POST /api/v1/apps/{name}/remove
```

Permission: `config:write`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `name` | path | text | yes | Name of the application. |

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `accept_loosening` | true or false | `false` | Also accept changes that weaken protection. Without it the call answers 409 when there are any. |
| `dry_run` | true or false | `false` | Only show the effect. Nothing changes. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{"dry_run": true}' \
  "$WAF/api/v1/apps/blog/remove"
```

Example answer, shortened:

```json
{
  "applied": false,
  "version": null,
  "diff": "--- active\n+++ new\n@@ -33,48 +33,6 @@\n     # upload: { max_bytes: 5242880, allow_extensions: [jpg, png, pdf], deny_extensions: [svg] }\n   # Bodies that break their own format. Record first, some clients really send these.\n   - { id: body-001, name: Broken body, detector: malformed_body, mode: detect }\n-  - id: blog-secret-files\n-    name: \"Secret and backup files\"\n-    note: \"Profile WordPress\"\n-    when:\n-      field: path\n-      regex: \"(?i)/\\\\.(?:env|git|svn|hg|aws|ssh|htpasswd|DS_Store)(?:[./]|$)|\\\\.(?:sql|bak|old|swp)(?:\\\\.(?:gz|zip))?$\"\n-    apps: [blog]\n-  - id: blog-wp-config\n-    name: \"wp-config.php copies and debug logs\"\n-    note: \"Profile WordPress\"\n-    when:\n-      field: path\n-      regex: \"(?i)/wp-config[^/]*$|/wp-content/debug\\\\.log$\"\n-    apps: [blog]\n-  - id: blog-wp-upload-php\n-    name: \"PHP run from the upload folder\"\n-    note: \"Profile WordPress\"\n-    when:\n…",
  "loosened": [],
  "warnings": []
}
```

The answer is a [plan](README.md#plans-and-dry-runs).

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `409` when the change weakens protection and `accept_loosening` is not `true`, `422` when a value is not valid or the action is not possible now.

## Test an application

The server looks up the domains, then opens the application through the proxy twice: a normal visit, and a harmless sample attack.

```
POST /api/v1/apps/{name}/check
```

Permission: `config:write`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `name` | path | text | yes | Name of the application. |

```sh
curl -H "Authorization: Bearer $TOKEN" -X POST "$WAF/api/v1/apps/shop/check"
```

Example answer:

```json
{
  "domains": [{"domain": "shop.example.com", "addresses": [], "here": false}],
  "visit": {
    "passed": true,
    "message": "The application answered (HTTP 200)",
    "status": 200,
    "milliseconds": 19,
    "event": null
  },
  "attack": {
    "passed": true,
    "message": "The sample attack was blocked",
    "status": 403,
    "milliseconds": 17,
    "event": "RKT-42F6-7280"
  }
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `attack` | object | A harmless request that looks like an attack. |
| `attack.event` | text | Code of the event that it caused. |
| `attack.message` | text | What happened. |
| `attack.milliseconds` | number | How long the answer took. |
| `attack.passed` | true or false | Whether the result is as expected. |
| `attack.status` | number | Status code of the answer. |
| `domains` | list of objects | Where each domain points. |
| `domains[].addresses` | list of texts | What DNS says. Empty when the name is not known. |
| `domains[].domain` | text | The domain. |
| `domains[].here` | true or false | Whether one of them surely belongs to this server. It does not know its public address behind NAT. |
| `visit` | object | An ordinary request. |
| `visit.event` | text | Code of the event that it caused. |
| `visit.message` | text | What happened. |
| `visit.milliseconds` | number | How long the answer took. |
| `visit.passed` | true or false | Whether the result is as expected. |
| `visit.status` | number | Status code of the answer. |

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `422` when a value is not valid or the action is not possible now.

`here` is `false` when a domain does not point to this server. That is normal while you test on a private network. In detect mode the sample attack is not blocked, and `attack.passed` tells you whether it was recorded.

## Test an upstream

Sends one request to an address, which does not have to belong to an application yet.

```
POST /api/v1/upstream-test
```

Permission: `config:write`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `address` | text | required | Written like in the settings. |
| `settings` | object | required | Settings of the application, used for the connection. See [Applications](../configuration/apps.md) |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{
    "address": "127.0.0.1:3000",
    "settings": {"name": "shop", "domains": ["shop.example.com"], "upstreams": ["127.0.0.1:3000"]}
  }' \
  "$WAF/api/v1/upstream-test"
```

Example answer:

```json
{"status": 200, "milliseconds": 16, "problem": null, "technology": null}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `milliseconds` | number | How long the answer took. |
| `problem` | text | Why it does not work, or may not. |
| `status` | number | Absent when there was no answer. |
| `technology` | text | The id of what the application seems to be built with. A guess. |

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now.

## List locked sign-ins

Who is locked out after too many failed sign-ins, see [sign-in protection](../configuration/apps.md#login-protection).

```
GET /api/v1/apps/{name}/locks
```

Permission: `apps:read`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `name` | path | text | yes | Name of the application. |

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/apps/shop/locks"
```

Example answer:

```json
[
  {
    "id": "6408500842433604016",
    "rule": "login",
    "address": "203.0.113.77",
    "account": "-",
    "seconds_left": 887
  }
]
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `account` | text | The first letter of the username, or `-` when only the address is counted. |
| `address` | text | IP address that is locked out. |
| `id` | text | Text, because the number does not fit in what browsers count with. |
| `rule` | text | The login protection, or `gate` for the login of the gate. |
| `seconds_left` | number | Seconds until the lock ends. |

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it.

## Release a lock

```
POST /api/v1/apps/{name}/locks/{id}/unlock
```

Permission: `apps:mode`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `name` | path | text | yes | Name of the application. |
| `id` | path | text | yes | ID of the item. |

```sh
curl -H "Authorization: Bearer $TOKEN" -X POST "$WAF/api/v1/apps/shop/locks/6408500842433604016/unlock"
```

Example answer:

```json
{"message": "The lock was released."}
```

The answer has one field, `message`, with a sentence that says what happened.

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `422` when a value is not valid or the action is not possible now.

## List what a new application can use

The panel fills its "Add application" form with this: whether the server listens for HTTP and HTTPS, whether Let's Encrypt is set up, and which profiles and technologies there are.

```
GET /api/v1/app-options
```

Permission: `config:read`.

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/app-options"
```

Example answer, shortened:

```json
{
  "profiles": [
    {
      "id": "wordpress",
      "title": "WordPress",
      "rules": [
        "Secret and backup files",
        "wp-config.php copies and debug logs",
        "PHP run from the upload folder",
        "Internal WordPress PHP opened directly",
        "XML-RPC, often used to guess passwords",
        "Username lookup through ?author="
      ]
    },
    {
      "id": "laravel",
      "title": "Laravel",
      "rules": [
        "Secret and backup files",
        "Internal Laravel folders and files",
        "Ignition debug page (CVE-2021-3129)",
        "Debugbar and Telescope"
      ]
    },
    "..."
  ],
  "technologies": [
    {
      "id": "wordpress",
      "title": "WordPress",
      "also": "woocommerce elementor divi",
      "profile": "wordpress",
      "popular": true
    },
    {
      "id": "laravel",
      "title": "Laravel",
      "also": "filament livewire statamic inertia lumen php",
      "profile": "laravel",
      "popular": true
    },
    "..."
  ],
  "http": true,
  "https": true,
  "acme": false
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `acme` | true or false | Whether automatic certificates are set up. |
| `http` | true or false | Whether the proxy listens for HTTP, which automatic certificates need. |
| `https` | true or false | Whether the proxy listens for HTTPS. |
| `profiles` | list of objects | Profiles that can be chosen. |
| `profiles[].id` | `wordpress` or `laravel` or `symfony` or `codeigniter` or `php` or `joomla` or `drupal` or `magento` or `nextjs` or `node` or `python` or `rails` or `spring` or `aspnet` or `api` or `general` | ID of this item. |
| `profiles[].rules` | list of texts | Names of the rules it adds. |
| `profiles[].title` | text | Title. |
| `technologies` | list of objects | Names that people know, each with the profile that fits. |
| `technologies[].also` | text | Other names to find it by, separated by spaces. |
| `technologies[].id` | text | ID of this item. |
| `technologies[].popular` | true or false | Worth showing before anybody searches. |
| `technologies[].profile` | `wordpress` or `laravel` or `symfony` or `codeigniter` or `php` or `joomla` or `drupal` or `magento` or `nextjs` or `node` or `python` or `rails` or `spring` or `aspnet` or `api` or `general` | Rules that fit this technology. |
| `technologies[].title` | text | Title. |

Errors: `401` without a valid token or session, `403` without the permission.

## Preview the block page

The body is a form with one field, `preview`, that holds JSON. The answer is the HTML page. Scripts and images of other sites do not work in it.

```
POST /api/v1/block-page-preview
```

Permission: `config:write`.

The body is a form (`application/x-www-form-urlencoded`):

| Field | Type | Default | Meaning |
|---|---|---|---|
| `preview` | text | required | `BlockPagePreview` as JSON. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --data-urlencode 'preview={"title":"Request blocked","message":"Contact us if this is a mistake.","contact":"help@example.com"}' \
  "$WAF/api/v1/block-page-preview"
```

Example answer, shortened:

```
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
…
```

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now.

| Field in `preview` | Meaning |
|---|---|
| `title` | Title of the page, up to 100 characters |
| `message` | Text under the title, up to 1,000 characters |
| `contact` | Email address, phone number, or web address, up to 200 characters |
| `html` | Your own page instead of the standard one. It must contain `{{id}}` |
| `logo` | Image as a `data:` address, up to 32 KB |

---

Previous: [API: users and tokens](users-and-tokens.md) · Next: [API: rules](rules.md)
