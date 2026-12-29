# Updates in the web panel

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [Web panel tutorial](README.md)

New versions repair mistakes and recognize new attacks. Choose Server, Updates. Only admins see it. The same topic for the [CLI](../cli/updates.md) and the [TUI](../tui/updates.md).

> [!NOTE]
> There is no official release yet. A program that you build yourself has no key to check releases, so it cannot update itself, and the page says so. Update it the way you installed it, see [Upgrade and uninstall](../../installation/upgrade-and-uninstall.md).

The first line says which version runs now. Only versions with a valid signature can be installed, and nothing installs itself.

## Install a new version

1. [Make a backup](backup-and-restore.md#back-up-now).
2. Choose `Check for updates`. `You already have the newest version` means that you are done.
3. If a new version is available, the page shows its size, `✓ Valid signature`, and `What is new`.
4. Choose `Download and prepare`. Your website keeps running with the old version.
5. Restart the service at a quiet moment. The page shows the command. Visitors may notice a short pause:

   ```sh
   sudo systemctl restart rakitra-waf
   ```

6. Look at the version at the bottom of the menu.

`Cancel update` stops it before the restart.

`Check for updates` needs an address. If the page says that no address for new versions is set, add [`update.url`](../../configuration/server.md) to the configuration.

## Install from a file

This is for servers without internet. Get the `.rkpkg` file on another computer. Choose `Choose a file` under `Install from a file`. The signature is checked, and then you restart the service as above. The page shows for which kind of computer this program was built, so that you get the right file.

## Go back

The current version is kept when you update. If the new one does not work well, run this on the server:

```sh
sudo /usr/bin/rakitra-waf.previous update rollback
```

The panel cannot do this. The [CLI page](../cli/updates.md#update-rollback) has more about it.

---

Previous: [Backup and restore in the web panel](backup-and-restore.md) · Next: [Configuration and history in the web panel](configuration-and-history.md)
