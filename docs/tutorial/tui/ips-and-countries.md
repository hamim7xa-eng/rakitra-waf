# IPs and countries in the TUI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [TUI tutorial](README.md)

Refuse a visitor, always let in your office, or allow only some countries. Press `4`, then Tab. The same topic for the [CLI](../cli/ips-and-countries.md) and the [web panel](../web/ips-and-countries.md).

## The list

```text
─ Protection ───────────────────────────────────────────────────────────────────────────────────────────────────────
  Rules  [IPs and countries]  API protection   Ready to block?   Try a change   Rule packages
 Who may open your applications, whatever they send. A change works right away.

   WHAT HAPPENS         WHO                                            FOR                     ENDS        USED
 > ⊘ Blocked            203.0.113.51                                   all                     never              0
   ⊘ Blocked            203.0.113.50                                   all                     never              0
   ✓ Always let in      192.0.2.10                                     shop                    never              0

 By alex (uid 1000)       on 2026-12-30 00:40 +07:00. Imported
 Location database for countries: Tst-Country-ASN, from 2026-09-21 21:13 +07:00

 [n] add  [d] remove  [g] location database  [/] search  [Tab] switch tab  [?] help
```

| Column | Meaning |
|---|---|
| WHAT HAPPENS | `⊘ Blocked`, `✓ Always let in`, or `◉ Only these get in` |
| WHO | An IP address, a range, a country, or a network |
| FOR | The application, or `all` |
| ENDS | When it ends by itself, or `never`. `settings` means that it is written in the settings of the application |
| USED | How often it was used |

Below the list you see who added the selected line, when, and why. The last lines say which location database is installed.

| Key | What it does |
|---|---|
| `n` | [Adds to the list](#block-an-ip-address) |
| `d` | [Removes a line](#remove-a-line) |
| `g` | [Installs a location database](#install-a-location-database) |
| `/` | Searches the list |

## Block an IP address

1. Press `4`, then Tab, then `n`.

   ```text
   ┌ Add to the lists ────────────────────────────────────────────────────────┐
   │ > What        < IP addresses >                                           │
   │   Which                                                                  │
   │   What to do  < Block >                                                  │
   │   For         < All applications >                                       │
   │   Ends after                                                             │
   │   Reason                                                                 │
   │   CSV file                                                               │
   │                                                                          │
   │                                                                          │
   │                                                                          │
   └──────────────────────────────────────────────────────────────────────────┘
   [↑↓] move between fields  [←→] change choice  [Enter] next  [Esc] cancel
   ```

2. In Which, type `203.0.113.9`.
3. In Ends after, type `7d`. Someone else may get this address later, so an end is a good idea.
4. In Reason, type `Scanning the shop`.
5. Press Enter. You see what is added and what it would have done to recorded requests:

   ```text
   ┌ Add to the lists ────────────────────────────────────────────────────────────────────────────────┐
   │ ⊘ Blocked  203.0.113.9  all applications  until 2026-12-31 01:08 +07:00                          │
   │                                                                                                  │
   │ Effect on the last 7 days of recordings                                                          │
   │   Checked        64 of 64 recordings                                                             │
   │   Now blocked    0                                                                               │
   │   Now allowed    0                                                                               │
   │   Now flagged    0                                                                               │
   │   No longer hit  0                                                                               │
   │   Unchanged      64                                                                              │
   │   access-deny  0 → 8                                                                             │
   │   body-001  1 → 0                                                                                │
   │   rce-001  3 → 1                                                                                 │
   │   shop-secret-files  3 → 1                                                                       │
   │   sqli-001  3 → 1                                                                                │
   │   traversal-001  13 → 9                                                                          │
   │   webshell-001  1 → 0                                                                            │
   │   xss-001  4 → 3                                                                                 │
   │ ⚠ blog is not in Protect mode, so nothing is refused there                                       │
   └──────────────────────────────────────────────────────────────────────────────────────────────────┘
   [↑↓] scroll  [Enter] apply  [Esc] cancel
   ```

6. Press Enter to apply it. It works right away.

A warning such as `blog is not in Protect mode, so nothing is refused there` means that the line does not refuse anyone in that application yet.

| Field | Meaning |
|---|---|
| What | IP addresses, Countries, or Networks (ASN) |
| Which | One or more, separated by commas: `203.0.113.9`, the range `198.51.100.0/24`, `ID` for Indonesia, or `AS64500` for a network |
| What to do | Block, Always let in, or Let in only these countries |
| For | All applications, or one |
| Ends after | Such as `24h` or `7d`. Empty means never |
| Reason | Your team sees it later. Optional |
| CSV file | For many at once. One per line, and a reason in the second column if you want |

Two faster ways:

- On an [event](events.md#open-an-event), press `b`. The form is filled in with the address of that visitor.
- Type `:` and `ip block 203.0.113.9 --expires 7d --reason Scanning the shop`.

## Always let in your office

Press `n`, type the address of your office in Which, and choose `Always let in`. This wins over Block. The rules still look for attacks in these requests, so an infected computer in your office cannot do everything.

## Allow only some countries

Press `n`, choose Countries, type `ID, SG` in Which, choose `Let in only these countries`, and choose the application. Visitors from every other country are refused. This needs a location database.

People who travel or use a VPN are refused too. Do not use this as your only protection.

## Add many at once

Make a file with one address per line, and a reason after a comma if you want:

```text
203.0.113.50,Reported by hosting
203.0.113.51
```

Press `n`, leave Which empty, type the path of the file in CSV file, and press Enter.

## Remove a line

Select it and press `d`, read what changes, and press Enter. A line with `settings` in the column ENDS cannot be removed here. Change it on the tab [Sign-in gate](bots-limits-and-gate.md#settings-on-the-tab-sign-in-gate) of the application.

## Install a location database

Rakitra WAF does not know by itself which country an address belongs to. Download a database in the MMDB format, for example from MaxMind or DB-IP. Then press `g`.

```text
┌ Install a location database ─────────────────────────────────────────────┐
│ > It knows  < Countries >                                                │
│   File                                                                   │
│                                                                          │
│                                                                          │
│                                                                          │
└──────────────────────────────────────────────────────────────────────────┘
[↑↓] move between fields  [←→] change choice  [Enter] next  [Esc] cancel
```

| Field | Meaning |
|---|---|
| It knows | Countries, or Networks (ASN). These are two databases, so repeat this for the second |
| File | The path of the `.mmdb` file on this computer |

The file is copied to the server and used immediately. Addresses move between countries, so install a new one every month or so.

---

Previous: [Rules in the TUI](rules.md) · Next: [Bots, limits, and gate in the TUI](bots-limits-and-gate.md)
