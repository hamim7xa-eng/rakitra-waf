# Plugins and eBPF

[Rakitra WAF documentation](../README.md) › [Configuration](README.md)

## Plugins

A plugin is a small WebAssembly program with your own check. Use one when the [conditions of a rule](rules.md#your-own-conditions) are not enough, for example to check a signature. A plugin cannot open files, use the network, or see the clock.

```yaml
plugins:
  - name: marker
    file: /etc/rakitra-waf/plugins/marker.wat
    mode: detect
    action: block
```

| Setting | Default | Meaning |
|---|---|---|
| `name` | required | Name in events. Small letters, digits, and `-` |
| `file` | required | The `.wasm` or `.wat` file |
| `mode` | `detect` | `detect`, `block`, or `off` |
| `action` | `score` | The same as for a [rule](rules.md#settings-of-a-rule) |
| `score` | `5` | Points for `action: score` |
| `apps` | `[]` | Only these applications. All when empty |
| `settings` | `{}` | Passed to the plugin as it is |
| `memory_mb` | `16` | Memory for one request, 1 to 256 |
| `fuel_millions` | `10` | How many instructions one request may use, in millions, 1 to 1000. A plugin that needs more is stopped |

### Try the example

[marker.wat](../../examples/plugins/marker.wat) matches requests that contain the text `rakitra-test-plugin`.

1. Copy it to the server:

   ```sh
   sudo install -D -m 644 examples/plugins/marker.wat /etc/rakitra-waf/plugins/marker.wat
   ```

2. The systemd service forbids memory that is both writable and executable, which plugins need. Allow it with `sudo systemctl edit rakitra-waf`:

   ```ini
   [Service]
   MemoryDenyWriteExecute=false
   ```

   This makes the service a little less protected, so do it only when you use plugins.

3. Add the section from above to the configuration file, then restart: `sudo systemctl restart rakitra-waf`

4. Send a request that matches, and look for it:

   ```sh
   curl -H 'Host: shop.example.com' 'http://127.0.0.1/?q=rakitra-test-plugin'
   sudo rakitra-waf events list --since 1h
   ```

### Write your own

The module has no imports and exports three things:

| Export | Meaning |
|---|---|
| `memory` | The memory of the module |
| `rk_alloc(length: i32) -> i32` | Returns the address of `length` free bytes |
| `rk_inspect(address: i32, length: i32) -> i32` | Returns 1 when the request matches, otherwise 0 |

Rakitra WAF writes the request as JSON to the address from `rk_alloc`, then calls `rk_inspect`:

```json
{
  "method": "GET",
  "path": "/search",
  "query": "q=shoes",
  "headers": [["host", "shop.example.com"]],
  "body": "",
  "client_ip": "203.0.113.9",
  "country": "ID",
  "settings": {}
}
```

Every request gets a new copy of the module, so nothing is remembered between requests. Any language that compiles to WebAssembly works, such as Rust with the target `wasm32-unknown-unknown`.

## eBPF

A small program in the Linux kernel that counts TCP events: packets that had to be sent again, incoming connections, and failed connections. The numbers appear in the [metrics](integrations.md#metrics). Rakitra WAF works fully without it.

```yaml
ebpf:
  enabled: true
  program: /usr/local/lib/rakitra-waf/rakitra-probe
```

| Setting | Default | Meaning |
|---|---|---|
| `enabled` | `false` | Whether the program is loaded |
| `program` | absent | Path of the program |

It needs Linux 5.8 or newer and two extra permissions for the service. [ebpf/README.md](../../ebpf/README.md) explains how to build it and how to give the permissions. When it cannot be loaded, the log says `eBPF is not used`, and everything else works.

---

Previous: [Cluster](cluster.md) · Next: [HTTP API](../api/README.md)
