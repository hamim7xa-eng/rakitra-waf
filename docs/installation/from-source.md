# From source

[Rakitra WAF documentation](../README.md) › [Installation](README.md)

For trying Rakitra WAF on your own computer, or for changing the code. It runs on Linux and macOS.

## What you need

| Tool | Version |
|---|---|
| Rust | 1.100.0. `rustup` reads the version from `rust-toolchain.toml` and installs it by itself |
| C compiler, Perl, and `cmake` | Any recent version |
| Node.js | 24 |
| pnpm | 12.11.2 |

On Debian and Ubuntu, `sudo apt install build-essential perl cmake` installs the second row. On macOS, `xcode-select --install` and `brew install cmake` do.

## Step 1: build

```sh
git clone https://github.com/rakitra-apps/rakitra-waf.git
cd rakitra-waf
cd web && pnpm install && pnpm build && cd ..
cargo build --release
```

Build the web panel first, because it becomes part of the program. The result is `target/release/rakitra-waf`.

## Step 2: make a test configuration

The example uses folders that only `root` can write. This makes a copy that uses the folder `dev-run`:

```sh
mkdir -p dev-run
sed -e 's|/run/rakitra-waf|dev-run|' -e 's|/var/lib/rakitra-waf|dev-run|' \
  examples/rakitra-waf.yaml > dev-run/rakitra-waf.yaml
```

## Step 3: start it

```sh
target/release/rakitra-waf run --config dev-run/rakitra-waf.yaml
```

It listens on port 8080. The panel is at `http://127.0.0.1:9180`. Stop it with Ctrl+C.

The example protects `shop.example.com` and passes requests to `127.0.0.1:3000`. Start any web application on that port to see normal requests arrive. For a quick test, `python3 -m http.server 3000` in an empty folder is enough.

## Step 4: send an attack

In a second terminal, in the same folder:

```sh
export RAKITRA_WAF_SOCKET=dev-run/admin.sock
curl -i -H 'Host: shop.example.com' 'http://127.0.0.1:8080/download?file=../../etc/passwd'
target/release/rakitra-waf events list
```

`curl` gets status `403` and a page with an ID. `events list` shows the same ID.

The variable `RAKITRA_WAF_SOCKET` tells the CLI where this server is. Without it, the CLI looks in `/run/rakitra-waf`.

## Step 5: create an account for the panel

```sh
target/release/rakitra-waf init
```

[First setup](first-setup.md#step-1-create-your-account) explains the questions.

To work on the code, go on with [Development](../development/README.md).

---

Previous: [Kubernetes](kubernetes.md) · Next: [First setup](first-setup.md)
