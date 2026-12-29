# User guide

This guide takes you from an empty server to a protected application, then covers day-to-day work. Follow sections 1 to 6 in order the first time. The rest can be read when you need it.

> Rakitra WAF is in pre-alpha. Try it on a test server, not in front of a production application.

## Contents

1. [How it works](#1-how-it-works)
2. [Install](#2-install)
3. [Create the first account](#3-create-the-first-account)
4. [Add an application](#4-add-an-application)
5. [Turn on HTTPS](#5-turn-on-https)
6. [Move from detect to block](#6-move-from-detect-to-block)
7. [Events and false positives](#7-events-and-false-positives)
8. [Rules and virtual patches](#8-rules-and-virtual-patches)
9. [IP, country, and network lists](#9-ip-country-and-network-lists)
10. [Bots, login protection, and access gates](#10-bots-login-protection-and-access-gates)
11. [API protection, CRS, and feeds](#11-api-protection-crs-and-feeds)
12. [Users, roles, and tokens](#12-users-roles-and-tokens)
13. [Terminal interface and remote access](#13-terminal-interface-and-remote-access)
14. [Metrics, notifications, and SIEM](#14-metrics-notifications-and-siem)
15. [Data retention and export](#15-data-retention-and-export)
16. [Backup and restore](#16-backup-and-restore)
17. [Updates](#17-updates)
18. [Several servers](#18-several-servers)
19. [Plugins and eBPF](#19-plugins-and-ebpf)
20. [Troubleshooting](#20-troubleshooting)

## 1. How it works

Rakitra WAF is a reverse proxy. Visitors connect to it, it inspects each request, and it forwards the good ones to your application.

```
visitor  ──►  Rakitra WAF (ports 80, 443)  ──►  your application (e.g. 127.0.0.1:3000)
```

| Word | Meaning |
|---|---|
| Application | One website or API: its domains, its upstream servers, and its settings |
| Upstream | The server that actually runs your application |
| Mode | `detect` records attacks and lets them through, `block` rejects them, `off` inspects nothing |
| Rule | A check, either a built-in detector or one you write |
| Score | Each matching rule adds points. A request is blocked when the total reaches the application's `threshold` (default 5) |
| Block ID | A code such as `RKT-7F3A-91C2` shown on the block page. Use it to find out why a request was blocked |

Three interfaces do the same work: the web panel, the command line (`rakitra-waf`), and a terminal interface (`rakitra-waf tui`). Settings are kept in one YAML file, `/etc/rakitra-waf/rakitra-waf.yaml`. Changes made in the panel or CLI are written back to that file.

## 2. Install

There are no official releases yet, so you build the packages yourself. You need a machine with Docker.

### Debian, Ubuntu, Fedora, and similar

```sh
git clone https://github.com/rakitra-apps/rakitra-waf.git
cd rakitra-waf
docker build -f deploy/docker/Dockerfile --target packages --output dist .
```

The packages need glibc 2.36 or newer (Debian 12, Ubuntu 24.04, or later). Copy one to the server and install it:

```sh
sudo apt install ./rakitra-waf_*.deb       # Debian, Ubuntu
sudo dnf install ./rakitra-waf-*.rpm       # Fedora and relatives
sudo systemctl enable --now rakitra-waf
```

The service is not started for you, because ports 80 and 443 may already be in use. Stop your current web server or move it to another port first.

### Older Linux, or a server without internet

```sh
docker build -f deploy/docker/Dockerfile --target offline --output dist/offline .
```

Copy the `.tar.gz` file to the server:

```sh
tar -xzf rakitra-waf-*-musl.tar.gz
cd rakitra-waf-*-musl
sudo ./install.sh                       # also used to upgrade
sudo systemctl enable --now rakitra-waf
```

`sudo ./install.sh remove` removes the program. `sudo ./install.sh purge` also removes the configuration and data.

### Docker Compose

Copy `examples/rakitra-waf.yaml` to `deploy/docker/rakitra-waf.yaml`, point the upstream at your application (inside a container, `127.0.0.1` means the container itself), then:

```sh
cd deploy/docker
docker compose up --detach
docker compose exec rakitra-waf rakitra-waf status
```

The configuration is mounted read-only. Edit the file on the host and run `docker compose exec rakitra-waf rakitra-waf reload`. The web panel is not reachable from outside the container unless you set up [remote access](#remote-access).

### Kubernetes

See the [Helm chart](../deploy/helm/rakitra-waf/README.md). Kubernetes support has been tried on test clusters (`kind`, and `k3s` with MetalLB), not yet on a cloud provider.

### From source

See [Run from source](../README.md#run-from-source).

## 3. Create the first account

There is no default password. Create the first administrator on the server:

```sh
sudo rakitra-waf init
```

It asks for an email and a password, shows a QR code for your authenticator app, and prints backup codes. Save the codes somewhere safe. To finish in a browser instead, run `sudo rakitra-waf init --web`.

The web panel listens on `http://127.0.0.1:9180` and accepts only local connections. From your own computer, open an SSH tunnel and then visit that address:

```sh
ssh -L 9180:127.0.0.1:9180 you@your-server
```

After installing from a package, commands on the server need `sudo`. The examples below leave it out.

## 4. Add an application

Suppose your application runs on the same server at port 3000 and is served as `shop.example.com`.

**In the panel:** open **Applications**, choose **Add application**, and follow the five steps: address, built with, HTTPS, protection, and go live.

**On the command line:**

```sh
rakitra-waf app probe 127.0.0.1:3000        # does the upstream answer?
rakitra-waf app add shop --domain shop.example.com --upstream 127.0.0.1:3000 --profile general
rakitra-waf app check shop                  # DNS, a normal visit, and a harmless sample attack
```

**What is it built with? (optional)** Every application that visitors reach over HTTP or HTTPS can be protected, in any language or framework. The core protection (SQL injection, XSS, and so on) is the same for all. If you tell what yours is built with, Rakitra WAF also watches files and pages that attackers look for there. Those rules only record at first.

In the panel you can search for the name, and **Test** or **Find out** may recognize it. That is a guess from the answer of your application (headers, cookies, and the start of the page), so it is only a suggestion. On the command line, `app probe` shows the guess, and `--profile` takes one of these:

| Your application | Profile | Extra rules |
|---|---|---|
| WordPress, WooCommerce | `wordpress` | XML-RPC, username lookup, PHP in the upload folder, `wp-config.php`, installer |
| Laravel, Filament, Livewire | `laravel` | Laravel logs, internal folders, Ignition and Telescope |
| Symfony | `symfony` | Profiler, internal folders |
| CodeIgniter | `codeigniter` | Internal folders, debug toolbar |
| PrestaShop, Moodle, Nextcloud, CakePHP, Yii, plain PHP | `php` | Composer files, `phpinfo`, Adminer, PHPUnit |
| Joomla | `joomla` | `configuration.php`, settings through the web API, installer, PHP in the image folder |
| Drupal | `drupal` | `settings.php`, private files, installer, PHP in the upload folder, code in form names |
| Magento, Adobe Commerce | `magento` | `env.php`, logs, setup pages, PHP in the media folder |
| Next.js | `nextjs` | Project files, `.next` folder, development server, skipping the middleware |
| React, Vue, Nuxt, Angular, Svelte, Astro, Express, NestJS | `node` | Project files, Vite development server |
| Django, Flask, FastAPI, Odoo | `python` | Source and SQLite files, debug toolbar, Werkzeug debugger |
| Ruby on Rails | `rails` | Keys, settings, logs, debug pages |
| Spring Boot | `spring` | Actuator, H2 console, Jolokia |
| ASP.NET | `aspnet` | `web.config`, internal folders, `elmah.axd`, `trace.axd` |
| Only an API: REST, GraphQL, gRPC | `api` | Debug and monitoring endpoints, unusual methods |
| Go, Rust, other Java, plain HTML, and everything that is not listed | `general` | None of its own |

Every profile also has a rule for secret and backup files. The Actuator rule (`spring`, `api`) also matches health checks of a monitoring service, so allow that service before you let the rule block.

Not sure? Choose `general`, or nothing in the panel. For a website with its own API, choose what the pages are built with. Databases, email, SSH, FTP, and other services that do not speak HTTP cannot be protected.

An application added with this command starts in `detect` mode, so nothing is blocked yet. The panel asks what you want.

`app check` works before you change DNS. You can also test with curl:

```sh
curl -i -H 'Host: shop.example.com' 'http://127.0.0.1/?file=../../etc/passwd'
```

When the request works as expected, point your domain's DNS record at the server.

Other useful commands:

```sh
rakitra-waf app list                        # state of upstreams and certificates
rakitra-waf app show shop                   # every setting and its name
rakitra-waf app set shop threshold=4 limits.depth=16
rakitra-waf app remove shop --dry-run
```

**In the configuration file:** every setting is explained in [examples/rakitra-waf.yaml](../examples/rakitra-waf.yaml). After editing:

```sh
rakitra-waf config check --config /etc/rakitra-waf/rakitra-waf.yaml
rakitra-waf reload
```

A reload keeps existing connections. If the new file has an error, the old settings stay active.

### Behind a CDN or load balancer

If something sits in front of Rakitra WAF, list its addresses, otherwise every visitor appears to come from it:

```yaml
client_ip: { trusted_proxies: ["10.0.0.0/8"], header: x-forwarded-for }
```

## 5. Turn on HTTPS

The package configuration already listens on port 443 (`proxy.listen_tls`). Choose one of:

```sh
# Automatic certificate from Let's Encrypt. DNS must already point to this server.
rakitra-waf app set shop --acme --accept-terms --email you@example.com

# Your own certificate
rakitra-waf app set shop --certificate shop.pem --key shop.key
```

HTTP is then redirected to HTTPS. Turn on HSTS only after HTTPS has been stable for a while, because browsers remember it for a year. Let's Encrypt is used with HTTP-01, so wildcard domains are not supported.

## 6. Move from detect to block

This is the step most people are nervous about, so work through it in order.

1. **Leave the application in `detect` for a while.** A few days of normal traffic is a good start.
2. **Look for gaps.** `rakitra-waf doctor` reports ways to get around the protection, such as an upstream that is reachable directly from the internet.
3. **Read what was flagged.**

   ```sh
   rakitra-waf stats --since 7d
   rakitra-waf events list --since 7d
   rakitra-waf events show RKT-7F3A-91C2      # which part of the request matched, and why
   rakitra-waf false-positive list
   ```

4. **Fix false positives** with [exceptions](#7-events-and-false-positives).
5. **Try the change on recorded traffic.** Replay sends nothing to your application.

   ```sh
   rakitra-waf replay --since 7d --enforce    # as if everything in detect mode blocked
   rakitra-waf readiness                      # rules that look safe to block
   ```

6. **Switch on blocking.**

   ```sh
   rakitra-waf app mode shop block
   ```

If something goes wrong, go back:

```sh
rakitra-waf app mode shop detect
# or turn protection off for a limited time
rakitra-waf app mode shop off --reason "release fix" --for 2h
```

`off` always needs a reason and a duration. The previous mode returns by itself.

### Configuration history

```sh
rakitra-waf config apply new.yaml      # shows the differences, asks, then applies
rakitra-waf config history
rakitra-waf config diff --help
rakitra-waf config rollback 3
```

In the panel this is **Settings, Configuration**: **What changed?** compares a version with the one before, and **Go back to this** restores it after showing the effect.

Any change that weakens protection is pointed out and needs your approval. In scripts, add `--yes`, and also `--accept-loosening` for changes that weaken protection. Every command accepts `--json`.

## 7. Events and false positives

```sh
rakitra-waf events list --app shop --action blocked --since 24h
rakitra-waf events tail                                      # follow new events
rakitra-waf events export --since 7d --output events.jsonl
```

A visitor who is blocked sees a block ID. Ask them for it, then run `events show`.

In the panel, **Activity** has a page **Blocked by mistake?**. It lists requests that may come from real visitors (false positives), shows what they sent, and asks one question: is this a real visitor?

- **Yes, let it through** makes an exception, after showing its effect.
- **No, an attack** keeps it blocked and takes it off the list.

Nothing changes until you answer. **Exceptions** shows what you let through, until when, and how often it was needed.

On the command line: if the request was legitimate, create a narrow exception. It must have a reason and an expiry:

```sh
rakitra-waf exception add --event RKT-7F3A-91C2 --expires 7d --reason "address field contains ../" --dry-run
rakitra-waf exception add --event RKT-7F3A-91C2 --expires 7d --reason "address field contains ../"
rakitra-waf exception list
rakitra-waf exception extend ID --expires 30d
rakitra-waf exception revoke ID
```

An exception taken from an event skips one value on one path. Attacks in other values are still blocked.

If the flagged request really was an attack, mark it so it leaves the false positive list:

```sh
rakitra-waf false-positive dismiss RKT-7F3A-91C2
```

### See a whole attack

**Activity, Incidents** puts the suspicious requests of one visitor together. You see how far that visitor went:

1. Looking around
2. Trying to sign in
3. Attacking
4. Planting a program
5. Leaking data

An incident ends after 30 quiet minutes, or after 24 hours. It is critical or high when something serious was not blocked. Nothing is blocked because of an incident: you decide that.

```sh
rakitra-waf incident list --level high --since 7d
rakitra-waf incident show INC-7F3A-91C2-04BD
rakitra-waf incident report INC-7F3A-91C2-04BD --output report.pdf --time-zone Asia/Jakarta
```

A report explains the incident in plain words for people who do not use Rakitra WAF: what happened, what it means, and what to do now. End the file name with `.pdf`, `.html`, or `.md`. It contains visitor IP addresses, so share it only with people who may see them.

Reports from the panel are in the language that you chose for reports, and in your own time. Reports from the command line and the TUI are in English. The time zone is always written in the report.

Keep in mind:

- "Not blocked" means that the request reached your application. Rakitra WAF cannot see whether the attack worked.
- People who share an IP can become one incident, and an attacker who changes IP becomes several.
- Your own rules count as "Other", because their stage is not known.
- PDF files have the letters of their language and of Western Europe. Others, such as Arabic, become `?`. HTML and Markdown have all letters.

### Ask the AI Advisor

A language model can look at an event and say whether it was probably an attack or a real visitor, why, and what to do next. It only gives advice: it cannot change anything, and you decide. It is off until an administrator turns it on.

**Turn it on** under Settings, **AI Advisor**:

1. Choose a company: OpenAI, Anthropic, Google Cloud (Gemini in Vertex AI), or DeepSeek. The page says what each does with the data it receives. DeepSeek does not rule out training with it, stores it in China, and gives no end date, so check first whether your rules about personal data allow that.
2. Make a separate API key there, with a **spending limit**, and enter it. For Google Cloud this is the JSON file of a service account with the role Vertex AI User, and a region.
3. Choose **Test the connection**, then **Review and save**, and agree that the data goes to this company.

There is no way to use another address, a router, or a model of your own.

**Ask** "Was this a real visitor?" on an event, or on a card in "Blocked by mistake?". On Home and on the security check you can ask **What should I do first?**: you get at most five tasks in order, each with a reason and a button. The tasks come from Rakitra WAF. The model only orders and explains them. A task that you finished gets the word "Done".

On **Ready to block?** you can ask whether a rule can start to block. The model reads what the rule found so far, and says whether real visitors would be stopped. It can only be more careful than the page itself: when the page says that it is too early, so does the Advisor. For a rule that found nothing yet, nothing is sent.

The answer names its facts, and **See what was sent** shows everything the company received. The buttons next to a step only open a form or page. Nothing changes until you send it.

- It can be wrong. `deepseek-flash` of DeepSeek passed our tests with made-up cases ([results](AI-ADVISOR.md#results)). All other models say "not tested".
- You only get answers from facts that your account may see. An operator or admin can ask. Viewers can read answers, and ask when an administrator allows it. An API token needs `advisor:ask` next to the rights for the data.
- Everyone together can ask 100 questions a day. An administrator can change that.
- The audit log says who asked, and what the model looked at.

**What is sent** is masked first: values of parameters, bodies, headers, IPs, domains, and names. Masking works by rules and can miss something, such as the name of a person in a comment. To see the facts without sending anything:

```sh
rakitra-waf advisor event RKT-7F3A-91C2 --show-facts   # was this a real visitor?
rakitra-waf advisor next --show-facts                  # what should I do first?
rakitra-waf advisor ready words-001 --show-facts       # can this rule start to block?
```

The list at the end says who "visitor 1" is, and only you see it. This also helps without a model.

**On the command line:**

```sh
rakitra-waf advisor status --companies                 # is it on, and what does each company do with data?
rakitra-waf advisor set --provider openai --model MODEL --key-file KEY
rakitra-waf advisor test                               # sends one fixed sentence
rakitra-waf advisor event RKT-7F3A-91C2                # ask, and wait for the answer
rakitra-waf advisor event RKT-7F3A-91C2 --sent         # also show everything that was sent
rakitra-waf advisor next                               # what should I do first?
rakitra-waf advisor ready words-001                    # can this rule start to block?
rakitra-waf advisor ready --app blog                   # an application that only records
rakitra-waf advisor helped RKT-7F3A-91C2 yes           # did this help? Also: next, a rule, or app:blog
rakitra-waf advisor off
```

`--key-file -` reads the key from standard input. For Google Cloud, also give `--region`. An earlier answer about the same facts is shown again, unless you add `--again`. Ctrl+C stops the question on the server too. Below each step is the command for it, which asks before it changes something.

**In the TUI**, press `i` on an event, in "Blocked by mistake?", on Home, on the security check, or on "Ready to block?". That opens the Advisor and sends nothing: press `i` again to ask, or `s` to see first what is sent. The keys `1` to `5` open a task. For a rule, `b` starts to block, `m` opens the possible mistakes, and `t` tries it. The settings are under Settings, **AI Advisor**.

### Ask in your own words

In the **AI chat**, in the menu on the left, you ask what you want to know: "Which attacks were not blocked today?" or "What did 203.0.113.9 try?". The model looks things up on this server and explains what it found. It cannot change anything. If you ask it to block someone, it says where you can do that.

**Turn it on** under Settings, **AI Advisor**, in the part **AI chat**. It uses the company and key of the Advisor, and is a separate choice because people can type anything there.

- You see every step while it works. A step opens to what the company received.
- Each part of an answer says what it is based on. The small number after a sentence opens that fact. "Suggestion of the AI" means that no fact proves it.
- It can be wrong, also when it names a fact. No model was tested with the chat yet.
- It sees what your account may see. Operators and admins can chat. An API token needs `advisor:chat` next to the rights for the data.
- Your conversations are on the right. They are closed at first: the button at the top right opens them, and the browser remembers it.
- Only you can read your conversations. If you may no longer see something that a conversation used, you can only delete it.
- You can go on with a conversation for 24 hours, up to 30 messages. It is deleted after 30 days.
- IPs, passwords, and known names are replaced before your text is sent. The name of a customer is not always recognized, so **do not write personal data**. **See what is sent** shows the result first.

```sh
rakitra-waf advisor set --chat look
rakitra-waf chat ask "Which attacks were not blocked today?"
rakitra-waf chat ask "What did 203.0.113.9 try?" --preview   # shows what would be sent, and sends nothing
rakitra-waf chat ask                                         # one question after the other
rakitra-waf chat list
rakitra-waf chat show ID --sent
rakitra-waf chat delete ID
```

In the TUI, open **AI chat** under Activity and press `n`. While you write, `Tab` shows what would be sent. On an incident, `i` starts a question about it.

## 8. Rules and virtual patches

A virtual patch closes one known hole while you wait to fix the application. Put a rule in a file, for example `patch.yaml`:

```yaml
id: patch-001
name: Format parameter on /report
mode: detect
action: block
apps: [shop]
note: CVE-2026-0001
expires: 2027-01-31
when:
  all:
    - { field: path, equals: /report }
    - { field: "param:format", regex: "[^a-z]" }
```

Test it, add it, watch it, then let it block:

```sh
rakitra-waf rule test --file patch.yaml --path "/report?format=a%3Bb"
rakitra-waf rule add patch.yaml
rakitra-waf rule list
rakitra-waf rule mode patch-001 block
```

Fields are `method`, `ip`, `country`, `asn`, `path`, `args`, `query`, `body`, `filename`, `header:name`, `cookie:name`, and `param:name`. Operators are `equals`, `contains`, `starts_with`, `ends_with`, `regex`, `in`, `greater_than`, `less_than`, and `exists`. New rules always start in `detect` or `off`.

A rule can also behave differently on some paths:

```yaml
endpoints:
  - path: /admin/articles/*
    methods: [POST]
    rules: { xss-001: detect }
```

In the panel, all of this is under **Protection**:

| Page | What it is for |
|---|---|
| **Rules** | What is looked for. Each rule blocks, only records, or is off. **Add rule** has examples to start from, and **Close a known hole** makes a virtual patch |
| **API protection** | For an application that is only an API: a list of what it is used for, so that everything else stands out. See [section 11](#11-api-protection-crs-and-feeds) |
| **Ready to block?** | Which rules that only record can start to block, and which may have found real visitors |
| **Try a change** | Who would be blocked, tried on recorded requests. This is `replay` |
| **Rule packages** | Fixes for known holes, lists of dangerous IPs, and OWASP CRS |

A flag such as "2 possible mistakes to check" at a rule means that it may have matched real visitors (false positives). Check those before the rule blocks.

## 9. IP, country, and network lists

Denying an address takes effect right away:

```sh
rakitra-waf access add 203.0.113.7 198.51.100.0/24 --reason "scanning" --expires 7d
rakitra-waf access list
rakitra-waf access remove --help
```

Use `--list allow` to let an address through even if it is on a deny list. Rules still inspect it. `--file addresses.csv` imports many values at once.

Country and network (ASN) lists need your own MaxMind-format (`.mmdb`) databases, which are not included because of their license:

```sh
rakitra-waf access geoip country country.mmdb
rakitra-waf access geoip asn asn.mmdb
rakitra-waf access add XX --kind country --app shop --reason "not serving this country"
```

There are two kinds of country lists, for all applications or for one:

| You want | In the panel (**Protection**, **IPs and countries**, **Countries**, **Add countries**) | Command |
|---|---|---|
| Everyone gets in, except some countries | Block these countries | `access add XX YY --kind country --reason "..."` |
| Only some countries get in | Let in only these countries | `access add ID --kind country --list only --reason "..."` |

Visitors whose country is unknown get in with the first kind, and are refused with the second. An IP on the allow list always gets in, which is useful for a payment service or monitoring abroad. An entry never ends without `--expires`; in the panel, choose **Never**.

To see the attacks from a country first, select it on the map of the home page, or use the **Country** filter under **Activity** (`rakitra-waf events list --country XX`). **Block this country** there shows how many recorded requests it would refuse.

To limit only a part of an application, use a rule:

```yaml
id: admin-country
name: Admin pages only from Indonesia
action: block
apps: [shop]
when:
  all:
    - { field: path, starts_with: /admin }
    - { not: { field: country, in: [ID] } }
```

## 10. Bots, login protection, and access gates

These are set per application, in the panel (the **Limits and logins**, **Bots**, and **Sign-in gate** sections), in the TUI, or in the configuration file. The example configuration shows every option.

| Feature | Setting | What it does |
|---|---|---|
| Rate limit | `rate_limits` | Answers 429 when a visitor sends too many requests |
| Login protection | `login_protection` | Locks an address and username after repeated failed logins |
| Challenge | `challenge` | Makes the browser do a small proof of work, optionally with a CAPTCHA |
| Behavior detection | `behavior` | Reacts to scanning and error spikes |
| Waiting room | `waiting_room` | Queues visitors when too many are active |
| Anti-replay | `anti_replay` | Requires a one-time token on chosen paths |
| Access gate | `gate` | Puts a shared password, OIDC, or LDAP sign-in in front of the application |
| Dynamic protection | `dynamic` | Changes HTML and JavaScript on every visit |

Start with `mode: detect` where the feature has it. To see and release locked logins:

```sh
rakitra-waf app locks shop
rakitra-waf app unlock --help
```

## 11. API protection, CRS, and feeds

**GraphQL, gRPC, WebSocket, and API schemas** go under an application's `api` key:

```yaml
api:
  graphql: { path: /graphql, max_depth: 10, max_complexity: 1000, mode: detect }
  grpc: { descriptor: /etc/rakitra-waf/service.protoset, mode: detect }
  websocket: { max_message_bytes: 65536 }
  schema: { learn: true, mode: detect }
```

**A list of what your API is used for** (the schema) suits an application that is only an API, for example the server behind a mobile app. Rakitra WAF learns which addresses and fields are used, you approve the list, and everything else is recorded or blocked. Do not use it for a website with normal pages: the list counts for the whole application, so a page that is missing from it would be blocked too.

In the panel, open **Protection**, **API protection**:

1. Choose **Start learning**, and let the application be used normally, usually for a few days. Only names and types are remembered, never values. What was learned so far is lost when the service restarts.
2. Choose **Check the list**. Untick what does not belong, then approve it. You can also upload your own OpenAPI file (JSON).
3. Requests that are not on the list are now recorded. When there are no real visitors among them, choose **Start to block**. This only blocks while the application itself is in Protect mode.

After a new version of your application with new addresses, choose **Learn again**. Until you approve the new list, nothing is compared.

With the command line:

```sh
rakitra-waf schema show shop > openapi.json
rakitra-waf schema approve shop --file openapi.json
```

**OWASP CRS and ModSecurity rules** are not bundled. Download them, check them, then add them:

```sh
rakitra-waf rule-set check /etc/rakitra-waf/crs
```

```yaml
rule_sets:
  - { id: crs, path: /etc/rakitra-waf/crs, mode: detect, paranoia: 1, threshold: 5 }
```

**Signed patch packages and threat feeds** are configured under `feeds`. Nothing installs itself:

```sh
rakitra-waf feed check
rakitra-waf feed list
rakitra-waf feed apply ID            # records only; add --block to block
```

## 12. Users, roles, and tokens

| Role | Can do |
|---|---|
| `viewer` | See applications, rules, events, and exceptions |
| `operator` | Also change application modes, judge events, manage exceptions and access lists, run replay and doctor, and read the configuration |
| `admin` | Everything, including rules, configuration, GeoIP databases, accounts, and the audit log |

A viewer or operator can use all applications, or only some that you choose. With only some, they do not see that the others exist: not in lists, events, statistics, or exports. They also cannot open what is about the whole server, such as the configuration and the security check, and they block an IP for one application at a time. An admin always has all applications.

```sh
rakitra-waf user invite alex@example.com --role operator    # prints a one-time token
rakitra-waf user invite sam@example.com --role viewer --app shop --app blog
rakitra-waf user role sam@example.com viewer --app shop     # from now on only this one
rakitra-waf user role sam@example.com viewer --all-apps
rakitra-waf init --token TOKEN                              # the invited person finishes here
rakitra-waf user list
rakitra-waf user reset --help                               # lost password or MFA device
rakitra-waf token add ci --scope events:read --expires 90d
rakitra-waf audit --since 7d
```

The invited person can also enter the token in the web panel, at `/setup`. A change of access works right away, also for someone who is signed in. If you rename an application, choose it again for the people who may only use some.

In the panel, people are managed under **Settings, Users**, programs under **API tokens**, and **Audit log** says who did what.

The CLI on the server itself connects through a Unix socket that only its owner and root can open, and has full rights. That is how an administrator who lost their MFA device gets back in.

### Language, time, and room on the screen

Under **Settings, Language and time** each person chooses, for their own browser:

- **Language of the panel:** English, Indonesian, Chinese, Russian, or Hindi. English is the default.
- **Language of reports:** the same as the panel until you choose another one, because other people may read them.
- **Time zone:** the one of your computer, or another one from the list.

The command line, the TUI, the log, and this guide are always in English. So are the answers of the AI Advisor, and some technical messages of the server. The AI chat answers in the language of your question.

The server keeps every time in UTC. The panel, the command line, the TUI, and reports show your own time. The command line and the TUI use the time zone of the computer they run on. That can be the one of the server, for example with SSH or in a container. Then choose yours:

```sh
rakitra-waf --time-zone Asia/Jakarta events list
export RAKITRA_WAF_TIME_ZONE=Asia/Jakarta      # for every command, and for the TUI
```

JSON output, exports, the API, and the log keep UTC. A rule or exception with a last day ends when that day ends in UTC.

The button at the top left makes the menu narrow, so that only its icons are left. The version of Rakitra WAF is at the bottom of the menu.

## 13. Terminal interface and remote access

```sh
rakitra-waf tui
```

The menu, the names, and the texts are the same as in the web panel.

Keys: `1` to `6` open Home, Applications, Activity, Protection, Server, and Settings. `Tab` goes to the next page of a menu, `:` goes to a page by its name (for example `:backup`), `?` shows help, and `q` quits. The last line shows the most important keys of the page. The terminal needs at least 80x24. `NO_COLOR=1` turns colors off. Every change is shown before it is applied, and changes that weaken protection ask you to type the object's name.

### Remote access

Closed until you open it in the configuration and restart the service. It always uses TLS:

```yaml
admin:
  remote:
    listen: 0.0.0.0:9443
    names: [waf.example.com]      # the domain or IP you will use to reach it
    allow: [203.0.113.0/24]       # only these addresses can connect
```

Set `allow` to your office or VPN addresses. Without it, anyone can try to sign in, and can delay your account on purpose by entering wrong passwords.

Without `certificate` and `key` the server makes its own certificate. Browsers will warn about it. `rakitra-waf doctor` on the server shows the correct fingerprint.

```sh
rakitra-waf login https://waf.example.com:9443
export RAKITRA_WAF_SERVER=https://waf.example.com:9443
rakitra-waf events list --since 24h
rakitra-waf logout https://waf.example.com:9443
```

For scripts, put a token in `RAKITRA_WAF_TOKEN`, and set `RAKITRA_WAF_FINGERPRINT` if the certificate was made by the server.

## 14. Metrics, notifications, and SIEM

All of these are off until you turn them on. In the panel they are **Server, Monitoring** and **Settings, Notifications**.

```sh
rakitra-waf metrics set                                    # http://127.0.0.1:9100/metrics
rakitra-waf notification telegram --chat -100123 --token-file token.txt
rakitra-waf notification discord --url-file webhook.txt
rakitra-waf notification webhook --url-file webhook.txt
rakitra-waf notification when --every-block true --pause 30
rakitra-waf notification test telegram
rakitra-waf syslog set siem.example.com:6514 --format cef
rakitra-waf syslog status
```

Secrets are read from a file, or from standard input with `-`, so they do not show up in the process list. "Every block" notifications and syslog contain visitor IP addresses. Reaching metrics from another computer needs `--listen` and `--token new`, and the traffic is not encrypted.

## 15. Data retention and export

In the panel: **Settings, Data and privacy**.

```sh
rakitra-waf data status
rakitra-waf data set --event-days 14 --sample 5 --mask national_id,tax_id
rakitra-waf events export --since 7d --output events.jsonl
rakitra-waf audit --export audit.jsonl
```

Passwords, tokens, and cookies are masked before anything is stored. `--mask` adds your own field names. Lowering retention or the disk limit deletes data permanently, so the amount is shown first and needs approval. Exports contain visitor IP addresses.

## 16. Backup and restore

In the panel: **Server, Backup**. Choose a passphrase there first.

```sh
rakitra-waf backup settings --passphrase --schedule daily --keep 7
rakitra-waf backup create
rakitra-waf backup status
rakitra-waf backup download NAME --output backup.rkbak
rakitra-waf backup restore NAME          # applied after: sudo systemctl restart rakitra-waf
```

On a new server, or when the panel will not open, stop the service and run:

```sh
rakitra-waf restore backup.rkbak --check       # check only
sudo rakitra-waf restore backup.rkbak --config /etc/rakitra-waf/rakitra-waf.yaml
```

> Without the passphrase nobody can open a backup. Keep the passphrase and a copy of the backup somewhere other than this server.

Certificates and other files outside the data folder are included, but are only written back by `restore --external`, and only if they do not exist yet.

## 17. Updates

```sh
rakitra-waf update status
rakitra-waf update check && rakitra-waf update download   # needs update.url in the configuration
rakitra-waf update upload rakitra-waf-VERSION.rkpkg       # servers without internet
sudo systemctl restart rakitra-waf                        # installs it
sudo /usr/bin/rakitra-waf.previous update rollback        # go back to the previous version
```

Only newer packages signed with the release key are installed. There is no official release source yet, and a program built without a release key installs nothing. See [Releasing](RELEASING.md) to make your own.

## 18. Several servers

One controller holds the configuration, and the nodes run it. Events go to PostgreSQL and shared rate limits to Redis.

```sh
# On the controller
rakitra-waf cluster init --host waf-controller.internal
rakitra-waf cluster add-node web1
```

Copy each node's certificate files to the node, then set the `cluster`, `storage.postgres_file`, and `shared_limits` sections as shown at the end of the [example configuration](../examples/rakitra-waf.yaml).

```sh
rakitra-waf cluster status
```

In the panel, **Server, Servers** shows which servers are up to date.

Nodes keep serving with the last configuration when the controller or database is down. PostgreSQL is not included in the built-in backup, so back it up with `pg_dump`. Redis connections do not use TLS, so keep them on a private network.

## 19. Plugins and eBPF

- **WebAssembly plugins** add your own checks with memory and instruction limits. Set them under `plugins`; see [examples/plugins](../examples/plugins/). The shipped systemd unit sets `MemoryDenyWriteExecute=true`, which plugins cannot run under, so change it if you use them.
- **eBPF** adds TCP counters to the metrics on Linux. See [ebpf/README.md](../ebpf/README.md).

## 20. Troubleshooting

`rakitra-waf doctor`, or **Server, Security check** in the panel, looks for ways around the protection and says what to do.

| Problem | What to do |
|---|---|
| The service does not start | `sudo rakitra-waf config check`, then `journalctl -u rakitra-waf`. Check that nothing else uses port 80 or 443 |
| `permission denied` on the admin socket | Run the command with `sudo` |
| Visitors get 421 | The domain they use is not in the application's `domains` |
| Visitors get 502 | The upstream is down. Run `rakitra-waf app probe ADDRESS` and `rakitra-waf app list` |
| Visitors get 503 | The inspection engine failed, or the memory limit for request bodies is full. Check the service log |
| Visitors get 413, 414, or 431 | The request is over a size limit. Raise it under `limits` |
| A real request is blocked | `rakitra-waf events show ID`, then add an [exception](#7-events-and-false-positives) |
| Every visitor has the same IP | Set `client_ip.trusted_proxies` |
| You cannot sign in | Wait for the delay to pass, or on the server run `rakitra-waf user reset` |

For the design and the known limits, see [Architecture](ARCHITECTURE.md#known-limits). To report a security problem, see [SECURITY.md](../SECURITY.md).
