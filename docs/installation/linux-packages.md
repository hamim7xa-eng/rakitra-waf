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
Version       0.1.0-alpha.0
Applications  0
Uptime        3 seconds
```

Right after the start, `status` can say that it cannot connect. Wait a second, and try again. If it does not start, read the reason with `journalctl -u rakitra-waf -n 50`, or in `/var/log/rakitra-waf/rakitra-waf.log` on Alpine, and see [Troubleshooting](../troubleshooting.md).

## Step 5: set it up

Go on with [First setup](first-setup.md). To make the Tab key complete commands in your shell, see [completions](../tutorial/cli/getting-started.md#completions).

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

Previous: [Installation](README.md) · Next: [Offline package](offline-package.md)
