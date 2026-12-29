# Linux packages

[Rakitra WAF documentation](../README.md) › [Installation](README.md)

For Debian 12, Ubuntu 24.04, a recent Fedora, and newer versions. The packages need glibc 2.36 or newer. Check with `ldd --version`. When yours is older, use the [offline package](offline-package.md).

## Step 1: build the packages

Do this on a computer with Docker and Git. It can be your laptop.

```sh
git clone https://github.com/rakitra-apps/rakitra-waf.git
cd rakitra-waf
docker build -f deploy/docker/Dockerfile --target packages --output dist .
```

The folder `dist` now has a `.deb` file and an `.rpm` file.

The packages are built for the processor of your computer. To build for a server with another processor, add `--platform linux/amd64` or `--platform linux/arm64` after `docker build`. This is slower.

## Step 2: copy the package to the server

```sh
scp dist/rakitra-waf_*.deb you@your-server:       # Debian, Ubuntu
scp dist/rakitra-waf-*.rpm you@your-server:       # Fedora
```

## Step 3: install it

On the server:

```sh
sudo apt install ./rakitra-waf_*.deb       # Debian, Ubuntu
sudo dnf install ./rakitra-waf-*.rpm       # Fedora
```

Keep the `./` in front of the name. Without it, `apt` looks for the package on the internet.

The installation makes a system user named `rakitra-waf`, a configuration file with all built-in detectors, and a systemd service. The service is not started for you, because ports 80 and 443 may still be in use.

## Step 4: free the ports

See what uses them now:

```sh
sudo ss -ltnp 'sport = :80 or sport = :443'
```

When the list is empty, go on. When you see a web server, move it to another port or stop it. For Nginx, for example, change `listen 80;` to `listen 127.0.0.1:3000;` and reload it. Your site cannot be reached until Rakitra WAF is set up, so choose a quiet moment.

## Step 5: start the service

```sh
sudo systemctl enable --now rakitra-waf
sudo rakitra-waf status
```

`enable` also starts it after a reboot. `status` answers when the service works:

```console
● Online
Version       0.1.0-alpha.0
Applications  0
Uptime        3 seconds
```

If it does not start, read the reason with `journalctl -u rakitra-waf -n 50`, and see [Troubleshooting](../troubleshooting.md).

## Step 6: set it up

Go on with [First setup](first-setup.md). To make the Tab key complete commands in your shell, see [completions](../tutorial/cli/getting-started.md#completions).

## Work with the service

| Task | Command |
|---|---|
| Start | `sudo systemctl start rakitra-waf` |
| Stop | `sudo systemctl stop rakitra-waf` |
| Restart | `sudo systemctl restart rakitra-waf` |
| Use a changed configuration file, without a restart | `sudo rakitra-waf reload` |
| Read the log | `journalctl -u rakitra-waf -f` |

A stop waits until running requests are finished. While the service is stopped, your site cannot be reached.

---

Previous: [Installation](README.md) · Next: [Offline package](offline-package.md)
