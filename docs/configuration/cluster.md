# Cluster

[Rakitra WAF documentation](../README.md) › [Configuration](README.md)

One server is enough for most sites. Use several when one cannot handle the traffic, or when your site must stay up while one is replaced.

> [!NOTE]
> The cluster functions pass our automatic tests, but have not been proven on real servers.

## How it works

One server is the controller. It holds the configuration and handles no visitors. The other servers are nodes. They fetch the configuration from the controller and protect your applications. A load balancer or DNS divides visitors between the nodes.

```mermaid
flowchart LR
    V[Visitors] --> L[Load balancer]
    L --> N1[Node web1]
    L --> N2[Node web2]
    N1 --> A[Your application]
    N2 --> A
    N1 -.->|configuration| C[Controller]
    N2 -.->|configuration| C
    N1 -.-> D[(PostgreSQL and Redis)]
    N2 -.-> D
    C -.-> D
```

Nodes keep working with their last configuration when the controller or the database is down. You make changes only on the controller. A node refuses them.

## Set it up

1. Install Rakitra WAF on the controller and on each node.

2. On the controller, make the certificates. `--host` is the name that nodes use to reach the controller:

   ```sh
   sudo rakitra-waf cluster init --host waf-controller.internal
   sudo rakitra-waf cluster add-node web1
   sudo rakitra-waf cluster add-node web2
   ```

3. Copy `ca.crt`, `web1.crt`, and `web1.key` from `/etc/rakitra-waf/cluster` to the same folder on `web1`. Do the same for `web2`. Never copy `ca.key`.

4. Make sure that the service can read the files, on every server:

   ```sh
   sudo chown -R rakitra-waf:rakitra-waf /etc/rakitra-waf/cluster
   ```

5. On the controller, add this to the configuration file:

   ```yaml
   cluster:
     role: controller
     ca_file: /etc/rakitra-waf/cluster/ca.crt
     certificate_file: /etc/rakitra-waf/cluster/server.crt
     key_file: /etc/rakitra-waf/cluster/server.key
     listen: 0.0.0.0:7443
     nodes: [web1, web2]
   ```

6. On `web1`, add this. On `web2`, use its own certificate:

   ```yaml
   cluster:
     role: node
     ca_file: /etc/rakitra-waf/cluster/ca.crt
     certificate_file: /etc/rakitra-waf/cluster/web1.crt
     key_file: /etc/rakitra-waf/cluster/web1.key
     controller: https://waf-controller.internal:7443
   ```

7. Set up [PostgreSQL](#postgresql) and [shared limits](#shared-limits) on all servers.

8. Open port 7443 of the controller for the nodes only, then restart the service everywhere.

9. On the controller, check that all nodes are there:

   ```sh
   sudo rakitra-waf cluster status
   ```

## All settings

| Setting | Default | Meaning |
|---|---|---|
| `cluster.role` | required | `controller` or `node` |
| `cluster.ca_file` | required | Certificate of the cluster authority |
| `cluster.certificate_file` | required | Certificate of this server |
| `cluster.key_file` | required | Private key of this server |
| `cluster.listen` | absent | Controller: address for nodes |
| `cluster.nodes` | `[]` | Controller: names of the nodes that may connect |
| `cluster.controller` | absent | Node: address of the controller, with `https://` |
| `cluster.interval_seconds` | `5` | Node: how often it asks for changes, 1 to 300 |

The controller sends certificates, GeoIP databases, lists, schemas, and plugins along with the configuration. It does not send the secrets folder, so copy files in it to the nodes yourself.

## PostgreSQL

Puts events, accounts, exceptions, and history of all servers in one database.

```yaml
storage:
  postgres_file: /etc/rakitra-waf/secrets/postgres
```

The file has one line: `postgres://waf:PASSWORD@db.example.com/waf`. Other files, such as certificates, stay in the folder of `storage.path`.

The built-in backup does not contain a PostgreSQL database. Use `pg_dump` for it. When the database is down, the servers keep inspecting requests.

## Shared limits

Without this, each node counts rate limits on its own, so a visitor who reaches two nodes gets twice as many requests.

```yaml
shared_limits:
  redis_file: /etc/rakitra-waf/secrets/redis
```

The file has one line: `redis://:PASSWORD@redis.example.com:6379`. The connection is not encrypted, so keep Redis in a private network. While Redis is down, each node counts on its own.

## Kubernetes

Turns `Ingress` objects into applications. The [Helm chart](../installation/kubernetes.md) sets this for you.

```yaml
kubernetes:
  class: rakitra
  gateway_api: false
```

| Setting | Default | Meaning |
|---|---|---|
| `class` | `rakitra` | Only objects with this class |
| `namespace` | absent | Only this namespace. All when absent |
| `gateway_api` | `false` | Also read `HTTPRoute` objects |
| `interval_seconds` | `10` | How often it looks for changes, 2 to 300 |
| `cluster_domain` | `cluster.local` | Domain of the cluster, when yours has another one |

---

Previous: [Integrations](integrations.md) · Next: [Plugins and eBPF](plugins-and-ebpf.md)
