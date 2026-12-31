# Upgrade and uninstall

[Rakitra WAF documentation](../README.md) › [Installation](README.md)

## Before an upgrade

1. Read what changed in [CHANGELOG.md](../../CHANGELOG.md).
2. Make a backup and copy it to another computer:

   ```sh
   sudo rakitra-waf backup create
   sudo rakitra-waf backup status
   sudo rakitra-waf backup download NAME --output waf-before-upgrade.rkbak
   ```

   This needs a [backup passphrase](../tutorial/cli/backup-and-restore.md#backup-settings).

## Upgrade a Linux package

Run the [install script](README.md) again, or use the tool of your system:

```sh
sudo apt update && sudo apt install --only-upgrade rakitra-waf   # Debian, Ubuntu
sudo dnf upgrade --refresh rakitra-waf                           # Fedora
apk add --update-cache --upgrade rakitra-waf                     # Alpine
sudo rakitra-waf status
```

A normal update of all packages, such as `apt upgrade`, also takes the new version. To decide yourself, hold it with `sudo apt-mark hold rakitra-waf`.

The installation restarts the service when it runs. Your configuration file and data stay. Visitors cannot reach your site for a moment.

## Upgrade the offline package

Unpack the new archive and run `sudo ./install.sh` in it. This also restarts the service.

## Upgrade Docker or Kubernetes

- [Docker](docker.md#data-and-updates): `docker compose pull`, then `docker compose up --detach`.
- [Kubernetes](kubernetes.md): run `helm upgrade` with the new `--version`.

## Signed updates

Rakitra WAF can also install [signed update packages](../tutorial/cli/updates.md) by itself. There is no official source for them yet, so this only works with [your own release key](../development/releasing.md).

## Go back to the old version

After a signed update, the previous program is still there:

```sh
sudo /usr/bin/rakitra-waf.previous update rollback
sudo systemctl restart rakitra-waf
```

After an upgrade with a package, download the old package from the [releases page](https://github.com/rakitra-apps/rakitra-waf/releases) and install it. With `apt`, add `--allow-downgrades`. When the old version does not start with the new database, restore your backup:

```sh
sudo systemctl stop rakitra-waf
sudo rakitra-waf restore waf-before-upgrade.rkbak
sudo systemctl start rakitra-waf
```

## Uninstall

Let visitors reach your application directly first, or your site is down. Change DNS, or give your old web server ports 80 and 443 back.

| Installed with | Keep configuration and data | Remove everything |
|---|---|---|
| Debian, Ubuntu | `sudo apt remove rakitra-waf` | `sudo apt purge rakitra-waf` |
| Fedora | `sudo dnf remove rakitra-waf` | Also `sudo rm -r /etc/rakitra-waf /var/lib/rakitra-waf /var/log/rakitra-waf` |
| Alpine | `apk del rakitra-waf` | Also `rm -r /etc/rakitra-waf /var/lib/rakitra-waf /var/log/rakitra-waf` |
| Offline package | `sudo ./install.sh remove` | `sudo ./install.sh purge` |
| Docker | `docker compose down` | `docker compose down --volumes` |
| Kubernetes | `helm uninstall waf` | Also delete the volume claim |

Removing everything also deletes certificates, backups on this server, and the audit log. It cannot be undone.

---

Previous: [Behind a CDN or proxy](cdn.md) · Next: [Tutorials](../tutorial/README.md)
