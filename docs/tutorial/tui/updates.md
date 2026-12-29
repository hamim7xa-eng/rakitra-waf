# Updates in the TUI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [TUI tutorial](README.md)

New versions repair mistakes and recognize new attacks. Press `5`, then Tab four times. The same topic for the [CLI](../cli/updates.md) and the [web panel](../web/updates.md).

```text
─ Server ───────────────────────────────────────────────────────────────────────────────────────────────────────────
  Security check   Servers   Monitoring   Backup  [Updates]
 New versions repair mistakes and recognize new attacks. Only versions with a valid signature can be
 installed, and nothing installs itself.

 ℹ You run version 0.1.0-alpha.0
 This program was built without a key to check releases, so it cannot update itself. Install a new version the way
 you installed this one.

 Built for     linux-x86_64
 Updates from  not set

 [c] look for updates  [u] install from a file  [Tab] switch tab  [?] help
```

`Built for` is the kind of computer that this program was made for. `Updates from` is the address where it looks for new versions, from [`update.url`](../../configuration/server.md).

> [!NOTE]
> There is no official release yet. A program that you build yourself has no key to check releases, so it cannot update itself. The screen says so, as in this example. Update it the way you installed it, see [Upgrade and uninstall](../../installation/upgrade-and-uninstall.md).

| Key | What it does |
|---|---|
| `c` | Looks for updates. Nothing is installed |
| `d` | Prepares the version that was found: it is downloaded and its signature is checked |
| `u` | Prepares an update from a file, for servers without internet |
| `x` | Cancels a prepared update |

`d` only appears after a new version was found, and `x` only when one is prepared.

## Install a new version

1. [Make a backup](backup-and-restore.md#back-up-now).
2. Press `c` and Enter. If there is a newer version, the screen shows its number and what is new.
3. Press `d` and Enter. The new version is prepared. The old one keeps running.
4. Quit the TUI and restart the service when it is a quiet moment:

   ```sh
   sudo systemctl restart rakitra-waf
   ```

5. Open the TUI again and look at the version on this screen.

## Install from a file

Copy the `.rkpkg` file to the computer where you use the TUI. Press `u`, type its path, and press Enter twice. Then restart the service.

```text
┌ Install from a file ─────────────────────────────────────────────────────┐
│ > File                                                                   │
│                                                                          │
│ The .rkpkg file on this computer. For servers without internet.          │
│                                                                          │
└──────────────────────────────────────────────────────────────────────────┘
[↑↓] move between fields  [←→] change choice  [Enter] next  [Esc] cancel
```

If a new version does not work well, go back with [`rakitra-waf update rollback`](../cli/updates.md#update-rollback). The TUI cannot do this.

---

Previous: [Backup and restore in the TUI](backup-and-restore.md) · Next: [Configuration and history in the TUI](configuration-and-history.md)
