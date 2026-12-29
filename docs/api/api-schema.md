# API: API schemas

[Rakitra WAF documentation](../README.md) › [HTTP API](README.md)

Rakitra WAF can learn what requests to your API look like, and write that down as an OpenAPI document. After you have checked the document, it can refuse requests that do not fit. See [API protection](../configuration/apps.md#api-protection).

The same tasks in the [CLI](../tutorial/cli/api-protection.md), the [TUI](../tutorial/tui/api-protection.md), and the [web panel](../tutorial/web/api-protection.md).

## Get the learned schema

Needs `api.schema.learn: true` in the application.

```
GET /api/v1/apps/{name}/schema
```

Permission: `apps:read`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `name` | path | text | yes | Name of the application. |

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/apps/shop/schema"
```

Example answer:

```json
{
  "info": {"title": "shop", "version": "learned"},
  "openapi": "3.0.3",
  "paths": {
    "/api/orders": {
      "get": {
        "parameters": [{"in": "query", "name": "limit", "required": true, "schema": {"type": "integer"}}],
        "responses": {"default": {"description": ""}},
        "x-observed-requests": 3
      },
      "post": {
        "requestBody": {
          "content": {
            "application/json": {
              "schema": {
                "properties": {"amount": {"type": "integer"}, "product": {"type": "integer"}},
                "required": ["amount", "product"],
                "type": "object"
              }
            }
          },
          "required": true
        },
        "responses": {"default": {"description": ""}},
        "x-observed-requests": 3
      }
    },
    "/api/products/{id1}": {
      "get": {
        "parameters": [{"in": "path", "name": "id1", "required": true, "schema": {"type": "string"}}],
        "responses": {"default": {"description": ""}},
        "x-observed-requests": 3
      }
    }
  }
}
```

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it.

`x-observed-requests` tells you how many requests an operation is based on.

## Save a checked schema

Send the document after you have read and corrected it. The answer has the path of the saved file. Set `api.schema.file` of the application to that path to use it.

```
POST /api/v1/apps/{name}/schema/approve
```

Permission: `config:write`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `name` | path | text | yes | Name of the application. |

The body is a JSON object.

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json @shop-openapi.json \
  "$WAF/api/v1/apps/shop/schema/approve"
```

Example answer:

```json
{"path": "/var/lib/rakitra-waf/schemas/shop-42742c5aee6bfd86.json"}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `path` | text | Path on the server where the document was saved. |

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `422` when a value is not valid or the action is not possible now.

## Get the schema in use

```
GET /api/v1/apps/{name}/schema/approved
```

Permission: `config:read`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `name` | path | text | yes | Name of the application. |

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/apps/shop/schema/approved"
```

Example answer:

```json
{
  "info": {"title": "shop", "version": "learned"},
  "openapi": "3.0.3",
  "paths": {
    "/api/orders": {
      "get": {
        "parameters": [{"in": "query", "name": "limit", "required": true, "schema": {"type": "integer"}}],
        "responses": {"default": {"description": ""}},
        "x-observed-requests": 3
      },
      "post": {
        "requestBody": {
          "content": {
            "application/json": {
              "schema": {
                "properties": {"amount": {"type": "integer"}, "product": {"type": "integer"}},
                "required": ["amount", "product"],
                "type": "object"
              }
            }
          },
          "required": true
        },
        "responses": {"default": {"description": ""}},
        "x-observed-requests": 3
      }
    },
    "/api/products/{id1}": {
      "get": {
        "parameters": [{"in": "path", "name": "id1", "required": true, "schema": {"type": "string"}}],
        "responses": {"default": {"description": ""}},
        "x-observed-requests": 3
      }
    }
  }
}
```

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it.

Without `api.schema.file`, the call answers `404` with `"shop" has no approved schema`.

---

Previous: [API: replay and readiness](replay-and-readiness.md) · Next: [API: AI Advisor and AI chat](advisor-and-chat.md)
