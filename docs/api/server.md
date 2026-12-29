# API: server

[Rakitra WAF documentation](../README.md) › [HTTP API](README.md)

## Check that the server works

For a load balancer or a monitoring tool.

```
GET /api/v1/health
```

No sign-in is needed.

```sh
curl "$WAF/api/v1/health"
```

Example answer:

```json
{"status": "ok", "version": "0.1.0-alpha.0", "uptime_seconds": 500, "apps": 2}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `apps` | number | Number of applications that the caller may see. 0 without signing in. |
| `status` | text | `ok` while the service is running. |
| `uptime_seconds` | number | Seconds since the start. |
| `version` | text | Version of the program. |

`status` is `ok` when the server runs.

## Get the version

```
GET /api/v1/version
```

No sign-in is needed.

```sh
curl "$WAF/api/v1/version"
```

Example answer:

```json
{"name": "rakitra-waf", "version": "0.1.0-alpha.0"}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `name` | text | Name. |
| `version` | text | Version of the program. |

## Run the security check

Looks for ways around the protection, such as an application that can be reached without the firewall. It changes nothing. See the [CLI](../tutorial/cli/security-check-and-cluster.md#doctor), the [TUI](../tutorial/tui/security-check-and-cluster.md), or the [web panel](../tutorial/web/security-check-and-cluster.md).

```
GET /api/v1/doctor
```

Permission: `doctor:read`.

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/doctor"
```

Example answer, shortened:

```json
[
  {
    "level": "medium",
    "app": "blog",
    "title": "No HTTPS",
    "evidence": "This application has no tls section",
    "impact": "Passwords and cookies can be read on the network, unless a proxy in front handles HTTPS.",
    "fix": "Add tls with acme: true, or your own certificate."
  },
  {
    "level": "medium",
    "app": "shop",
    "title": "Client IP headers can be forged",
    "evidence": "trusted_proxies 127.0.0.0/8 is very wide",
    "impact": "Anyone on that network can claim to be another IP and get past the IP lists.",
    "fix": "List only the addresses of the CDN or proxy actually in front of Rakitra WAF."
  },
  "..."
]
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `app` | text | Name of the application. |
| `evidence` | text | What was seen. |
| `fix` | text | How to fix it. Empty when it is fine. |
| `impact` | text | What could happen. Empty when it is fine. |
| `level` | text | `critical`, `medium`, `info` or `ok`. |
| `title` | text | Title. |

Errors: `401` without a valid token or session, `403` without the permission.

`level` is `critical`, `medium`, `info`, or `ok`. For `ok`, `impact` and `fix` are empty.

## Get the state of the cluster

`role` is `controller`, `node`, or `null` when this server is not part of a [cluster](../configuration/cluster.md).

```
GET /api/v1/cluster
```

Permission: `config:read`.

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/cluster"
```

Example answer:

```json
{
  "role": "controller",
  "revision": "9101d143e829d8ec",
  "controller": null,
  "synced": null,
  "problem": "",
  "nodes": [
    {
      "name": "node-1",
      "seen": 1798566600000,
      "current": true,
      "version": "0.1.0-alpha.0",
      "problem": ""
    }
  ]
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `controller` | text | On a node: where the configuration comes from, and when it last asked successfully. |
| `nodes` | list of objects | On the control plane. |
| `nodes[].current` | true or false | Whether it runs the newest configuration. |
| `nodes[].name` | text | Name. |
| `nodes[].problem` | text | What is wrong. Empty when all is well. |
| `nodes[].seen` | number | Absent when it did not connect since the control plane started. |
| `nodes[].version` | text | Version of the program. |
| `problem` | text | What is wrong. Empty when all is well. |
| `revision` | text | Of the configuration that is distributed, or that this node runs. |
| `role` | text | `controller` or `node`. Absent on a single server. |
| `synced` | number | When this node last got its configuration, in Unix milliseconds. |

Errors: `401` without a valid token or session, `403` without the permission.

---

Previous: [API: configuration](configuration.md) · Next: [Development](../development/README.md)
