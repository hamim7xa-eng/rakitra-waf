# Security check and cluster in the TUI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [TUI tutorial](README.md)

The security check looks for ways around the protection. The screen Servers shows how several servers work together. Both are under `5` Server. The same topic for the [CLI](../cli/security-check-and-cluster.md) and the [web panel](../web/security-check-and-cluster.md).

## Security check

Press `5`. The check looks at your settings and tries a few connections. It changes nothing.

```text
─ Server ───────────────────────────────────────────────────────────────────────────────────────────────────────────
 [Security check]  Servers   Monitoring   Backup   Updates
 Is there a way around the protection? This check looks at your settings and tries a few connections. It
 changes nothing.

 ⚠ 2 things to improve
 Your applications are protected, but it can be better. Press Enter to see how.

   HOW URGENT      WHAT                                                                         WHERE
 > ⚠ Better to fix The connection is not encrypted                                              2 places
   ⚠ Better to fix Visitors can pretend to have another IP                                      shop
   ℹ Good to know  Attacks are recorded, but not blocked                                        blog
   ✓ Good          No way around the protection was found                                       2 places
   ✓ Good          Visitors cannot fake their IP                                                blog
   ✓ Good          Attacks are blocked                                                          shop
   ✓ Good          Events can be stored                                                         server
   ✓ Good          Opening the panel from elsewhere                                             server

 [Enter] what to do  [a] open application  [i] what first?  [R] check again  [Tab] switch tab  [?] help
```

| Column | Meaning |
|---|---|
| HOW URGENT | `✕ Fix now`, `⚠ Better to fix`, `ℹ Good to know`, or `✓ Good` |
| WHAT | What was checked |
| WHERE | The application, `server`, or the number of places |

| Key | What it does |
|---|---|
| Enter | Explains why it matters and what to do |
| `a` | Opens the application, so that you can change it |
| `i` | Asks the [AI Advisor](ai-advisor-and-chat.md#ask-what-to-do-first) what to do first |
| `R` | Checks again |

Example:

1. Press `5`. Two things can be improved.
2. Press Enter on the first line:

   ```text
   ┌ The connection is not encrypted ─────────────────────────────────────────────────────────────┐
   │ ⚠ Better to fix                                                                              │
   │                                                                                              │
   │ Why it matters                                                                               │
   │ Passwords and cookies can be read on the network, unless a proxy in front handles HTTPS.     │
   │                                                                                              │
   │ What to do                                                                                   │
   │ Turn on HTTPS on the HTTPS tab of the application. A free certificate can be requested for   │
   │ you.                                                                                         │
   │                                                                                              │
   │ What was seen                                                                                │
   │ blog: This application has no tls section                                                    │
   │ shop: This application has no tls section                                                    │
   └──────────────────────────────────────────────────────────────────────────────────────────────┘
   [↑↓] scroll  [Esc] close
   ```

3. Press Esc, and then `a`. The application opens.
4. Go to the tab HTTPS and [turn on HTTPS](applications.md#https).
5. Press `5` and then `R`. The line now says `✓ Good`.

Run the check after every bigger change. It cannot see everything: test from another network whether your application can still be reached directly, without Rakitra WAF.

## Servers

Press `5`, then Tab.

```text
─ Server ───────────────────────────────────────────────────────────────────────────────────────────────────────────
  Security check  [Servers]  Monitoring   Backup   Updates
 Use several servers together: you change settings on one, and all of them protect your visitors.

 ✓ This server works on its own
 Fine for most websites. More servers help when there is too much traffic for one, or when it must go on when one
 stops. See Cluster in the documentation.

 Version       0.1.0-alpha.0
 Applications  2
 Running for   27 min

 [R] refresh  [r] load configuration file again  [Tab] switch tab  [?] help
```

This server works alone. With a [cluster](../../configuration/cluster.md), you change settings on the main server and the others follow.

On the main server you see a list:

| Column | Meaning |
|---|---|
| SERVER | Its name |
| STATUS | `● Up to date`, `◐ Uses older settings`, `○ Not connected yet`, or `✕ Has a problem` |
| LAST SEEN | When it last asked for settings |
| VERSION | The version of the program |
| PROBLEM | What is wrong |

On another server, the first line tells when it last reached the main one. It keeps protecting with its last settings while the main server is away. You cannot change settings there.

| Key | What it does |
|---|---|
| `R` | Asks for the state again |
| `r` | [Loads the configuration file again](configuration-and-history.md#load-the-file-again) |

You set up a cluster with commands and the configuration file. The TUI has no form for it. [Run several servers](../../configuration/cluster.md) has all steps.

---

Previous: [Configuration and history in the TUI](configuration-and-history.md) · Next: [Rule packages and feeds in the TUI](rule-packages-and-feeds.md)
