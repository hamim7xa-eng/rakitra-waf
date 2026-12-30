# Replay and readiness in the CLI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [CLI tutorial](README.md)

Before you let a rule block, find out whom it would stop. The same topic for the [TUI](../tui/replay-and-readiness.md) and the [web panel](../web/replay-and-readiness.md).

## Is it safe to start blocking?

1. Ask which rules have seen enough:

   ```sh
   rakitra-waf readiness
   ```

2. See which recorded requests would have been blocked, if everything were in block mode:

   ```sh
   rakitra-waf replay --since 7d --enforce
   ```

3. Look at each line with "now blocked". If it was a normal request, [make an exception](false-positives-and-exceptions.md).

4. Switch the application:

   ```sh
   rakitra-waf app mode shop block
   ```

## readiness

Shows each rule that only records, with an opinion on whether it can start to block. That is a rule in detect mode, or any rule in an application in detect mode.

```
rakitra-waf readiness [OPTIONS]
```

It has no options of its own.

```console
$ rakitra-waf readiness
blog  sqli-001  … waiting for data: needs more data: 1 of 7 days and 1 of 1000 requests
blog  xss-001  … waiting for data: needs more data: 1 of 7 days and 1 of 1000 requests
blog  rce-001  … waiting for data: needs more data: 1 of 7 days and 1 of 1000 requests
blog  traversal-001  … waiting for data: needs more data: 1 of 7 days and 1 of 1000 requests
blog  ssrf-001  … waiting for data: needs more data: 1 of 7 days and 1 of 1000 requests
blog  xxe-001  … waiting for data: needs more data: 1 of 7 days and 1 of 1000 requests
...
```

| State | Meaning |
|---|---|
| `✓ ready to block` | 7 days and 1,000 requests without a likely mistake |
| `! needs review` | The rule found something that may be a normal visitor. Judge it under [false positives](false-positives-and-exceptions.md#false-positive-list) |
| `… waiting for data` | It is too early. The line says how much is missing |

With `--json`, the field `state` is `ready`, `review`, or `waiting`. This prints the rules that can block:

```sh
rakitra-waf readiness --json | jq -r '.[] | select(.state == "ready") | "\(.app) \(.rule)"'
```

If a rule of a ready application is in detect mode itself, switch it with [`rule mode`](rules.md#rule-mode).

## replay

Runs recorded requests through a configuration and shows what would be different. Nothing is sent to your application, and nothing changes.

```
rakitra-waf replay [OPTIONS] [FILE]
```

| Argument or option | Default | Meaning |
|---|---|---|
| `[FILE]` | optional | Configuration file to test. |
| `--app <APP>` | not set | Only recordings of this application. |
| `--since <SINCE>` | `24h` | Range of recordings, e.g. 24h or 7d. |
| `--limit <LIMIT>` | not set | Largest number of recordings. |
| `--enforce` | off | Treat everything in detect mode as block. |

Give a file, or `--enforce`, or both.

To test a change, copy the configuration file, edit the copy, and replay it:

```sh
sudo cp /etc/rakitra-waf/rakitra-waf.yaml new.yaml
nano new.yaml
rakitra-waf replay new.yaml --since 24h
```

```console
$ rakitra-waf replay new.yaml --since 24h
  Checked        26 of 26 recordings
  Now blocked    0
  Now allowed    0
  Now flagged    0
  No longer hit  0
  Unchanged      26
```

To see what happens when everything that only records starts to block:

```console
$ rakitra-waf replay --since 7d --enforce
  Checked        26 of 26 recordings
  Now blocked    1
  Now allowed    0
  Now flagged    0
  No longer hit  0
  Unchanged      25
  ✕ now blocked  blog  GET /wp-config.php.bak  traversal-001 (path), blog-secret-files (path), blog-wp-config (path)
```

| Line | Meaning |
|---|---|
| Checked | How many of the recordings were tested |
| Now blocked | Passed before, and would be refused |
| Now allowed | Refused or recorded before, and would pass |
| Now flagged | Would be recorded, and was not before |
| No longer hit | Was recorded, and matches no rule now |
| Unchanged | Same result |

Not all normal requests are recorded, only 10% by default. A replay with "Now blocked 0" is a good sign, and still no proof. You can [record more](data-and-privacy.md#data-set) for some time before a big change.

If you are happy with the file, [apply it](configuration-and-history.md#config-apply).

---

Previous: [Statistics in the CLI](statistics.md) · Next: [AI Advisor and AI chat in the CLI](ai-advisor-and-chat.md)
