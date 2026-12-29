# Updates in the CLI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [CLI tutorial](README.md)

Rakitra WAF can install a new version from a signed package. The same topic for the [TUI](../tui/updates.md) and the [web panel](../web/updates.md).

> [!NOTE]
> There is no official source of signed packages yet, and a program that you build yourself has no release key. The commands below work when you [build with your own release key](../../development/releasing.md). In all other cases, follow [Upgrade and uninstall](../../installation/upgrade-and-uninstall.md).

## Install a new version

1. [Make a backup](backup-and-restore.md#backup-create).
2. Ask for a new version, and prepare it:

   ```sh
   rakitra-waf update check
   rakitra-waf update download
   ```

3. Restart at a quiet time. The new version is installed at that moment:

   ```sh
   sudo systemctl restart rakitra-waf
   ```

4. Check that all is well:

   ```sh
   rakitra-waf status
   rakitra-waf app list
   ```

## update status

```
rakitra-waf update status [OPTIONS]
```

It has no options of its own.

```console
$ rakitra-waf update status
Running   0.1.0-alpha.0 (linux-x86_64)
! This program was built without a release key, so it does not install updates.
Source    not set (update.url)
```

"Source" is the address in [`update.url`](../../configuration/server.md#update). When a version was found or prepared, the lines "Available" and "Waiting" show it, with its release notes.

## update check

Asks the source for the latest version. Nothing is downloaded yet. The server never asks by itself.

```
rakitra-waf update check [OPTIONS]
```

It has no options of its own.

Without a source:

```console
$ rakitra-waf update check
Failed: no release address is set (update.url). Upload an offline package instead
```

## update download

Downloads the version that `update check` found, checks its signature, and prepares it.

```
rakitra-waf update download [OPTIONS]
```

It has no options of its own.

```console
$ rakitra-waf update download
✓ Version 0.2.0 is ready and its signature is valid.
Restart the service to install it: sudo systemctl restart rakitra-waf
```

```console
$ rakitra-waf update download
Failed: check for updates first
```

## update upload

Sends a package from your computer to the server. For a server without internet.

```
rakitra-waf update upload [OPTIONS] <PACKAGE>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<PACKAGE>` | required | File .rkpkg. |

```sh
rakitra-waf update upload rakitra-waf-0.2.0-linux-x86_64.rkpkg
```

A package with a wrong signature, for another kind of processor, or with an older version is refused. A program without a release key refuses every package:

```console
$ rakitra-waf update upload x.rkpkg
Failed: this program was built without a release key, so it cannot check updates
```

## update cancel

Removes a prepared update, so the next restart does not install it.

```
rakitra-waf update cancel [OPTIONS]
```

It has no options of its own.

```console
$ rakitra-waf update cancel
Failed: there is no pending update
```

## update install

Installs a package right away, on the server itself. Use it when the service does not start, so that `update upload` cannot work.

```
rakitra-waf update install [OPTIONS] <PACKAGE>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<PACKAGE>` | required | The `.rkpkg` file on this server. |

```sh
sudo rakitra-waf update install rakitra-waf-0.2.0-linux-x86_64.rkpkg
sudo systemctl restart rakitra-waf
```

## update rollback

Puts back the program from before the last install. Only one earlier version is kept.

```
rakitra-waf update rollback [OPTIONS]
```

It has no options of its own.

```sh
sudo rakitra-waf update rollback
sudo systemctl restart rakitra-waf
```

If the new program does not start at all, run the old one directly:

```sh
sudo /usr/bin/rakitra-waf.previous update rollback
```

This changes the program only. When the old version cannot read the new database, [restore the backup](backup-and-restore.md#restore) too.

---

Previous: [Backup and restore in the CLI](backup-and-restore.md) · Next: [Configuration and history in the CLI](configuration-and-history.md)
