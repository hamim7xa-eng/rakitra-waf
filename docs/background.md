# Background

[Rakitra WAF documentation](README.md)

## What a web application firewall does

A normal firewall decides who may connect to which port. It lets every visitor reach port 443, because that is where your website is. It cannot see that one of those visitors sends `' OR 1=1 --` in the search box to read your database.

A web application firewall (WAF) reads the content of each request. It recognizes attacks such as SQL injection and cross-site scripting, and refuses them before they reach your application. Your application does not have to change.

## The problems this project wants to solve

Many people who install a WAF never let it block. They have good reasons.

| Problem | What Rakitra WAF does about it |
|---|---|
| A WAF can block real customers by mistake, so people leave it in a mode that only records. | New applications only record at first. You can [replay](tutorial/cli/replay-and-readiness.md) recorded requests to see who would be blocked, and [readiness](tutorial/cli/replay-and-readiness.md#readiness) tells you which rules look safe. When something goes wrong, you go back with one command. |
| When a request is blocked, nobody knows why. | Every blocked request has an ID. The ID shows the rule, the place in the request, and the text that matched. |
| A mistake in a rule is fixed by turning the whole rule off, which opens a hole. | An [exception](concepts.md#exceptions) skips one value on one path, and it ends by itself. |
| A WAF is installed, but attackers can go around it, for example because the application is also reachable on another port. | The [security check](tutorial/cli/security-check-and-cluster.md#doctor) looks for such ways and says how to close them. |
| Writing rules takes special knowledge. | Built-in detectors work without tuning, [profiles](tutorial/cli/applications.md#profiles) add rules for what your application is built with, and forms help you write your own rules. |
| Useful functions cost extra in other products. | All functions are in this one open source program. |

These problems come from our own experience and assumptions. They still have to be confirmed by people who use it.

## Who it is for

- Developers who run a website or API on their own server and are not security experts.
- System administrators who want the configuration in a file, an API, and a way back.
- Security analysts who write their own rules and need an audit log.

It was made with small teams in mind.

## What it does not do

- It does not stop attacks that fill your whole internet connection (volumetric DDoS). Your hosting provider or a content delivery network (CDN) has to do that.
- It does not repair your application. It gives you time to repair it.
- It is not a hosted service. You install and run it yourself.
- It is not a CDN and does not cache your pages.
- It only understands HTTP and HTTPS. It cannot protect a database, email, SSH, or FTP.

No firewall catches everything. Keep your application updated too.

## How well it works today

These are our own measurements with the [example configuration](../examples/rakitra-waf.yaml) in block mode.

| What | Result |
|---|---|
| Attacks caught (BlazeHTTP test set) | 92.25% |
| Normal requests wrongly blocked (same test set) | 0.042% |
| Attacks caught (GoTestWAF) | 82.59% |
| OWASP CRS v4.28.0 rule tests | 4,766 passed, 54 failed |
| Added delay at 1,000 requests per second, p99 | GET 0.34 ms, HTTPS GET 2.47 ms, 10 KB JSON 1.80 ms |
| Memory in that test | at most 55 MB |

p99 means that 99 of 100 requests were faster than this. Delay and memory were measured in a virtual machine with 2 vCPUs and 4 GB of memory. No physical or rented server has been measured yet.

Attacks that still get through most often are email injection, some NoSQL and shell commands, Windows network paths, and XXE in UTF-7. [How this was measured](../xtask/PROGRESS.md#measurements) has the commands to repeat it.

## What is not finished

The project is in pre-alpha. The functions work in tests, but have not been proven on real servers. There are no ready-made downloads yet, so you build the packages yourself. [Progress](../xtask/PROGRESS.md) lists what was tested and what was not, and [Known limits](development/architecture.md#known-limits) lists what does not work or works differently than you may expect.

---

Previous: [Rakitra WAF documentation](README.md) · Next: [Concepts](concepts.md)
