# Concepts

[Rakitra WAF documentation](README.md)

## How a request travels

Rakitra WAF is a reverse proxy. Visitors connect to it, and it connects to your application.

```mermaid
flowchart LR
    V[Visitor] --> W[Rakitra WAF<br>ports 80 and 443]
    W -->|passed on| A[Your application<br>127.0.0.1:3000]
    W -->|refused| B[Block page with an ID]
```

For every request, it does this:

1. It finds the application by the domain that the visitor asked for. An unknown domain gets status `421`.
2. It checks whether the address, country, or network of the visitor is on a [deny or allow list](#deny-and-allow-lists).
3. It takes the request apart: path, parameters, headers, cookies, and body. Encoded values are decoded first, because attackers hide attacks that way.
4. Every rule looks at the parts. A rule that matches adds points to the score.
5. It passes the request on, passes it on and records it, or refuses it.

## Applications

An application is one website or API. It has a name, one or more domains, and one or more upstreams. All other settings have a default. One server can protect many applications.

## Upstreams

An upstream is an address where your application really runs, such as `127.0.0.1:3000`. With several upstreams, requests are divided between them, and one that does not answer is skipped.

## Modes

The mode says what happens to an attack. An application has a mode, and each rule has its own mode too.

| Mode | Name in the panel | What happens |
|---|---|---|
| `detect` | Watch | Attacks are recorded and still reach your application |
| `block` | Protect | Attacks are refused |
| `off` | Off | Nothing is inspected. An application can only be off for a limited time |

A request is only blocked when both the application and the rule are in `block`. A new application and a new rule start in `detect`.

## Rules and detectors

A rule describes what to look for. There are two kinds:

- A detector is built in and recognizes one kind of attack, such as SQL injection.
- Your own rule compares a part of the request with something you choose, such as "the path starts with `/admin`".

[Rules](configuration/rules.md) lists all detectors and fields.

## Score and threshold

A single sign is often not enough to be sure. That is why each rule that matches adds points, 5 by default. The request is blocked when the total reaches the threshold of the application, also 5 by default.

An example with a threshold of 5:

| What matched | Points | Result |
|---|---|---|
| Nothing | 0 | Passed on |
| One rule with a score of 3 | 3 | Passed on and recorded |
| One rule with a score of 5 | 5 | Blocked |
| Two rules with a score of 3 each | 6 | Blocked |

A higher threshold blocks less. A rule can also have the action `block`, which refuses at once, or `allow`, which skips the rules after it.

## Events and block IDs

An event is a request that matched a rule. There are two kinds. A blocked event was refused. A flagged event was recorded and passed on.

Each event has an ID such as `RKT-6821-082E`. A visitor sees it on the block page. When a customer calls, ask for the ID and look it up to see the reason.

## Recordings

Every blocked or flagged request is recorded, and also a share of the normal requests, 10% by default. Passwords, tokens, and cookies are masked before anything is written to disk. Recordings make it possible to see what was sent, and to replay.

## Incidents

An incident puts the events of one visitor together, so you see an attack as one story. It has up to five stages: looking around, trying to sign in, attacking, planting a program, and leaking data. An incident ends after 30 quiet minutes, or after 24 hours. It never blocks anything by itself.

## False positives

A false positive is a normal request that a rule mistook for an attack, for example an article that explains SQL. The panel calls it "Blocked by mistake?". When several visitors who do nothing else suspicious match the same rule in the same place, Rakitra WAF puts them on a list for you to check.

## Exceptions

An exception lets such a request through. It is narrow: it skips one rule for one value on one path of one application. Attacks in other values are still found. It needs a reason and an end date, so it cannot be forgotten.

## Deny and allow lists

You can refuse visitors by IP address, network, country, or network number (ASN). The allow list wins over every deny list, but rules still inspect the requests of allowed visitors.

## Replay

Replay takes recorded requests and runs them through other settings. It shows who would be blocked and who would no longer be blocked. Nothing is sent to your application.

## Readiness

Readiness looks at each rule in detect mode and says whether it can start to block. A rule is ready after 7 days and 1,000 requests without a likely false positive.

## Changes that weaken protection

Some changes make protection weaker, such as a higher threshold or an application that goes from `block` to `detect`. Every interface shows this before the change is made and asks you to agree. A script has to say so with an extra option.

## Configuration file and history

All settings are in one file, `/etc/rakitra-waf/rakitra-waf.yaml`. A change in the panel, TUI, or CLI is written to this file, and your comments in it stay. Every change also becomes a version that you can compare and go back to.

Three things are kept in the database instead of the file: exceptions, addresses that you add to the deny and allow lists, and user accounts.

## Roles

| Role | Can do |
|---|---|
| Viewer | See applications, rules, events, and exceptions |
| Operator | Also change modes, judge events, and manage exceptions and lists |
| Admin | Everything, including settings, users, and the audit log |

A viewer or operator can be limited to some applications. They then do not see that the others exist. An API token has exactly the permissions that you give it.

## Audit log

The audit log says who changed what, when, from which address, and through which interface. Entries cannot be edited, and they are kept for at least 30 days.

---

Previous: [Background](background.md) · Next: [Installation](installation/README.md)
