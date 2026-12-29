# Configuration and history in the CLI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [CLI tutorial](README.md)

Every change becomes a version that you can compare and go back to. The commands start with `rakitra-waf config`. The same topic for the [TUI](../tui/configuration-and-history.md) and the [web panel](../web/configuration-and-history.md). The settings themselves are in [Configuration](../../configuration/README.md).

## Edit the file by hand

1. Edit it:

   ```sh
   sudo nano /etc/rakitra-waf/rakitra-waf.yaml
   ```

2. Check it. This finds typing mistakes before they do harm:

   ```sh
   rakitra-waf config check
   ```

3. Use it:

   ```sh
   rakitra-waf reload
   ```

## Undo a mistake

Since this morning, customers complain about blocked orders.

1. See what changed:

   ```sh
   rakitra-waf config history
   ```

2. Compare the version from before with the latest one:

   ```sh
   rakitra-waf config diff 26
   ```

3. Go back:

   ```sh
   rakitra-waf config rollback 26
   ```

## config check

Reads the file and reports whether it is valid. It does not need the service, and it changes nothing.

```
rakitra-waf config check [OPTIONS]
```

| Argument or option | Default | Meaning |
|---|---|---|
| `--config <CONFIG>` | `/etc/rakitra-waf/rakitra-waf.yaml` | Configuration file to check. |

```console
$ rakitra-waf config check
The configuration is valid. Applications: 2, rules: 19.
```

A mistake is shown with its line. The exit code is 1:

```console
$ rakitra-waf config check --config bad.yaml
invalid YAML: error: line 6 column 1: unknown field `thresold`, expected one of `version`, `proxy`, `admin`, `logging`, `storage`, `acme`, `geoip`, `metrics`, `notifications`, `syslog`, `backup`, `update`, `advisor`, `apps`, `rules`, `rule_sets`, `feeds`, `cluster`, `shared_limits`, `plugins`, `ebpf`, `kubernetes`
 --> <input>:6:1
  |
4 | # Check: rakitra-waf config check
5 | version: 1
6 | thresold: 2
  | ^ unknown field `thresold`, expected one of `version`, `proxy`, `admin`, `logging`, `storage`, `acme`, `geoip`, `metrics`, `notifications`, `syslog`, `backup`, `update`, `advisor`, `apps`, `rules`, `rule_sets`, `feeds`, `cluster`, `shared_limits`, `plugins`, `ebpf`, `kubernetes`
7 |
8 | proxy:
...
```

## reload

Makes the running service read the file again. Connections stay open. If the file has a mistake, the old settings stay active.

```
rakitra-waf reload [OPTIONS]
```

It has no options of its own.

```console
$ rakitra-waf reload
Configuration reloaded. Applications: 2.
```

Some settings need a restart. The answer then says so, and [What needs a restart](../../configuration/README.md#what-needs-a-restart) lists them.

## config history

```
rakitra-waf config history [OPTIONS]
```

It has no options of its own.

```console
$ rakitra-waf config history
  26  2026-12-30 00:40 +07:00  alex (uid 1000)  turn off syslog
  25  2026-12-30 00:40 +07:00  alex (uid 1000)  set up syslog
  24  2026-12-30 00:40 +07:00  alex (uid 1000)  changed notification settings
  23  2026-12-30 00:40 +07:00  alex (uid 1000)  changed notification settings
  22  2026-12-30 00:40 +07:00  alex (uid 1000)  changed notification settings
  21  2026-12-30 00:40 +07:00  alex (uid 1000)  turned metrics off
  20  2026-12-30 00:40 +07:00  alex (uid 1000)  changed metrics settings
  19  2026-12-30 00:40 +07:00  alex (uid 1000)  set up backup
  18  2026-12-30 00:40 +07:00  alex (uid 1000)  changed data and privacy settings
  17  2026-12-30 00:40 +07:00  alex (uid 1000)  revoked exception 3
...
```

The columns are the number of the version, the time, who made it, and the note. `system` is the service itself.

## config show

Prints the whole file of one version.

```
rakitra-waf config show [OPTIONS] <VERSION>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<VERSION>` | required | Number of the version, from `config history` |

```sh
rakitra-waf config show 12
rakitra-waf config show 12 > old.yaml
```

## config diff

Shows what is different between two versions.

```
rakitra-waf config diff [OPTIONS] <FROM> [TO]
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<FROM>` | required | Number of the older version. |
| `[TO]` | optional | Number of the newer version. The latest version when left out. |

```console
$ rakitra-waf config diff 4 5
--- version 4
+++ version 5
@@ -94,4 +94,4 @@
   - name: shop
     domains: [shop.example.com]
     upstreams: ["127.0.0.1:3000"]
-    threshold: 7
+    threshold: 5
```

With one number, it compares that version with the latest one.

## config apply

Replaces the whole configuration with a file from your computer. It also works from another computer, where you cannot edit the file on the server.

```
rakitra-waf config apply [OPTIONS] <FILE>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<FILE>` | required | The new configuration file on this computer. |
| `--note <NOTE>` | empty | Note for the history. |
| `--accept-loosening` | off | With --yes: also accept changes that weaken protection. |
| `--dry-run` | off | Only show the effect. Nothing changes. |
| `--yes` | off | Do not ask for confirmation. |

```console
$ rakitra-waf config apply new.yaml --dry-run
--- active
+++ new
@@ -96,7 +96,7 @@
   - name: shop
     domains: [shop.example.com]
     upstreams: ["127.0.0.1:3000"]
-    threshold: 5
+    threshold: 4
     client_ip:
       trusted_proxies: ["127.0.0.0/8"]
     mode: block
```

```console
$ rakitra-waf config apply new.yaml --yes --note Stricter
Applied as version 27.
```

Try it on recorded requests first, with [`replay`](replay-and-readiness.md#replay).

## config rollback

Makes an old version the active one. The history stays: going back is itself a new version.

```
rakitra-waf config rollback [OPTIONS] <VERSION>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<VERSION>` | required | Number of the version to go back to, from `config history` |
| `--accept-loosening` | off | With --yes: also accept changes that weaken protection. |
| `--dry-run` | off | Only show the effect. Nothing changes. |
| `--yes` | off | Do not ask for confirmation. |

```console
$ rakitra-waf config rollback 5 --dry-run
--- active
+++ new
@@ -85,8 +85,6 @@

 storage:
   path: /var/lib/rakitra-waf/rakitra-waf.db
-  recording:
-    sample_percent: 100

 apps:
   - name: blog
@@ -96,19 +94,4 @@
   - name: shop
     domains: [shop.example.com]
     upstreams: ["127.0.0.1:3000"]
-    threshold: 4
-    client_ip:
-      trusted_proxies: ["127.0.0.0/8"]
-    mode: block
-geoip:
-  country: /var/lib/rakitra-waf/geoip/country.mmdb
-logging:
-  mask: [national_id]
-backup:
-  passphrase_file: /var/lib/rakitra-waf/secrets/backup-0784da8937706433
-  schedule: daily
-notifications:
-  every_block: true
-  pause_minutes: 30
-exception 2: shop POST /admin/articles/* rules xss-001 in body:content, until 2027-01-28 17:40 UTC
-exception 1: shop GET /checkout rules traversal-001 in query:note, until 2027-01-28 17:40 UTC
+    threshold: 5

This change weakens protection:
- application shop: mode block becomes detect
- application shop: threshold 4 becomes 5
- logging.mask has fewer entries: national_id
```

The change is shown like any other. Here it would weaken protection, so the command asks for your agreement.

```console
$ rakitra-waf config rollback 999 --yes
Failed: there is no version 999
```

A version also remembers which exceptions were active. Those that you made later end, and those that you revoked later come back, unless their time is over. Access lists that you made with `access add`, users, and tokens are not part of a version, so a rollback does not touch them.

---

Previous: [Updates in the CLI](updates.md) · Next: [Security check and cluster in the CLI](security-check-and-cluster.md)
