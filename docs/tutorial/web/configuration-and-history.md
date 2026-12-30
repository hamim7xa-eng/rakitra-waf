# Configuration and history in the web panel

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [Web panel tutorial](README.md)

All settings of this server are in one file. Every change, also one made elsewhere in this panel, becomes a new version. You can always go back. Choose Settings, Configuration. Operators can look, and admins can change it. The same topic for the [CLI](../cli/configuration-and-history.md) and the [TUI](../tui/configuration-and-history.md).

## The history

Versions are listed with the newest first. `In use` marks the active one. Each line has the time, who made it, and the note. `Changed without a note` means that nobody wrote why.

| Button | What it does |
|---|---|
| `What changed?` | Shows the difference with the version before. `+` is new, and `-` is gone |
| `Go back to this` | Makes this version active again |
| `Show more` | Loads older versions |

In the window of a version, Show changes between `What changed` and `Whole file`. Below it are the exceptions that were active then. The server also makes a version when an exception is added or ended. Then the page says that the file did not change.

## Undo a mistake

After a change of this morning, customers cannot pay.

1. Find the change of this morning and choose `What changed?` to check that it is the right one.
2. Choose `Go back to this` on the version before it, which still worked.
3. Read the lines that change. If the window says `Protection is being weakened`, tick `I accept this weaker protection`.
4. Choose `Apply`. The old settings work right away, as a new version at the top of the list.

[Exceptions](false-positives-and-exceptions.md) go back too. Those that you made later end, and those that you ended return, unless their time is over. The lists of IPs and countries, users, and tokens do not change.

## Edit as text

For settings that have no page in this panel. You first see what changes, and mistakes are refused.

1. Choose `Edit as text`.
2. Change the YAML. [Configuration](../../configuration/README.md) explains every setting.
3. Fill in `Why do you change it?` It helps to find this version later.
4. Choose `Review changes`. A mistake is shown with its line.
5. Choose `Apply`.

Some settings, such as the ports, need a restart of the service. The [configuration pages](../../configuration/README.md) say which.

`Download` saves the active configuration as a file. It contains no passwords of users, but it does tell how your network is built, so keep it private.

## Load the file again

Someone changed the file on the server with an editor. Choose `Load the file again`, then `Load`. No connection is dropped. If the file has a mistake, the page shows it, and the old settings stay in use.

---

Previous: [Updates in the web panel](updates.md) · Next: [Security check and cluster in the web panel](security-check-and-cluster.md)
