# Linux packages

[Rakitra WAF documentation](../README.md) › [Installation](README.md)

For Debian 12, Ubuntu 24.04, a recent Fedora, Alpine 3.23, and newer versions. Except on Alpine, the packages need glibc 2.36 or newer. Check with `ldd --version`. When yours is older, use the [offline package](offline-package.md).

## Step 1: add the repository

The [install script](README.md) does steps 1 and 2 for you. To do them by hand, choose your system. The lists of all three repositories are signed, and your system checks that before it installs something.

### Debian and Ubuntu

```sh
sudo install -d -m 0755 /etc/apt/keyrings
sudo curl -fsSL -o /etc/apt/keyrings/rakitra-waf.gpg https://waf.rakitra.app/keys/rakitra-waf.gpg
echo "deb [signed-by=/etc/apt/keyrings/rakitra-waf.gpg] https://waf.rakitra.app/apt stable main" |
  sudo tee /etc/apt/sources.list.d/rakitra-waf.list
sudo apt update
```

### Fedora

```sh
sudo tee /etc/yum.repos.d/rakitra-waf.repo <<'EOF'
[rakitra-waf]
name=Rakitra WAF
baseurl=https://waf.rakitra.app/rpm/$basearch
enabled=1
gpgcheck=0
repo_gpgcheck=1
gpgkey=https://waf.rakitra.app/keys/rakitra-waf.asc
EOF
```

`repo_gpgcheck` checks the signature of the list, and the list has the checksum of every package.

### Alpine

As `root`:

```sh
wget -O /etc/apk/keys/rakitra-waf.rsa.pub https://waf.rakitra.app/keys/rakitra-waf.rsa.pub
echo https://waf.rakitra.app/apk >> /etc/apk/repositories
```

## Step 2: install it

```sh
sudo apt install rakitra-waf                  # Debian, Ubuntu
sudo dnf install rakitra-waf                  # Fedora
apk add --update-cache rakitra-waf            # Alpine
```

The installation makes a system user named `rakitra-waf`, a configuration file with all built-in detectors, and a service. The service is not started for you, because ports 80 and 443 may still be in use.

The packages are also on the [releases page](https://github.com/rakitra-apps/rakitra-waf/releases), with a [signature that you can check](../development/releasing.md#check-a-download).

## Step 3: free the ports

See what uses them now:

```sh
sudo ss -ltnp 'sport = :80 or sport = :443'
```

When the list is empty, go on. When you see a web server, move it to another port or stop it. For Nginx, for example, change `listen 80;` to `listen 127.0.0.1:3000;` and reload it. Your site cannot be reached until Rakitra WAF is set up, so choose a quiet moment.

## Step 4: start the service

```sh
sudo systemctl enable --now rakitra-waf
sudo rakitra-waf status
```

On Alpine, use `rc-update add rakitra-waf` and `rc-service rakitra-waf start` instead of the first line.

`enable` also starts it after a reboot. `status` answers when the service works:

```console
● Online
Version       1.0.0
Applications  0
Uptime        3 seconds
```

Right after the start, `status` can say that it cannot connect. Wait a second, and try again. If it does not start, read the reason with `journalctl -u rakitra-waf -n 50`, or in `/var/log/rakitra-waf/rakitra-waf.log` on Alpine, and see [Troubleshooting](../troubleshooting.md).

## Step 5: set it up

Go on with [First setup](first-setup.md). To make the Tab key complete commands in your shell, see [completions](../tutorial/cli/getting-started.md#completions).

## Update

Read [Before an update](upgrade-and-uninstall.md#before-an-update) first. Then choose your system:

```sh
sudo apt update && sudo apt install --only-upgrade rakitra-waf   # Debian, Ubuntu
sudo dnf upgrade --refresh rakitra-waf                           # Fedora
apk add --update-cache --upgrade rakitra-waf                     # Alpine
```

The service restarts by itself when it runs, so visitors cannot reach your site for a moment. Your configuration and data stay. Check the result:

```sh
sudo rakitra-waf status
sudo rakitra-waf app list
```

A normal update of all packages, such as `apt upgrade`, also takes the new version.

## Install a certain version

The repository only has the newest version. For another one, take the package from the [list of releases](../releases.md). The same steps install it for the first time, and go forward or back to it later. Before you go back, read [Go back to an old version](upgrade-and-uninstall.md#go-back-to-an-old-version).

Set the version, without a `v`:

```sh
VERSION=1.1.0
FILES="https://github.com/rakitra-apps/rakitra-waf/releases/download/v$VERSION"
```

### Certain version on Debian and Ubuntu

```sh
FILE="rakitra-waf_$VERSION-1_$(dpkg --print-architecture).deb"
cd /tmp
curl -fsSLO "$FILES/$FILE" -fsSLO "$FILES/SHA256SUMS"
sha256sum --check --ignore-missing SHA256SUMS
sudo apt install --allow-downgrades "./$FILE"
```

Keep this version until you decide otherwise:

```sh
sudo apt-mark hold rakitra-waf
```

To update again, run `sudo apt-mark unhold rakitra-waf` first.

### Certain version on Fedora

```sh
FILE="rakitra-waf-$VERSION-1.$(uname -m).rpm"
cd /tmp
curl -fsSLO "$FILES/$FILE" -fsSLO "$FILES/SHA256SUMS"
sha256sum --check --ignore-missing SHA256SUMS
sudo dnf install "./$FILE"
```

If an older `dnf` refuses to go back, use `sudo dnf downgrade "./$FILE"` as the last line. To keep this version, run `sudo dnf versionlock add rakitra-waf`. To update again, run `sudo dnf versionlock delete rakitra-waf` first.

### Certain version on Alpine

As `root`:

```sh
FILE="rakitra-waf-$VERSION-r0.$(apk --print-arch).apk"
cd /tmp
wget "$FILES/$FILE" "$FILES/SHA256SUMS"
grep " $FILE\$" SHA256SUMS | sha256sum -c
apk add --allow-untrusted "./$FILE"
```

`--allow-untrusted` is needed because the file does not come from the repository. The line before it checks the file instead. Alpine keeps this version until you run `apk add --upgrade rakitra-waf`.

## Work with the service

| Task | Command |
|---|---|
| Start | `sudo systemctl start rakitra-waf` |
| Stop | `sudo systemctl stop rakitra-waf` |
| Restart | `sudo systemctl restart rakitra-waf` |
| Use a changed configuration file, without a restart | `sudo rakitra-waf reload` |
| Read the log | `journalctl -u rakitra-waf -f` |

On Alpine, use `rc-service rakitra-waf start`, `stop`, or `restart`, and read the log with `tail -f /var/log/rakitra-waf/rakitra-waf.log`.

A stop waits until running requests are finished. While the service is stopped, your site cannot be reached.

## Build the packages yourself

You need a computer with Docker and Git. The result is in the folder `dist`:

```sh
git clone https://github.com/rakitra-apps/rakitra-waf.git
cd rakitra-waf
docker build -f deploy/docker/Dockerfile --target packages --output dist .
docker build -f deploy/docker/Dockerfile --target apk --output dist/apk .
```

They are for the processor of your computer. Add `--platform linux/amd64` or `--platform linux/arm64` after `docker build` for another one, which is slower. Install them with `apt install ./NAME.deb`, `dnf install ./NAME.rpm`, or `apk add --allow-untrusted ./NAME.apk`.

---

Previous: [Quick start](quick-start.md) · Next: [Offline package](offline-package.md)
