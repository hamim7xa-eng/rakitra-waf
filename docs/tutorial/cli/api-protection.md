# API protection in the CLI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [CLI tutorial](README.md)

Rakitra WAF can learn which addresses and fields your API uses, and then find requests that do not fit. The same topic for the [TUI](../tui/api-protection.md) and the [web panel](../web/api-protection.md). All settings, also for GraphQL, gRPC, and WebSocket, are in [API protection](../../configuration/apps.md#api-protection).

## From learning to blocking

1. Let it learn. Only names and types are remembered, never values:

   ```sh
   rakitra-waf app set shop api.schema.learn=true
   ```

2. Use the API for a few days, or run your own tests against it. Only requests that your application answers with success are learned.

3. Look at what was learned:

   ```sh
   rakitra-waf schema show shop > shop-api.json
   ```

4. Read the file and correct it. Remove addresses that should not exist. Add fields that are used so rarely that nobody sent them yet.

5. Save the corrected file on the server:

   ```sh
   rakitra-waf schema approve shop --file shop-api.json
   ```

6. Use it in detect mode. The answer of step 5 gives you the path of the file:

   ```sh
   rakitra-waf app set shop api.schema='{"file":"/var/lib/rakitra-waf/schemas/shop-99e7e8081c3a54f5.json","mode":"detect"}'
   ```

7. Look at the requests that do not fit. If they are normal, correct the file and repeat step 5:

   ```sh
   rakitra-waf events list --app shop --rule openapi
   ```

8. Start to block:

   ```sh
   rakitra-waf app set shop api.schema.mode=block
   ```

## schema show

Prints what was learned, as an OpenAPI 3 document.

```
rakitra-waf schema show [OPTIONS] <NAME>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<NAME>` | required | Name of the application. |

```console
$ rakitra-waf schema show shop
Failed: no schema has been learned for "shop" yet. Turn on api.schema.learn, then wait for a successful request
```

`x-observed-requests` says how many requests this was learned from. A low number means that you should look twice. A part of an address that changes, such as the number of a product, becomes a parameter like `{id1}`.

Before anything was learned:

```console
$ rakitra-waf schema show blog
Failed: no schema has been learned for "blog" yet. Turn on api.schema.learn, then wait for a successful request
```

## schema approve

Saves a schema on the server. It does not use the schema yet. The answer shows the setting for that.

```
rakitra-waf schema approve [OPTIONS] <NAME>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<NAME>` | required | Name of the application. |
| `--file <FILE>` | not set | The edited document. Without this, what was learned is saved as is. |

```console
$ rakitra-waf schema approve shop
Saved to /var/lib/rakitra-waf/schemas/shop-99e7e8081c3a54f5.json
Use it by adding this to the settings of application shop:
  api:
    schema: { file: /var/lib/rakitra-waf/schemas/shop-99e7e8081c3a54f5.json, mode: detect }
```

Without `--file`, everything that was learned is approved as it is. If someone sent odd requests while it was learning, they are in there too, so read it first.

You can also use an OpenAPI document that your developers already have:

```sh
rakitra-waf schema approve shop --file openapi.json
```

## GraphQL, gRPC, and WebSocket

```sh
# Refuse GraphQL queries that are nested deeper than 8
rakitra-waf app set shop api.graphql='{"path":"/graphql","max_depth":8,"introspection":false,"mode":"detect"}'

# Refuse WebSocket messages over 32 KB, and inspect the others
rakitra-waf app set shop api.websocket='{"max_message_bytes":32768}'
```

For gRPC, copy the descriptor file to the server first:

```sh
rakitra-waf app set shop api.grpc='{"descriptor":"/etc/rakitra-waf/service.protoset","mode":"detect"}'
```

Their events have the rule IDs `graphql` and `grpc`:

```sh
rakitra-waf events list --rule graphql
```

---

Previous: [Bots, limits, and gate in the CLI](bots-limits-and-gate.md) · Next: [Events in the CLI](events.md)
