# Upgrade and uninstall

[Rakitra WAF documentation](../README.md) › [Installation](README.md)

## Before an update

1. Read what changed in the [list of releases](../releases.md).
2. Make a backup and copy it to another computer:

   ```sh
   sudo rakitra-waf backup create
   sudo rakitra-waf backup status
   sudo rakitra-waf backup download NAME --output waf-before-update.rkbak
   ```

   This needs a [backup passphrase](../tutorial/cli/backup-and-restore.md#backup-settings).

3. Choose a quiet time. Visitors cannot reach your site for a moment.

## Update

The steps depend on how you installed it:

| Installed with | Update | Certain version |
|---|---|---|
| Install script, `apt`, `dnf`, or `apk` | [Update](linux-packages.md#update) | [Install](linux-packages.md#install-a-certain-version) |
| Offline package | [Update](offline-package.md#update) | [Install](offline-package.md#install-a-certain-version) |
| Docker | [Update](docker.md#update) | [Install](docker.md#install-a-certain-version) |
| Kubernetes | [Update](kubernetes.md#update) | [Install](kubernetes.md#install-a-certain-version) |
| From source | [Update](from-source.md#update) | [Build](from-source.md#build-a-certain-version) |

## Signed updates

Rakitra WAF can also install [signed update packages](../tutorial/cli/updates.md) by itself. There is no official source for them yet, so this only works with [your own release key](../development/releasing.md).

## Go back to an old version

After a signed update, the previous program is still there:

```sh
sudo /usr/bin/rakitra-waf.previous update rollback
sudo systemctl restart rakitra-waf
```

In all other cases, [install the old version](#update). When it does not start with the new database, restore your backup:

```sh
sudo systemctl stop rakitra-waf
sudo rakitra-waf restore waf-before-update.rkbak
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

Previous: [Private or public access](private-or-public.md) · Next: [Releases](../releases.md)
