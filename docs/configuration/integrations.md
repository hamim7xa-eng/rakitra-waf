# Integrations

[Rakitra WAF documentation](../README.md) › [Configuration](README.md)

All of these are off until you set them up. The CLI, TUI, and panel can do it for you and make the secret files.

## Metrics

Numbers for Prometheus, at `/metrics`.

```yaml
metrics:
  listen: 127.0.0.1:9100
  token_file: /etc/rakitra-waf/secrets/metrics
```

| Setting | Default | Meaning |
|---|---|---|
| `listen` | `127.0.0.1:9100` | Address and port |
| `token_file` | absent | File with a token that Prometheus must send. Needed when other computers can reach the address |

In Prometheus:

```yaml
scrape_configs:
  - job_name: rakitra-waf
    authorization: { credentials_file: /etc/prometheus/rakitra-waf.token }
    static_configs:
      - targets: ["10.0.0.5:9100"]
```

The endpoint does not use HTTPS. Limit its port in the firewall, or use a private network. Prometheus also tells you when Rakitra WAF itself is down, through its own value `up`.

## Notifications

```yaml
notifications:
  telegram: { chat_id: "-1001234567890", token_file: /etc/rakitra-waf/secrets/telegram }
  discord: { url_file: /etc/rakitra-waf/secrets/discord }
  webhook: { url_file: /etc/rakitra-waf/secrets/webhook }
  pause_minutes: 15
```

| Setting | Default | Meaning |
|---|---|---|
| `telegram.chat_id` | required | Number of a chat, or `@name` of a channel |
| `telegram.token_file` | required | File with the token of your bot |
| `telegram.api` | `https://api.telegram.org` | Other address, for your own Bot API server |
| `discord.url_file` | required | File with the webhook address of a Discord channel |
| `webhook.url_file` | required | File with an address of your own that gets JSON |
| `block_spikes` | `true` | Many more blocked requests than usual: at least 50 in a minute, and 5 times the average of the hour before |
| `upstreams` | `true` | An upstream stopped answering, or is back |
| `certificates` | `true` | A certificate ends soon, or could not be issued |
| `every_block` | `false` | Every blocked request, put together during the pause. Contains IP addresses of visitors |
| `pause_minutes` | `15` | Minutes between two messages about the same thing, 1 to 1440 |

A message that cannot be sent is tried again after 2, 10, and 30 seconds. The webhook gets this JSON. Slack and similar services show the field `text`:

```json
{
  "source": "rakitra-waf",
  "server": "waf-1",
  "test": false,
  "text": "the message as people read it",
  "alerts": [
    {"time": 1798566215035, "kind": "block", "app": "shop", "text": "4 requests blocked in shop, the last one RKT-1DCC-C6EE POST /login from 203.0.113.77"}
  ]
}
```

## Syslog

Sends events and the audit log to a log server or SIEM, in the format RFC 5424.

```yaml
syslog:
  address: siem.example.com:6514
  protocol: tls
  format: json
```

| Setting | Default | Meaning |
|---|---|---|
| `address` | required | `host:port` |
| `protocol` | `tls` | `tls`, `tcp`, or `udp`. Only `tls` is encrypted. With `udp` nobody notices a lost message |
| `format` | `json` | `json`, or `cef` for the Common Event Format |
| `ca` | absent | PEM file with your own authority, when it signed the certificate of the server |

Up to 5,000 messages wait while the server is down. They are lost when the service stops, but events and the audit log stay in the database.

## AI Advisor

A language model that explains events. It only reads and cannot change anything. [AI Advisor and AI chat](../tutorial/web/ai-advisor-and-chat.md) describes what is sent to the company and what is hidden first.

```yaml
advisor:
  enabled: true
  provider: openai
  model: MODEL_NAME
  api_key_file: /etc/rakitra-waf/secrets/advisor
```

| Setting | Default | Meaning |
|---|---|---|
| `enabled` | `false` | Whether people can ask |
| `provider` | absent | `openai`, `anthropic`, `google_vertex`, or `deepseek`. Other addresses are not possible |
| `model` | empty | Name of the model at that company |
| `api_key_file` | absent | File with the API key. For Google Cloud, the JSON file of a service account |
| `project` | the project of the key | Google Cloud only |
| `region` | absent | Google Cloud only: where data is processed, such as `europe-west4` |
| `questions_per_day` | `100` | For everyone together |
| `viewers_may_ask` | `false` | Whether viewers may ask too. They can always read answers |
| `send_marked_values` | `true` | Send the text that a rule matched, masked. Without it, answers are less certain |
| `chat.mode` | `off` | `look` turns the AI chat on |
| `chat.messages_per_day` | `200` | For everyone together |
| `chat.messages_per_person` | `50` | For one person each day |
| `chat.keep_days` | `30` | How long people can read their conversations, 1 to 365 |

Make a separate key with a spending limit at the company.

---

Previous: [Rules](rules.md) · Next: [Cluster](cluster.md)
