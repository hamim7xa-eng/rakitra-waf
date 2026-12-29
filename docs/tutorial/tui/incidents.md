# Incidents in the TUI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [TUI tutorial](README.md)

An incident puts the events of one visitor together, so that you see how far an attack went. Press `3`, then Tab. The same topic for the [CLI](../cli/incidents.md) and the [web panel](../web/incidents.md).

## The list

```text
─ Activity ─────────────────────────────────────────────────────────────────────────────────────────────────────────
  Events  [Incidents]  Blocked by mistake?   Exceptions   Statistics   AI chat
 Events of one visitor that belong together, so that you see how far an attack went.

   SEVERITY   LAST        IP              FROM STAGES                                            EVENTS NOT BLOCKED
 > ▲ High     30/12 00:49 203.0.113.77    -    Trying to sign in                                 12     1
   ▲ High     30/12 00:48 127.0.0.1       ID   Attacking                                         8      7
   ▲ High     30/12 00:40 203.0.113.9     -    Attacking › Planting a program                    8      1
   ▲ High     30/12 00:40 192.0.2.24      -    Attacking                                         1      1
   ▲ High     30/12 00:40 192.0.2.23      -    Attacking                                         1      1
   ▲ High     30/12 00:40 192.0.2.22      -    Attacking                                         1      1
   ▲ High     30/12 00:40 192.0.2.21      -    Attacking                                         1      1

 [Enter] open  [f] filter  [/] search  [Tab] switch tab  [?] help
```

| Column | Meaning |
|---|---|
| SEVERITY | `✕ Critical`, `▲ High`, `⚠ Medium`, or `○ Low` |
| LAST | When the last event came in |
| IP | Address of the visitor |
| FROM | The country, in two letters |
| STAGES | How far the attack went |
| EVENTS | Number of events |
| NOT BLOCKED | How many of them reached your application. Look at these first |

The five stages, from early to late, are explained in [Concepts](../../concepts.md) and in the [CLI page](../cli/incidents.md).

| Key | What it does |
|---|---|
| Enter | [Opens the incident](#open-an-incident) |
| `f` | Filters the list |
| `/` | Searches the list |

The filter has three fields: Severity, IP, and From the last. At first you see the last 7 days.

```text
┌ Filter incidents ────────────────────────────────────────────────────────┐
│ > Severity       < All >                                                 │
│   IP                                                                     │
│   From the last  < 7 days >                                              │
│                                                                          │
│                                                                          │
└──────────────────────────────────────────────────────────────────────────┘
[↑↓] move between fields  [←→] change choice  [Enter] next  [Esc] cancel
```

## Open an incident

```text
─ Activity › INC-F8DF-C00C-F21D ────────────────────────────────────────────────────────────────────────
 ▲ High
 Visitor       203.0.113.9
 Application   shop
 Time          2026-12-30 00:40 +07:00 to 2026-12-30 00:40 +07:00
 Stages        Attacking › Planting a program
 Total         8 events, 1 not blocked

   TIME        STAGE              WHAT WAS FOUND                FIRST REQUEST                 ACTION
 > 30/12 00:40 Attacking          Path traversal                GET /download                 ⚑ Flagged
   30/12 00:40 Attacking          Path traversal ×2             GET /.env                     ⊘ Blocked
   30/12 00:40 Attacking          SQL injection ×2              GET /search                   ⊘ Blocked
   30/12 00:40 Attacking          Command injection             GET /ping                     ⊘ Blocked
   30/12 00:40 Attacking          XSS                           GET /search                   ⊘ Blocked
   30/12 00:40 Planting a program Webshell                      POST /upload                  ⊘ Blocked

 [Enter] open event  [r] report  [e] all events  [i] ask the AI chat  [/] search  [?] help
```

The upper part tells who the visitor is, which applications were attacked, from when to when, and how many events were not blocked. The table shows the attack step by step. `×2` means that the same thing happened twice in a row.

| Column | Meaning |
|---|---|
| TIME | When the step began |
| STAGE | What the visitor was doing |
| WHAT WAS FOUND | The kind of attack |
| FIRST REQUEST | The first request of this step |
| ACTION | Blocked or flagged |

| Key | What it does |
|---|---|
| Enter | Opens the first event of the step |
| `e` | Shows all events of this visitor in a list |
| `r` | [Makes a report](#make-a-report) |
| `i` | Starts an [AI chat](ai-advisor-and-chat.md#ai-chat) with the question what happened |
| `/` | Searches the steps |

## Find out if an attack succeeded

1. Press `3`, then Tab. Look for incidents with a number above 0 in NOT BLOCKED.
2. Press Enter. Select a step with `⚑ Flagged` and press Enter.
3. Look at the request and at the tab `What was sent`.
4. Check your application: did it do what the request asked? Its own log helps.
5. Press `b` to block the visitor, with an end such as `7d`.

A visitor who uses many addresses appears as several incidents.

## Make a report

Press `r` on an incident. You can send the report to a colleague, a customer, or your hosting company.

```text
┌ Report ──────────────────────────────────────────────────────────────────┐
│ > Format  < PDF, to send or print >                                      │
│   File    incident-report-INC-F8DF-C00C-F21D                             │
│                                                                          │
│                                                                          │
└──────────────────────────────────────────────────────────────────────────┘
[↑↓] move between fields  [←→] change choice  [Enter] next  [Esc] cancel
```

| Field | Meaning |
|---|---|
| Format | PDF, to send or print. HTML, for a browser. Markdown, to edit |
| File | A new file on this computer. The ending, such as `.pdf`, is added |

The report contains IP addresses and pages of your website. Read it before you send it to someone else. Reports from the TUI are in English. The [web panel](../web/incidents.md) can write them in other languages.

---

Previous: [Events in the TUI](events.md) · Next: [False positives and exceptions in the TUI](false-positives-and-exceptions.md)
