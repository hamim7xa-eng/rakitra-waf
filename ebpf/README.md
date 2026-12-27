# Rakitra WAF eBPF program

This program runs inside the Linux kernel and counts TCP events on the server: retransmitted
packets, incoming connections, and failed connections. The numbers show up in `/metrics`. It is
optional, and the WAF works fully without it.

## Building (on Linux)

```bash
# Use the official bpf-linker release; `cargo install` needs LLVM on the machine.
curl -sSL "https://github.com/aya-rs/bpf-linker/releases/download/v0.13.0/bpf-linker-$(uname -m)-unknown-linux-musl.tar.zst" \
  | tar --zstd -x -C ~/.cargo/bin
cargo build --release      # inside this ebpf/ folder; uses Rust nightly
```

The result is `target/bpfel-unknown-none/release/rakitra-probe`.

## Turning it on

```yaml
ebpf:
  enabled: true
  program: /usr/local/lib/rakitra-waf/rakitra-probe
```

The process needs the `CAP_BPF` and `CAP_PERFMON` capabilities, and kernel 5.8 or newer.
