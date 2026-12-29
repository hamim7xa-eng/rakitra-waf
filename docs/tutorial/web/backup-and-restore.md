# Backup and restore in the web panel

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [Web panel tutorial](README.md)

A backup is a copy of everything this server needs: settings, accounts, events, and keys. With it you can start again after a mistake or on a new server. Choose Server, Backup. Only admins see it. The same topic for the [CLI](../cli/backup-and-restore.md) and the [TUI](../tui/backup-and-restore.md).

## Set it up

1. Under Passphrase, type a passphrase of at least 12 characters, twice. A few random words are strong and easy to write down. It locks every backup, because a backup contains passwords and keys. Without it nobody can open a backup, not even you. Keep it somewhere outside this server.
2. Under `Automatic backups`, choose `How often`: Every day, Every week, or Never.
3. Choose `How many to keep`. The oldest automatic ones make room for new ones. Backups that you make yourself stay.
4. Choose `Review and save`, and then `Apply`.

`Change passphrase` sets another one later. Backups that exist still open with the old passphrase only.

## Back up now

Choose `Back up now`, for example before a big change. Your visitors do not notice it.

## Your backups

The list shows for each backup the time, the size, and whether it was `Made automatically` or `Made by hand`.

| Button | What it does |
|---|---|
| `Download` | Saves a copy on your computer. A backup on this server is lost with it, so keep a copy somewhere else |
| `Restore` | [Goes back to this backup](#restore) |
| `Delete` | Deletes the file. It cannot be brought back. Copies that you downloaded stay |

## Restore

1. Choose `Restore` next to the right backup.
2. Type the `Passphrase of this backup`.
3. Read what will happen: everything goes back to how it was in this backup, also accounts, passwords, and events. The current files are moved aside, not deleted.
4. Choose `Prepare restore`. Nothing has changed yet.
5. The page says `Restart the service to finish restoring` and shows the command:

   ```sh
   sudo systemctl restart rakitra-waf
   ```

`Cancel restore` stops it before the restart. If the page lists files that are not on this server, copy those yourself. Restoring does not bring them back.

The panel can only restore backups that are on this server. For a file that you downloaded, or on a new server, use [`rakitra-waf restore`](../cli/backup-and-restore.md#restore).

---

Previous: [Data and privacy in the web panel](data-and-privacy.md) · Next: [Updates in the web panel](updates.md)
