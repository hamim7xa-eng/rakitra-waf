# Rule packages and feeds in the CLI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [CLI tutorial](README.md)

Use rules and lists that others maintain: the OWASP Core Rule Set, ModSecurity rules, lists of bad addresses, and signed virtual patches. The same topic for the [TUI](../tui/rule-packages-and-feeds.md) and the [web panel](../web/rule-packages-and-feeds.md).

You turn these on in the configuration file. [Rule sets](../../configuration/rules.md#rule-sets) and [Feeds](../../configuration/rules.md#feeds) have the settings.

## Use the OWASP Core Rule Set

1. Download the [Core Rule Set](https://coreruleset.org/) and unpack it to `/etc/rakitra-waf/crs`.

2. Check which rules can be used:

   ```sh
   rakitra-waf rule-set check /etc/rakitra-waf/crs
   ```

3. Add it to the configuration file, in detect mode:

   ```yaml
   rule_sets:
     - { id: crs, path: /etc/rakitra-waf/crs, mode: detect, paranoia: 1, threshold: 5 }
   ```

4. Use the file, and check that the rules were loaded:

   ```sh
   rakitra-waf reload
   rakitra-waf rule-set list
   ```

5. Look at the events for a week before you change `mode` to `block`.

## rule-set list

Shows the sets that the server uses, and the lines that have no effect.

```
rakitra-waf rule-set list [OPTIONS]
```

It has no options of its own.

```console
$ rakitra-waf rule-set list
crs: rules: 1, mode detect, unused lines: 1
  rules.conf:2: operator @inspectFile is not supported
```

Without a rule set, the answer is `No rule packages. Add one under rule_sets in the configuration.`

## rule-set check

Checks rules on your own computer, without a server.

```
rakitra-waf rule-set check [OPTIONS] <PATH>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<PATH>` | required | A `.conf` file, or a folder with `.conf` files, on this computer. |
| `--paranoia <PARANOIA>` | `1` | Paranoia level to check for, from 1 to 4. |

```console
$ rakitra-waf rule-set check rules.conf
Usable rules: 1. Unused lines: 1.
  rules.conf:2: operator @inspectFile is not supported
```

A line that is not supported does nothing. The other rules still work.

## feed list

Shows your threat feeds and the virtual patches of the last package.

```
rakitra-waf feed list [OPTIONS]
```

It has no options of its own.

```console
$ rakitra-waf feed list
threat botnet: 1843 addresses, mode detect
Virtual patch package version 12
  patch-2026-004  Upload form of ExampleCMS  [detect]
  patch-2026-007  Search page of ExampleShop  [not installed]
```

Without feeds:

```console
$ rakitra-waf feed list
Virtual patch package version 0
```

## feed check

Downloads the package with virtual patches and checks its signature. No patch is installed.

```
rakitra-waf feed check [OPTIONS]
```

It has no options of its own.

```console
$ rakitra-waf feed check
Failed: feeds.patches is not set
```

## feed apply

Installs one patch of the package. It becomes a rule that only records. Installing it again updates it, when the list says `new version available`.

```
rakitra-waf feed apply [OPTIONS] <ID>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<ID>` | required | ID of the patch, from `feed list` |
| `--block` | off | Block right away. Without this it only records. |

```sh
rakitra-waf feed apply patch-2026-007
```

After some days without normal requests in its [events](events.md#events-list), let it block:

```sh
rakitra-waf feed apply patch-2026-007 --block
```

## feed remove

```
rakitra-waf feed remove [OPTIONS] <ID>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<ID>` | required | ID of the patch, from `feed list` |

```sh
rakitra-waf feed remove patch-2026-004
```

Remove a patch when you have updated the software it protects.

---

Previous: [Security check and cluster in the CLI](security-check-and-cluster.md) · Next: [TUI tutorial](../tui/README.md)
