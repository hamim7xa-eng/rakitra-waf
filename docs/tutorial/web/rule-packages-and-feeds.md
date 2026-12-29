# Rule packages and feeds in the web panel

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [Web panel tutorial](README.md)

Others keep rules and lists up to date that you can use. All of them are optional, and nothing installs itself. Choose Protection, Rule packages. Operators can look, and admins can change it. The same topic for the [CLI](../cli/rule-packages-and-feeds.md) and the [TUI](../tui/rule-packages-and-feeds.md).

You first add a source to the configuration, with [Edit as text](configuration-and-history.md#edit-as-text). [Rules from others](../../configuration/rules.md) shows what to write. The panel has no form for it.

## Fixes for known holes

A fix closes a known hole in software that you use, until you can update that software. It is also called a virtual patch.

1. Choose `Check for new fixes`. The package is downloaded and its signature is checked. Nothing is installed.
2. Find a fix for software that you use, and choose `Install`. A new fix only records at first.
3. Look at the [events](events.md) for a day or two. If no real visitor was found, choose `Start to block`.
4. Update the software itself too. Then choose `Remove`.

| Button | What it does |
|---|---|
| `Update` | Takes the `New version` of a fix that you already use |
| `Only record` | Stops blocking, and goes on recording |

## Lists of dangerous IPs

Addresses that attacked others. They are downloaded again by themselves. The page shows how many there are and when a list was updated. `Not downloaded yet` right after you add a list is normal. If it stays, check the address in the configuration.

## OWASP CRS and ModSecurity rules

A large set of public rules. It finds more, but also makes more mistakes, so let it record first. The page shows the number of rules, the strictness (paranoia level) from 1 to 4, and how many lines are not supported and not used.

You download these rules yourself and add their folder to the configuration. The [CLI page](../cli/rule-packages-and-feeds.md#use-the-owasp-core-rule-set) has all steps.

---

Previous: [Security check and cluster in the web panel](security-check-and-cluster.md) · Next: [Configuration](../../configuration/README.md)
