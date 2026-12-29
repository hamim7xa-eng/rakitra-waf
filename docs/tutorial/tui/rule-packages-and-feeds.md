# Rule packages and feeds in the TUI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [TUI tutorial](README.md)

Others keep rules and lists up to date that you can use: fixes for known holes, lists of dangerous addresses, and public rules such as OWASP CRS. All of them are optional, and nothing installs itself. Press `4`, then Tab five times. The same topic for the [CLI](../cli/rule-packages-and-feeds.md) and the [web panel](../web/rule-packages-and-feeds.md).

```text
─ Protection ───────────────────────────────────────────────────────────────────────────────────────────────────────
  Rules   IPs and countries   API protection   Ready to block?   Try a change  [Rule packages]
 Rules and lists that others keep up to date. All of them are optional, and nothing installs itself.

 ○ Nothing is used yet
 You can add fixes for known holes and lists of dangerous IPs under `feeds` in the configuration file, and public
 rules such as OWASP CRS under `rule_sets`. The documentation has an example of each.

 [u] check for new fixes  [p] install, only record  [b] install, block  [x] remove  [Tab] switch tab  [?] help
```

You first add a source to the configuration file. [Rules from others](../../configuration/rules.md) shows what to write. The TUI cannot add a source with a form, but you can [edit the file](configuration-and-history.md#edit-everything-as-text) from here.

After that, the list shows:

| Column | Meaning |
|---|---|
| NAME | The fix, list, or set of rules |
| STATUS | `- Not installed`, `● Block`, or `◐ Only record` |
| KIND | `Fix`: a rule for one known hole. `Bad IPs`: a list of addresses. `Public rules`: a set such as OWASP CRS |

The line below the list tells more, such as how many addresses are in a list and when it was updated. For public rules you see how many rules there are, how strict they are, and how many lines are not supported.

| Key | What it does |
|---|---|
| `u` | Checks for new fixes. The package is downloaded and its signature checked. Nothing is installed |
| `p` | Installs the selected fix, only to record |
| `b` | Installs the selected fix, to block |
| `x` | Removes the selected fix |

These keys work for fixes. Lists of addresses and public rules are changed in the configuration file.

## Install a fix

1. Press `u` and Enter.
2. Select a fix for software that you use.
3. Press `p`, read the change, and press Enter. It works from the next request on.
4. Look at the [events](events.md) for a day or two. If no real visitor was found, press `b`.
5. Repair the software itself too. Then remove the fix with `x`.

---

Previous: [Security check and cluster in the TUI](security-check-and-cluster.md) · Next: [Web panel tutorial](../web/README.md)
