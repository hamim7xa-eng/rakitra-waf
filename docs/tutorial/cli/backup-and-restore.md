# Backup and restore in the CLI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [CLI tutorial](README.md)

A backup is one encrypted file with the configuration, the database, certificates, and secrets. The same topic for the [TUI](../tui/backup-and-restore.md) and the [web panel](../web/backup-and-restore.md).

## A backup every day

1. Set a passphrase and a schedule. The command asks for the passphrase twice:

   ```sh
   rakitra-waf backup settings --passphrase --schedule daily --keep 7
   ```

2. Write the passphrase down in a place that is not this server. Without it, nobody can open the backups.

3. Make the first one now, and copy it to your computer:

   ```sh
   rakitra-waf backup create
   rakitra-waf backup download rakitra-waf-20261229-174049.rkbak --output backup.rkbak
   ```

A backup on the same disk does not help when the disk fails, so copy them somewhere else regularly.

## backup status

```
rakitra-waf backup status [OPTIONS]
```

It has no options of its own.

```console
$ rakitra-waf backup status
Schedule    daily, keep 7 automatic
Passphrase  set
Folder      /var/lib/rakitra-waf/backups

2026-12-30 00:40 +07:00     24 KB  rakitra-waf-20261229-174049.rkbak
```

The names have the time in UTC. Automatic backups end with `-auto`. A restore that waits for a restart is shown here too.

## backup settings

```
rakitra-waf backup settings [OPTIONS]
```

| Argument or option | Default | Meaning |
|---|---|---|
| `--schedule <SCHEDULE>` | not set | How often backups are made automatically. One of `off`, `daily`, `weekly` |
| `--keep <KEEP>` | not set | How many automatic backups to keep. |
| `--passphrase` | off | Change the passphrase, asked in the terminal. |
| `--passphrase-file <PASSPHRASE_FILE>` | not set | Change the passphrase to the contents of this file. |
| `--dry-run` | off | Only show the effect. Nothing changes. |
| `--yes` | off | Do not ask for confirmation. |
| `--accept-loosening` | off | With --yes: also accept changes that weaken protection. |

```console
$ rakitra-waf backup settings --passphrase-file pass.txt --schedule daily --keep 7 --yes
Applied as version 19.
```

`--keep` only counts automatic backups. Those that you make yourself stay until you delete them. A new passphrase works for new backups. The old backups still need the old one.

For a script, `--passphrase-file` reads the passphrase from a file. Turn the schedule off with `--schedule off`.

## backup create

```
rakitra-waf backup create [OPTIONS]
```

It has no options of its own.

```console
$ rakitra-waf backup create
✓ rakitra-waf-20261229-174049.rkbak (24 KB)
Keep a copy on another server: backup download
```

The passphrase must be set first.

## backup download

```
rakitra-waf backup download [OPTIONS] --output <OUTPUT> <NAME>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<NAME>` | required | Name of the backup, from `backup status` |
| `--output <OUTPUT>` | required | Target file, or - for standard output. |

```console
$ rakitra-waf backup download rakitra-waf-20261229-174049.rkbak --output backup.rkbak
✓ Bytes written: 24284, to backup.rkbak
```

With `-`, you can send it on without a file in between:

```sh
rakitra-waf backup download rakitra-waf-20261229-174049.rkbak --output - | ssh backup@nas.example.com 'cat > waf.rkbak'
```

## backup remove

```
rakitra-waf backup remove [OPTIONS] <NAME>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<NAME>` | required | Name of the backup, from `backup status` |
| `--yes` | off | Do not ask for confirmation. |

```console
$ rakitra-waf backup remove rakitra-waf-20261229-174049.rkbak --yes
✓ rakitra-waf-20261229-174049.rkbak deleted.
```

## backup restore

Goes back to a backup that is on this server. It is checked first, and applied when the service restarts.

```
rakitra-waf backup restore [OPTIONS] <NAME>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<NAME>` | required | Name of the backup, from `backup status` |
| `--passphrase-file <PASSPHRASE_FILE>` | not set | File containing the passphrase. You are asked if it is not given. |
| `--yes` | off | Do not ask for confirmation. |

```console
$ rakitra-waf backup restore rakitra-waf-20261229-174049.rkbak --passphrase-file pass.txt --yes
Restore pending: rakitra-waf-20261229-174049.rkbak (created 2026-12-30 00:40 +07:00, version 0.1.0-alpha.0, applications: 2)
Restart the service to apply it: sudo systemctl restart rakitra-waf
```

> [!CAUTION]
> The restart replaces the configuration, users, events, and history with those of the backup. Make a new backup first if you may need the present state.

## backup cancel

Cancels a restore that has not been applied yet.

```
rakitra-waf backup cancel [OPTIONS]
```

It has no options of its own.

```console
$ rakitra-waf backup cancel
✓ Restore cancelled. Nothing changed.
```

## restore

Restores a file on a server where the service does not run, for example on a new server.

```
rakitra-waf restore [OPTIONS] <FILE>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<FILE>` | required | File .rkbak. |
| `--config <CONFIG>` | `/etc/rakitra-waf/rakitra-waf.yaml` | Configuration file of this server, used to find where the data belongs. |
| `--passphrase-file <PASSPHRASE_FILE>` | not set | File containing the passphrase. You are asked if it is not given. |
| `--external` | off | Also write missing files outside the data folder, e.g. certificates. |
| `--check` | off | Only check the backup's contents, change nothing. |

1. Install Rakitra WAF on the new server, and copy the backup file to it.

2. Check the file first. This changes nothing:

   ```console
   $ rakitra-waf restore backup.rkbak --check --passphrase-file pass.txt
   ✓ The backup is intact: created 2026-12-30 00:40 +07:00, version 0.1.0-alpha.0, applications: 2.
   ```

3. Stop the service, restore, and start it:

   ```sh
   sudo systemctl stop rakitra-waf
   sudo rakitra-waf restore backup.rkbak
   sudo systemctl start rakitra-waf
   sudo rakitra-waf status
   ```

`--external` also writes files outside the data folder that are missing on the new server, such as a certificate in `/etc/ssl`. Without it, the command only names them.

---

Previous: [Data and privacy in the CLI](data-and-privacy.md) · Next: [Updates in the CLI](updates.md)
