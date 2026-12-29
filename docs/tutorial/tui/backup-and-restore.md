# Backup and restore in the TUI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [TUI tutorial](README.md)

A backup is one encrypted file with everything this server needs: settings, accounts, events, and keys. Press `5`, then Tab three times. The same topic for the [CLI](../cli/backup-and-restore.md) and the [web panel](../web/backup-and-restore.md).

```text
─ Server ───────────────────────────────────────────────────────────────────────────────────────────────────────────
  Security check   Servers   Monitoring  [Backup]  Updates
 A copy of everything this server needs: settings, accounts, events, and keys. With it you can start again
 after a mistake or on a new server.

 ✓ The newest backup is from 2026-12-30 00:58 +07:00
 The server makes one every day.

 Automatic     every day, the last 7 are kept
 Passphrase    set

   MADE                    SIZE      NAME
 > 2026-12-30 00:58 +07:00 38 KB     rakitra-waf-20261229-175835.rkbak
   2026-12-30 00:48 +07:00 35 KB     rakitra-waf-20261229-174820.rkbak
   2026-12-30 00:40 +07:00 29 KB     rakitra-waf-20261229-174054-auto.rkbak

 [n] back up now  [s] settings  [r] restore  [w] save a copy  [d] delete  [Tab] switch tab  [?] help
```

The first line tells how it is going. The list has every backup with the time, the size, and the name. Names that end with `-auto` were made by the server itself.

| Key | What it does |
|---|---|
| `n` | [Backs up now](#back-up-now) |
| `s` | [Changes the settings](#set-it-up) |
| `r` | [Restores the selected backup](#restore) |
| `w` | [Saves a copy](#save-a-copy) |
| `d` | Deletes the selected backup permanently |
| `c` | Cancels a restore that waits for a restart |

## Set it up

At first there is no passphrase, and no backup can be made. Press `s`.

```text
┌ Backup settings ─────────────────────────────────────────────────────────┐
│ > How often         < Every day >                                        │
│   How many to keep  7                                                    │
│   Passphrase                                                             │
│   Repeat                                                                 │
│                                                                          │
│ Automatic backups, made by the server itself.                            │
│                                                                          │
│                                                                          │
└──────────────────────────────────────────────────────────────────────────┘
[↑↓] move between fields  [←→] change choice  [Enter] next  [Esc] cancel
```

| Field | Meaning |
|---|---|
| How often | Every day, Every week, or Never |
| How many to keep | The oldest automatic ones make room for new ones. Backups that you make yourself stay |
| Passphrase | At least 12 characters. Empty means unchanged |
| Repeat | The passphrase again |

Keep the passphrase somewhere outside this server. Without it nobody can open a backup, not even you.

## Back up now

Press `n` and Enter. Do this before a big change. Your visitors do not notice it.

```text
┌ Back up now ─────────────────────────────────────────────────────────────────────────────────────┐
│ Settings, accounts, events, and keys are copied into one encrypted file. This does not           │
│ interrupt your visitors.                                                                         │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
[↑↓] scroll  [Enter] apply  [Esc] cancel
```

## Save a copy

A backup on the same disk does not help when the disk breaks. Select a backup and press `w`.

```text
┌ Save a copy ─────────────────────────────────────────────────────────────┐
│ > File  rakitra-waf-20261229-175835.rkbak                                │
│                                                                          │
│ A new file on this server that does not exist yet.                       │
└──────────────────────────────────────────────────────────────────────────┘
[↑↓] move between fields  [←→] change choice  [Enter] next  [Esc] cancel
```

Type the path of a new file on the computer where you use the TUI, for example on a mounted network disk: `/mnt/backup/rakitra-waf.rkbak`. The copy stays encrypted, and only you can read the file.

## Restore

1. Select the backup and press `r`.

   ```text
   ┌ Restore rakitra-waf-20261229-175835.rkbak ───────────────────────────────┐
   │ > Passphrase                                                             │
   │                                                                          │
   │ The one used when the backup was made.                                   │
   └──────────────────────────────────────────────────────────────────────────┘
   [↑↓] move between fields  [←→] change choice  [Enter] next  [Esc] cancel
   ```

2. Type the passphrase that was used when the backup was made, and press Enter.
3. Read what will happen. The configuration, database, and key files are replaced. Type `restore` and press Enter.
4. Nothing has changed yet. The screen says that the backup waits for a restart. To stop here, press `c`.
5. Quit the TUI and restart the service:

   ```sh
   sudo systemctl restart rakitra-waf
   ```

The files from before are moved aside and not deleted.

To restore on a new server, copy the file there and use [`rakitra-waf restore`](../cli/backup-and-restore.md#restore).

---

Previous: [Data and privacy in the TUI](data-and-privacy.md) · Next: [Updates in the TUI](updates.md)
