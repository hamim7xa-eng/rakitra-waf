# Security check and cluster in the CLI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [CLI tutorial](README.md)

Find ways around the protection, and run several servers together. The same topic for the [TUI](../tui/security-check-and-cluster.md) and the [web panel](../web/security-check-and-cluster.md).

## doctor

Looks for weak spots in your setup: an application that can be reached without passing Rakitra WAF, forged visitor addresses, missing HTTPS, a disk that gets full, and more.

```
rakitra-waf doctor [OPTIONS]
```

It has no options of its own.

```console
$ rakitra-waf doctor
! medium  blog: No HTTPS
    Evidence   This application has no tls section
    Impact     Passwords and cookies can be read on the network, unless a proxy in front handles HTTPS.
    Fix        Add tls with acme: true, or your own certificate.
! medium  shop: Client IP headers can be forged
    Evidence   trusted_proxies 127.0.0.0/8 is very wide
    Impact     Anyone on that network can claim to be another IP and get past the IP lists.
    Fix        List only the addresses of the CDN or proxy actually in front of Rakitra WAF.
! medium  shop: No HTTPS
    Evidence   This application has no tls section
    Impact     Passwords and cookies can be read on the network, unless a proxy in front handles HTTPS.
    Fix        Add tls with acme: true, or your own certificate.
i info    blog: Attacks are only recorded
    Evidence   mode: detect
    Impact     Attacks still reach the application.
    Fix        See `rakitra-waf readiness`, then change the mode to block.
✓ good    blog: Upstream is not exposed
    Evidence   No upstream on a public address accepts connections
✓ good    blog: Client IP
    Evidence   Forwarding headers from clients are ignored, so they cannot be forged
✓ good    shop: Upstream is not exposed
    Evidence   No upstream on a public address accepts connections
✓ good    shop: Mode
    Evidence   Attacks are blocked
✓ good    Storage
    Evidence   0 MB of 1024 MB, events: 19, recordings: 26
✓ good    Remote access
    Evidence   Closed. The panel can only be opened on this server
```

| Sign | Level | What to do |
|---|---|---|
| `✕ critical` | Someone can get around the protection now | Repair it today. The exit code is 1 |
| `! medium` | A real weakness | Plan it |
| `i info` | Good to know | Read it once |
| `✓ good` | Checked, and in order | Nothing |

Each finding says what was seen, why it matters, and how to repair it.

Run it after you add an application or change the network. A script can use the exit code:

```sh
rakitra-waf doctor > doctor.txt || mail -s "Rakitra WAF: critical finding" alex@example.com < doctor.txt
```

When [remote access](../../configuration/server.md#remote-access) is on, `doctor` also shows the fingerprint of the certificate. You need it for [`login`](getting-started.md#login).

The [AI Advisor](ai-advisor-and-chat.md#advisor-next) can put the findings in order.

## cluster status

In a cluster, one server is the controller. The others are nodes that copy its configuration. [Cluster](../../configuration/cluster.md) explains the whole setup.

```
rakitra-waf cluster status [OPTIONS]
```

It has no options of its own.

On a single server:

```console
$ rakitra-waf cluster status
This server stands alone.
```

On the controller:

```console
$ rakitra-waf cluster status
Role      controller
Revision  8c1f0e5a2b77
  web1  current
  web2  behind
```

`current` has the latest configuration, `behind` does not yet, and `not connected yet` was never seen. Wait a minute when a node is behind. If it stays so, look at the log of that node.

## cluster init

Makes the certificate authority of the cluster, and the certificate of the controller. Run it once, on the controller.

```
rakitra-waf cluster init [OPTIONS] --host <HOSTS>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `--dir <DIR>` | `/etc/rakitra-waf/cluster` | Folder for the certificates and keys. |
| `--host <HOSTS>` | required | Name or address that nodes use to reach the control plane. |

```console
$ rakitra-waf cluster init --host control.example.com
Cluster certificates created in cl. Keep ca.key safe.
```

`--host` is the name that the nodes use to reach the controller. It can be repeated.

Everybody with `ca.key` can add a server to your cluster, so keep it on the controller.

## cluster add-node

Makes a certificate for one node. Run it on the controller.

```
rakitra-waf cluster add-node [OPTIONS] <NAME>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<NAME>` | required | Node name, the same as in cluster.nodes. |
| `--dir <DIR>` | `/etc/rakitra-waf/cluster` | Folder where `cluster init` put the certificates. |

```console
$ rakitra-waf cluster add-node edge-1
Copy ca.crt, edge-1.crt, and edge-1.key from cl to that node, then add "edge-1" to cluster.nodes on the control plane.
ca.crt
ca.key
edge-1.crt
edge-1.key
server.crt
server.key
```

---

Previous: [Configuration and history in the CLI](configuration-and-history.md) · Next: [Rule packages and feeds in the CLI](rule-packages-and-feeds.md)
