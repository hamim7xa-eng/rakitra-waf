# Offline package

[Rakitra WAF documentation](../README.md) › [Installation](README.md)

One archive with a program that needs no other libraries. It works on Linux with systemd, also with an old glibc, and downloads nothing during installation.

## Step 1: build the archive

On a computer with Docker, Git, and internet access:

```sh
git clone https://github.com/rakitra-apps/rakitra-waf.git
cd rakitra-waf
docker build -f deploy/docker/Dockerfile --target offline --output dist/offline .
```

`dist/offline` now has a file such as `rakitra-waf-0.1.0-alpha.0-linux-x86_64-musl.tar.gz`. Add `--platform linux/arm64` after `docker build` for a server with an ARM processor.

## Step 2: copy it to the server

Use `scp`, or a USB stick when the server has no network.

## Step 3: install it

```sh
tar -xzf rakitra-waf-*-musl.tar.gz
cd rakitra-waf-*-musl
sudo ./install.sh
```

The script puts the program, the service, and a first configuration file in the same places as the [packages](README.md#where-files-are).

## Step 4: start the service

Make sure that ports 80 and 443 are free, as in [Linux packages, step 4](linux-packages.md#step-4-free-the-ports). Then:

```sh
sudo systemctl enable --now rakitra-waf
sudo rakitra-waf status
```

Go on with [First setup](first-setup.md).

## All options of the script

| Command | What it does |
|---|---|
| `sudo ./install.sh` | Installs, or upgrades when it is already installed |
| `sudo ./install.sh remove` | Removes the program. Configuration and data stay |
| `sudo ./install.sh purge` | Removes the program, configuration, and all data. This cannot be undone |

## What does not work without internet

| Function | What to do instead |
|---|---|
| Certificates from Let's Encrypt | Use [your own certificate](first-setup.md#your-own-certificate) |
| Looking for updates | [Upload a signed package](../tutorial/cli/updates.md#update-upload), or run `install.sh` of a newer archive |
| Threat feeds and patch packages by address | Host them on a server inside your network |
| Telegram, Discord, and the AI Advisor | A webhook or syslog server inside your network works |

---

Previous: [Linux packages](linux-packages.md) · Next: [Docker](docker.md)
