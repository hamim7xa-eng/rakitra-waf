# Rakitra WAF wireframes: web UI and TUI

Version 1.0 · December 27, 2026 · Companion to `BUSINESS-REQUIREMENTS.md`

Contents: [1. Design foundation](#1-design-foundation) · [2. UX principles](#2-ux-principles) · [3. Web UI](#3-web-ui) · [4. Visitor pages](#4-visitor-pages) · [5. TUI](#5-tui) · [6. Feature coverage](#6-feature-coverage)

All numbers, names, and addresses in the wireframes are examples.

---

## 1. Design foundation

### 1.1 Logo

| Use | Rule |
|---|---|
| Light background | Symbol and "WAF" `#A64B00`, "Rakitra" `#1F2024` |
| Dark background | Symbol and "WAF" `#FF9100`, "Rakitra" white |
| App icon and favicon | Dark shield in an orange `#FF9100` square |
| Open sidebar | Full logo |
| Collapsed sidebar, favicon | Shield icon |

Use the original vector files from the design team. Do not redraw the logo in code.

### 1.2 Colors

| Token | Light | Dark | Use |
|---|---|---|---|
| `primary` | `#FF9100` | `#FF9100` | Main action buttons |
| `primary-foreground` | `#1F2024` | `#1F2024` | Text on orange |
| `brand` | `#A64B00` | `#FF9100` | Symbol, links, active menu |
| `background` | `#F6F7FA` | `#15161A` | Canvas |
| `foreground` | `#1F2024` | `#F4F5F8` | Main text |
| `success` | `#176540` | `#86E3AC` | Online, safe |
| `warning` | `#725900` | `#F8D975` | Needs attention, detect mode |
| `danger` | `#9D262D` | `#FFA2A7` | Offline, blocked |
| `info` | `#23579B` | `#A5C9FF` | Information |
| `card` * | `#FFFFFF` | `#1F2024` | Cards and panels |
| `border` * | `#D9DCE3` | `#3A3C43` | Lines |
| `muted-foreground` * | `#565B69` | `#B4B8C4` | Secondary text |

\* Derived tokens that are not in the foundation document. The design team still needs to approve them.

### 1.3 Typography, spacing, radius

| Style | Specification |
|---|---|
| Page title | Inter Semibold 32/40 |
| Section title | Inter Semibold 22/28 |
| Body | Inter Regular 14/20 |
| Button | Inter Semibold 14 |
| IPs, paths, IDs, code | IBM Plex Mono 12/16 |
| Spacing | 4, 8, 12, 16, 20, 24, 32, 40, 48 |
| Radius | 8 controls, 12 cards, 16 panels, 999 badges |

### 1.4 Status badges

| Badge | Color | Meaning |
|---|---|---|
| `● Protect` | success | Block mode is on |
| `◐ Detect` | warning | Recorded, not blocked |
| `○ Disabled` | muted | Not inspected |
| `✕ Offline` | danger | Upstream or node is down |
| `⊘ Blocked` | danger | Request rejected |
| `⚑ Flagged` | warning | Let through, but a rule matched |
| `✓ Allowed` | success | Let through |

---

## 2. UX principles

1. **Plain language first.** "SQL injection attempt blocked", with technical detail below.
2. **One main action per screen**, in orange.
3. **Preview before it takes effect.** A rule change shows what it will do.
4. **Safe by default.** Loosening needs a reason, a scope, and an expiry.
5. **Reversible.** Every change goes into history.
6. **For beginners and experts.** Extra options sit under "Advanced".
7. **Light.** No heavy animation, simple charts, tables paginated on the server.

### 2.1 Shared components

| Component | Behavior |
|---|---|
| Table | Search, filter, sort, server pagination, column picker |
| Right drawer | Details without leaving the list |
| Confirm dialog | Names the object and the effect. Risky actions ask you to type the object's name |
| Toast | Result of an action, with "Undo" when possible |
| Banner | Important states: rollback available, node down, certificate about to expire |

### 2.2 States every screen needs

| State | What is shown |
|---|---|
| Loading | Skeleton shaped like the content |
| Empty | Short explanation and one action button |
| Error | What failed, how to fix it, a "Try again" button |
| No permission | Disabled button with a note about the role it needs |
| Disconnected | Banner "Last data HH:MM", write actions disabled |

### 2.3 Roles

| Role | Rights |
|---|---|
| Viewer | Look |
| Operator | Viewer, plus manage events, exceptions, IP lists, application mode |
| Admin | Everything, including users, tokens, nodes, and the system |

---

## 3. Web UI

### W00. App frame

```
┌──────────────────┬───────────────────────────────────────────────────────┐
│ [Logo] Rakitra   │ [«] [All apps ▾] 🔍 Search / Ctrl+K ◐   🔔3 (SP ▾)   │
├──────────────────┼───────────────────────────────────────────────────────┤
│ ⌂ Home           │                                                       │
│ ✦ AI chat        │                                                       │
│ ▣ Applications   │   Page title                           [Main action]  │
│ ≋ Activity   (4) │   One line description                                │
│ ⛨ Protection     │                                                       │
│ ▤ Server         │   ┌─────────────────────────────────────────────┐     │
│ ⚙ Settings       │   │ Content                                     │     │
│                  │   └─────────────────────────────────────────────┘     │
│                  │                                                       │
│ Version 0.1.0    │                                                       │
└──────────────────┴───────────────────────────────────────────────────────┘
```

| Element | Notes |
|---|---|
| Application picker | Filters every page |
| Activity badge | Number of false positives waiting |
| Bell | Notices: attack spike, node down, certificate, update |
| User menu | Name, role, theme, sign out |
| Collapse | Only the icons of the menu are left. The browser remembers it |
| Version | At the bottom of the menu |

Submenus: **Activity** (Events, False positives, Exceptions, Statistics). **Protection** (Rules, IPs and countries, API protection, Ready to block?, Try a change, Rule packages). **Server** (Security check, Servers, Monitoring, Backup, Updates). **Settings** (My account, Language and time, Users, API tokens, Notifications, Data and privacy, Configuration, Audit log). On phones the sidebar becomes a slide-out menu.

### W01. First setup
Features: SC-01, SC-02, SC-03 · Access: holder of the setup token

```
┌──── 1/2, always dark ──────┬─────────── 1/2 ───────────┐
│ [Logo]                     │  Tell us who you are      │
│ Your firewall is ready.    │  Name       [__________]  │
│ Now make it yours.         │  Email      [__________]  │
│ ✓ Setup token              │  Password   [________ 👁] │
│ ② Your details             │  Repeat     [________ 👁] │
│ ③ Authenticator app        │  ✓ 12 characters or more  │
│ ④ Recovery codes           │  [      Continue →      ] │
│ Keep your phone nearby     │           Back            │
└────────────────────────────┴───────────────────────────┘
```

Same layout as W02. Below 1024 px the steps become a "Step 2 of 4" line with a bar in the dark header.

| Step | Shows |
|---|---|
| Token | The command that makes a token, with a copy button. People who were invited see their own text |
| Details | Name, email, password, and password rules that are ticked off while typing |
| Authenticator | TOTP QR code, manual key, 6-digit code field. On phones also a link that opens the app |
| Recovery codes | One-time codes, copy and download buttons, "I have saved them" checkbox. The browser warns before leaving without saving |

Rule: there is no default account. The setup token expires once used.

### W02. Sign in
Features: SC-02 · Access: public (panel)

```
┌──── 1/2, always dark ──────┬─────────── 1/2 ───────────┐      ┌── One more step ───┐
│ [Logo]                     │  Welcome back             │      │ 6-digit code       │
│ Good traffic in.           │  Work email [✉ ________]  │  →   │ [______]           │
│ Attacks out.               │  Password   [🔒 ______ 👁] │      │ [Verify →]         │
│ (request) →  ⛨  → ✓ (app)  │  [       Sign in →      ] │      │ Use a recovery code│
│ Three short benefits       │  Invited?     Set up      │      └────────────────────┘
└────────────────────────────┴───────────────────────────┘
```

Below 1024 px the left panel is gone: a dark header sits above a sheet with the form. The illustration shows example requests moving to the shield: visitors pass to the application, attacks stop, show their name, and fade. It always starts by itself and has a Pause button that is remembered. It animates only `transform` and `opacity`, without timers. When the system asks for reduced motion, the glow and the entrance effects are off, but the requests still move. The headline is 40/48. On this screen only, secondary text is `#5A6070` / `#A9AFBC` and lines are `#D5D9E2` / `#34363D`.

| Element | Notes |
|---|---|
| Failure message | Generic, does not say whether the email or the password was wrong |
| Lockout | Time left after repeated attempts |
| Expired session | "Your session ended, sign in again", then back to the same page |

### W03. Home
Features: OP-04, OP-11, EZ-09 · Access: Viewer

```
 Home                                      [24 hours|7 days|30 days] [+ Application]
 ┌ ✓ Everything is protected ──── Applications: 3 · Needs attention: 1 · Uptime ──┐
 └────────────────────────────────────────────────────────────────────────────────┘
 ┌ What should I do first? ───────────── See what is sent  [Ask the Advisor] ─────┐
 └────────────────────────────────────────────────────────────────────────────────┘
 ┌ Traffic ───────────────┐ ┌ Protection ────────────┐ ┌ Health ────────────────┐
 │ Requests Visitors IPs  │ │ Blocked Flagged IPs    │ │ 4xx    5xx    Delay    │
 └────────────────────────┘ └────────────────────────┘ └────────────────────────┘
 ┌ Where traffic comes from ────── [Access|Blocked] ┐ ┌ Right now ──────── Live ┐
 │                                                  │ │ 43 requests/s  ▂▅▃▆▄▅   │
 │   World map of dots, one shade per country       │ └─────────────────────────┘
 │                                                  │ ┌ Latest attacks ─────────┐
 │ Indonesia 34%  United States 23%  Singapore 6%   │ │ ⊘ GET /login   China    │
 └──────────────────────────────────────────────────┘ └─────────────────────────┘
 ┌ Requests and blocks (line charts) ───────────────┐ ┌ To do ──────────────────┐
 └──────────────────────────────────────────────────┘ └─────────────────────────┘
 ┌ Top attacks ───────────┐ ┌ Response status ───────┐ ┌ Popular pages ─────────┐
 ┌ Referring sites ───────┐ ┌ Browsers and clients ──┐ ┌ Operating systems ─────┐
 ┌ Applications: name · status · RPS · blocks · upstream ─────────────────────────┐
```

| Block | Contents |
|---|---|
| Overall status | One thin line: health on the left, number of applications and problems on the right |
| What should I do first? | The AI Advisor (W25). Only when it is turned on |
| Number cards | Requests, visitors, unique IPs · blocked, flagged, attacking IPs · 4xx, 5xx, delay added by the WAF (p99). Visitors and unique IPs are estimates |
| Map | Shade by number of requests or blocked requests. Pointing at a country shows its name and number. The five busiest pulse, and a new attack flashes on its country within 3 seconds. Only `transform` and `opacity` move. The list below has the same numbers. Without a country database it says where to install one |
| Right now | Requests in each of the last 60 seconds. Pauses while the page is hidden |
| Latest attacks | The last 6 events |
| Chart | Requests and blocks over time |
| To do | At most 5 tasks by priority, each with a button |
| Top attacks | Category and count. Clicking opens Activity with a filter |
| Other lists | The five most common of each |
| Empty | "No applications yet" and a wizard button |

### W04. Application list
Features: PX-02 · Access: Viewer, changes: Admin

```
 Applications                                              [+ Add application]
 [🔍 Search by name or domain     ]  [All | Protect | Detect | Needs attention]
 ┌ S  shop                ● Protect ┐ ┌ B  blog                 ◐ Detect ┐
 │    shop.example.com              │ │    blog.example.com              │
 │ Requests  Blocked  Servers  Cert │ │ Requests  Blocked  Servers  Cert │
 │ 310/s     1,204    2 of 2   64 d │ │ 12/s      0        1 of 1   64 d │
 └──────────────────────────────────┘ └──────────────────────────────────┘
```

A card names each server that does not respond. "Needs attention" shows applications that are off, miss a server, or have a certificate problem. Without applications, the page explains what can be protected and how to start.

### W05. Add application wizard
Features: EZ-08, PX-01, PX-03, PX-05 · Access: Admin

```
 ━━━━━━━━━━ ────────── ────────── ────────── ──────────
 1. Address  2. Built with 3. HTTPS  4. Protection  5. Go live
 Where is your application?                      ┌ How it will work ──┐
 ┌────────────────────────────────────────────┐  │ ◯ Visitor          │
 │ Domain                 [shop.example.com ×]│  │ │ https://shop...  │
 │ Address of application [127.0.0.1:3000] [Test] ✓ 12 ms │ ● Rakitra WAF      │
 │ Name in this panel     [shop]              │  │ │ Blocks attacks   │
 └────────────────────────────────────────────┘  │ ◯ Your application │
 (•) No, directly   ( ) Yes, through a CDN       │   127.0.0.1:3000   │
 [Cancel]                          [Continue]    └────────────────────┘
```

| Step | Choices and information |
|---|---|
| Address | Domains (a pasted address is cleaned), where the application runs with a test, the name (follows the domain), CDN or proxy addresses, and what can and cannot be protected |
| Built with (optional) | Search and often used technologies, or "Not listed, or I do not know" (chosen at first). A suggestion when the test recognized the application, which people accept or ignore. A result that says that protection is full, and which rules are added |
| HTTPS | Let's Encrypt, your own upload, or no HTTPS (with a warning) |
| Protection | "Block attacks now" (recommended) or "Only record at first". The extra rules only record at first |
| Go live | The DNS record to make, DNS check, test request, result |

### W06. Application detail: Overview
Features: EZ-02, EZ-09 · Access: Viewer, mode changes: Operator

```
 S  shop  ● Protect                                       [Duplicate] [Delete]
    shop.example.com ↗
 Overview         ┌ Requests now │ Blocked, 24 h │ Servers online │ Certificate ┐
 Setup            └──────────────┴───────────────┴────────────────┴─────────────┘
  Connection      ┌ Protection mode ────────────────────────────────────────────┐
  HTTPS           │ (•) Protect          ( ) Detect          ( ) Off            │
 Protection       └─────────────────────────────────────────────────────────────┘
  Detection       ┌ Is it working? ─────────────────────────────────[Test now]──┐
  Limits, logins  └─────────────────────────────────────────────────────────────┘
  Bots            ┌ The way of a request ───┐ ┌ Ready to block? ────────────────┐
  API protection  └─────────────────────────┘ └─────────────────────────────────┘
 Visitors         ┌ Latest events ──────────────────────────────────────────────┐
  Sign-in gate    └─────────────────────────────────────────────────────────────┘
  Block page
```

The sections are above the page on smaller screens. Every group of settings starts with a sentence that says what it is for. Durations and sizes are shown in minutes, hours, KB, or MB. Changes stay a draft, also in other sections, until they are reviewed and applied.

| "Ready to block" information | Notes |
|---|---|
| Observation time and sample count | What the recommendation is based on |
| Requests that would be blocked | List of examples, can be opened |
| Confidence | Enough data or not yet |

Changing to "Disabled" asks for a reason and a duration.

### W07. Application: Proxy
Features: PX-01, PX-04, PX-05, PX-06, PX-07, PX-08 · Access: Admin

```
 ┌ Upstreams ──────────────────────────────────────── [+ Upstream] ─┐
 │ Address           Protocol  Weight Role      Health     Latency  │
 │ 10.0.0.11:3000    HTTP/1.1  5      Primary   ✓ healthy  8 ms     │
 │ 10.0.0.12:3000    HTTP/2    5      Primary   ✕ failed 3x  -      │
 └──────────────────────────────────────────────────────────────────┘
 Load balancing  [Round robin ▾]  (weight, least connections, IP hash, backup)
 Health check    Path [/health] Interval [10 s] Timeout [2 s] Failures [3]
 Real client IP  Header [X-Forwarded-For ▾]  Trusted proxies [10.0.0.0/8] +
 WebSocket [●]   gRPC [○]   HTTP/2 [●]
 ▸ Advanced: timeouts, connection sizes, extra headers, upstream TLS checks
                                                        [Discard] [Save]
```

Validation: a trusted proxy of `0.0.0.0/0` is rejected, because the client IP could then be faked.

### W08. Application: TLS
Features: PX-03 · Access: Admin

```
 ┌ Active certificate ─────────────────────────────────────────┐
 │ shop.example.com · Let's Encrypt · valid until Mar 12, 2027 │
 │ ● Renew automatically               [Renew now]             │
 └─────────────────────────────────────────────────────────────┘
 Source  (•) Let's Encrypt [HTTP-01 ▾]  ( ) Upload (certificate + key)
 Minimum TLS [1.2 ▾]   HTTP → HTTPS [●]   HSTS [○]
 History: date · event · result
```

Shown: domain, issuer, validity, days left, fingerprint, last ACME error. The private key is never shown.

### W09. Application: Detection
Features: DT-01, DT-02, DT-03, DT-04, DT-06, DT-09, DT-10, DT-11, DT-16, DT-18 · Access: Admin

```
 Level  [Relaxed | ●Balanced | Strict]     Score threshold [5]  ▸ explanation
 ┌ Category ────────────────────────┬ Action ─────┬ 24 hours ┐
 │ SQL injection                    │ [Block ▾]   │ 1,890    │
 │ XSS                              │ [Block ▾]   │ 702      │
 │ RCE / command injection          │ [Block ▾]   │ 12       │
 │ Path traversal                   │ [Block ▾]   │ 311      │
 │ SSRF                             │ [Detect ▾]  │ 4        │
 │ XXE · LDAP · XPath · CRLF        │ [Block ▾]   │ 0        │
 │ Backdoor / webshell              │ [Block ▾]   │ 2        │
 │ OWASP CRS  (paranoia [1 ▾])      │ [Detect ▾]  │ 88       │
 └──────────────────────────────────┴─────────────┴──────────┘
 ▸ Limits: headers, body, parameter count, JSON depth, file count
 ▸ Uploads: allowed types, max size, denied extensions, content check
 ▸ Response: card numbers, API keys, stack traces → [mask | block | record]
 ▸ Decoding: URL, Unicode, layered encoding (max [3])
 ▸ If the engine fails: (•) Reject the request ( ) Let it through (warning)
                                          [Preview effect] [Save]
```

"Preview effect" runs a replay and shows "X requests newly blocked, Y now let through". Loosening a category asks for a reason.

### W10. Application: Limits
Features: AB-01, AB-02 · Access: Operator

```
 ┌ Rate limits ────────────────────────────────────────── [+ Rule] ─┐
 │ Name    Matches      Key     Limit         Action      Hits 24h  │
 │ general /*           IP      300 / minute  Challenge     41      │
 │ api     /api/*       Header  60 / minute   429           12      │
 └──────────────────────────────────────────────────────────────────┘
 ┌ Login protection (brute force) ────────────────────────────────┐
 │ Path [/login]  Method [POST]  Failure is: status [401,403]     │
 │ Max [5] in [10 min] per [IP + username]  Lock [15 min]         │
 │ Locked now: 3   [View] [Unlock]                                │
 └────────────────────────────────────────────────────────────────┘
```

The rule editor shows a simulation: "With this limit, 3 IPs would have been hit in the last 24 hours". Usernames are masked.

### W11. Application: Bot
Features: AB-03, AB-04, AB-05, AB-06, AB-09, AB-10 · Access: Admin

```
 ┌ Challenge ──────────────────┐ ┌ CAPTCHA ────────────────────────┐
 │ [●] Proof of work           │ │ [○] Provider [Turnstile ▾]      │
 │ When [Suspicious ▾]         │ │ Site key [___] Secret [••••]    │
 │ Difficulty [Medium ▾]       │ │ Offline fallback: PoW           │
 │ Valid for [1 hour]          │ │ [Test]                          │
 └─────────────────────────────┘ └─────────────────────────────────┘
 ┌ Behavior detection ─────────┐ ┌ Waiting room ───────────────────┐
 │ [●] 404 scanning            │ │ [○] Max active users [500]      │
 │ [●] Error spikes            │ │ Session length [10 min]         │
 │ Action [Challenge ▾]        │ │ Queued now: 0                   │
 └─────────────────────────────┘ └─────────────────────────────────┘
 ┌ Dynamic protection ─────────┐ ┌ Anti-replay ────────────────────┐
 │ [○] Scramble HTML/JS        │ │ [○] Path [/checkout]            │
 │ Path [/login]  ⚠ test first │ │ One-time token, [5 min]         │
 └─────────────────────────────┘ └─────────────────────────────────┘
 Bot exceptions: verified search engines [●], IPs [+], paths [+]
```

Statistics per feature: challenged, passed, failed. Dynamic protection warns about CPU load and the risk of breaking the frontend.

### W12. Application: Access
Features: AB-07, AB-08 · Access: Admin

```
 Protect   (•) Nothing  ( ) Whole site  ( ) Path [/admin] +
 Method    ( ) Shared password   ( ) OIDC   ( ) LDAP
 ┌ OIDC: Issuer [__] Client ID [__] Secret [••••] Email domain [__] [Test] ┐
 ┌ LDAP: URL [ldaps://] Base DN [__] Bind DN [__] Filter [__]      [Test]  ┐
 Session [8 hours]   Path exceptions [/health] +
 Active sessions: user · IP · started · [End]
```

The "Test" result names the step that failed. A shared password is stored as a hash.

### W13. Application: Block page
Features: OP-08, EZ-05 · Access: Admin

```
 ┌ Settings ──────────────────┐ ┌ Preview [Desktop|Phone] ──────────┐
 │ Title    [______]          │ │        Access denied              │
 │ Message  [______]          │ │  Your request was not processed.  │
 │ Logo     [Upload]          │ │  ID: RKT-7F3A-91C2    [Copy]      │
 │ Contact  [______]          │ │  Contact: admin@example.com       │
 │ Status   [403 ▾]           │ └───────────────────────────────────┘
 │ ▸ Custom HTML / JSON API   │
 └────────────────────────────┘
```

The block ID is always there. Rule details cannot be inserted into the page.

### W14. Activity: Events
Features: OP-06, OP-04, EZ-05 · Access: Viewer

```
 Events                                                          [Export JSON]
 🔍 Block ID, IP address, or rule   [1 hour|24 hours|7 days|30 days] [All|Blocked|Let through]
 [Kind of attack ▾] [Country ▾] [Application ▾] [Clear filters]    Update live ( )
 With a country chosen: Too many attacks from there?        [Block this country]
 ┌──────────────────────────────────────────────────────────────────────────┐
 │ ⊘ SQL injection · Blocked                 Indonesia       5 minutes ago  │
 │   GET /products · shop, in the “id” parameter  203.0.113.9               │
 └──────────────────────────────────────────────────────────────────────────┘
```

Titles are words, and not rule IDs. The whole row opens W15. Live mode waits while the user reads further down.

### W14b. Incidents
Features: EZ-14 · Access: Viewer

```
 Incidents
 [All|Medium and up|High and up] [24 hours|7 days|30 days] [Application ▾]
 ┌──────────────────────────────────────────────────────────────────────────┐
 │ ✕ Critical  Attacking → Planting a program     Indonesia    just now     │
 │             6 requests, 2 not blocked · blog, shop   203.0.113.9         │
 └──────────────────────────────────────────────────────────────────────────┘
```

The most serious come first. Someone with only some applications sees the numbers of those, and not that there is more.

### W15. Event detail (drawer)
Features: EZ-04, EZ-05, SC-04 · Access: Viewer, actions: Operator

```
 SQL injection                                                   [×]
 ⊘ Blocked  5 minutes ago   27 Dec 2026, 02:14:09
 This request was stopped and never reached shop.
 Block ID RKT-7F3A-91C2                                       [Copy]
 Why it was blocked
   Parameter "id" contains a database command.
   1' OR '1'='1                 ← matching part marked
   Rule SQL injection (sqli-001) · Score 8. shop blocks from 5.
 ┌ Was this a real visitor? ──────────────────────────────────┐
 │ [Yes, let it through] [No, an attack]  Not sure, decide later │
 └────────────────────────────────────────────────────────────┘
 Who sent it    [Everything from this IP] [Block IP] [Block country]
 What was sent  method, path, headers, body, without secrets
```

Limits, bots, and lists are settings and not rules, so the question is replaced by a link to that setting.

### W15b. Incident
Features: EZ-14 · Access: Viewer, blocking: Admin

```
 ← All incidents
 Incident INC-7F3A-91C2-04BD
 ✕ Critical  6 requests, 2 not blocked   203.0.113.9 · Indonesia · blog, shop
 [All events] [Block this visitor]
 How far it went
 ┌ 1. Looking ┐ ┌ 2. Trying to ┐ ┌ 3. Attacking ┐ ┌ 4. Planting ┐ ┌ 5. Leaking ┐
 │ around     │ │ sign in      │ │ 5 requests,  │ │ a program   │ │ data       │
 │ Not seen   │ │ Not seen     │ │ 1 not blocked│ │ not blocked │ │ Not seen   │
 └────────────┘ └──────────────┘ └──────────────┘ └─────────────┘ └────────────┘
 Report    [Download PDF] [Download HTML] [Download Markdown]
 Timeline
   15:58:05  Path traversal · 3 times, 3 pages    Attacking   ⊘ Blocked
             GET /a · shop
```

It says "not blocked" and never "succeeded", because a WAF cannot know that. A row opens W15, and W15 links back.

### W16. Blocked by mistake? (false positives)
Features: EZ-06 · Access: Operator

```
 Blocked by mistake?   ① Look at what was sent ② Let it through ③ Or say it is an attack
 4 questions waiting. Nothing changes until you answer.      [All|blog|shop]
 ┌──────────────────────────────────────────────────────────────────────────┐
 │ Looked like XSS, in the “comment” field           42 visitors 57 requests│
 │ POST /comments · blog                                                    │
 │ What a visitor sent              Why it may be a mistake                 │
 │ I had to put <script src=...     41 of 42 IPs never triggered another rule│
 │ Is this a real visitor?   See the whole request [No, an attack] [Yes, let it through]│
 └──────────────────────────────────────────────────────────────────────────┘
```

Groups can come from user reports or from automatic patterns. The system never creates an exception on its own. "No, an attack" can be undone.

### W17. Exceptions
Features: EZ-06, DT-07 · Access: Operator

```
 Let this through
 No longer checks  the “comment” field      (a choice when several values matched)
 For               XSS
 Only on           POST /comments of blog
 Why is this safe? [______________________________]  (required)
 For how long?     [7 days | 30 days | 90 days]
                                                [Cancel] [See the effect]
 Then: 57 of 900 recorded requests would now get through, none marked as an attack
                                                [Back] [Let it through]
```

The list has a card for each exception: what is not checked and where, the reason, who made it, when it ends, and how often it was needed. "Ends soon", "Not used", and "Broad" point out what needs a look. Actions: [More time] [End now]. An exception for "every rule on every path" is rejected.

### W18. Rules
Features: DT-05, DT-06, DT-07, EZ-02 · Access: Viewer, changes: Admin

```
 Rules                                        [Close a known hole] [Add rule]
 [All 17|Block 12|Only record 4|Off 1]  🔍 name, ID, or CVE
 4 rules only record, so what they find still gets through. See which can start
 Your own rules
 ┌──────────────────────────────────────────────────────────────────────────┐
 │ ≡  No links in comments                          28        [Only record ▾]│
 │    Against advertising in comments               matches in 7 days        │
 │    cust-002 · blog · Adds 5 to the score                                  │
 │    ⚑ 1 possible mistake to check                                          │
 └──────────────────────────────────────────────────────────────────────────┘
 Built-in protection
 ┌ ⛁  SQL and NoSQL injection. Stops commands that would read or change ... ┐
```

Every rule says in one sentence what it stops. Possible mistakes (false positives) lead to W16. A change of what a rule does is shown first, and can be tried on recorded requests.

### W19. Rule editor
Features: DT-05, DT-07, EZ-03 · Access: Admin

```
 Start from an example: (Close a page) (Admin pages only from the office) ...
 Which requests?
   When  [Page address ▾] [starts with ▾]   [/admin]          [×]
   and   [IP of the visitor ▾] [is not one of ▾] [203.0.113.0/24] [×]
   [Add a condition]
   In words: when the page address starts with "/admin", and the IP ...
 What does this rule do now?      (•) Block ( ) Only record ( ) Off
 What should happen on a match?   ( ) Add to the score (•) Block right away ( ) Let it through
 Name and place                   name, ID, reason, last day, applications
 Try it on one request            method, address, IP, headers, body  [Try it]
 Edit as [Form | YAML]            [Save, but keep it off] [Start recording]
```

Syntax errors point to the line. New rules only record at first.

### W20. Rule packages: OWASP CRS and ModSecurity
Features: DT-13, DT-16 · Access: Viewer

The last section of W23. Shows each set with its number of rules, strictness, and what it does. Lines that are not supported are listed with the reason. Without a set, it shows what to add to the configuration.

### W21. Try a change (replay)
Features: EZ-03, SC-04 · Access: Operator

```
 1 What do you want to try?
   (•) Block with everything  ( ) Block with one rule  ( ) Use another configuration
 2 On which requests?  [1 hour|24 hours|7 days|30 days]  [All applications ▾]
                                                             [Show the effect]
 ┌ 41 more requests would be blocked ───────────────────────────────────────┐
 │ 41 Would be blocked      0 Would get through      47,959 No difference   │
 │ Newest examples: GET /report · shop: ...            [See the request]    │
 │ ▸ How sure is this?                                                      │
 └──────────────────────────────────────────────────────────────────────────┘
 Nothing changed yet.                                       [Start to block]
```

"How sure is this?" says what the recordings cover. Nothing is sent to the application.

### W21b. Ready to block? (readiness)
Features: EZ-09 · Access: Viewer, changes: Admin

```
 1 Record first   2 Check for mistakes   3 Start to block
 ┌ No links in comments ─────────────────────── ⚑ Check the mistakes first ┐
 │ blog   It may have found real visitors in 1 place. Check now             │
 │ Blocking now could turn away real visitors.                              │
 │                              [See who would be blocked] [Start to block] │
 └──────────────────────────────────────────────────────────────────────────┘
```

States: Safe to start, Check the mistakes first, Still collecting (with progress in days and requests). An application that only records is shown apart, because its rules cannot block whatever they are set to. When the AI Advisor is on, a card that found something also has "A second opinion" (W25).

### W22. IPs and countries
Features: DT-08, DT-12 · Access: Operator

```
 [IP addresses 6|Countries 2|Networks (ASN)]  🔍        [Import CSV] [Add IPs]
 ⚠ Only visitors from Indonesia can open shop. Everyone else is blocked ...
 ┌──────────────────────────────────────────────────────────────────────────┐
 │ ☐ 203.0.113.0/24  ⊘ Blocked                       Ends in 6 days [Remove]│
 │   Scans for backup files                          Blocked 812 requests   │
 │   All applications · SP, 3 Jan                                           │
 └──────────────────────────────────────────────────────────────────────────┘
 Location databases: country and network, with their age     [Replace] [Upload]
```

Adding asks what should happen, for whom, why, and for how long. The effect on recorded requests is shown before it is used, with a warning when the administrator's own IP would be blocked.

### W23. Rule packages: fixes and lists of dangerous IPs
Features: DT-14, DT-15, SC-06 · Access: Viewer, changes: Admin

```
 Fixes for known holes                                [Check for new fixes]
   Example plugin: upload without sign-in  (Block)     [Remove] [Only record]
   Example module: price can be changed                             [Install]
 Lists of dangerous IPs
   botnet  (Only record)            1,232 addresses   Updated 2 minutes ago
```

A package with an invalid signature is refused. A new fix only records at first. What is not used yet shows what to add to the configuration.

### W24. WASM plugins
Features: DT-17 · Access: Admin

```
 [Upload .wasm]
 Name  Version  Hash     Permissions     Max CPU/mem    App       Status
 geo+  1.2.0    9f3a…    headers (read)  2 ms / 16 MB   shop      ● active
 Details: logs, errors, p99 run time, [Turn off] [Delete]
```

Permissions are shown before a plugin is turned on. A plugin that goes over its limits is stopped and logged.

### W25. AI Advisor
Features: EZ-13 · Access: Operator, reading: Viewer, settings: Admin

On an event (W15), on a card in "Blocked by mistake?" (W16), on Home (W03), on "Ready to block?" (W21b), on the security check (W30), and a page under Settings. The screens and all states are in the [plan](AI-ADVISOR.md#6-screens). The TUI has the same in T12 and T10.

### W26. Protection: API protection
Features: EZ-10, EZ-11 · Access: Viewer, changes: Admin

```
 API protection
 The rules stop what looks dangerous. This also stops what is unknown.
 ┌ (i) Do you need this? Only for an application that is only an API ───────┐
 (1) Learn               (2) Check the list          (3) Guard
 ┌ shop ───────────────────────────── ✓ Learn  (2) Check the list  (3) Guard ┐
 │ Found 9 addresses in 1,240 requests                     [Check the list] │
 │ GraphQL, gRPC, and WebSocket: not used                                   │
 │                              Upload an OpenAPI file  Turn off  All settings
 ┌ blog ────────────────────────────────────────────────────────────────────┐
 │ Not used. Fine for a normal website.                    [Start learning] │
 ┌ api ─────────────────────────────── ✓ Learn  ✓ Check the list  (3) Guard ┐
 │ ◐ Only records what is not on the list    [See the list] [Start to block]│
 │ 12 requests did not fit in the last 24 hours. Look at them               │
 └──────────────────────────────────────────────────────────────────────────┘

 Drawer: Addresses of shop
 [✓] GET  /products/{id1}   ▸ 1 field                          420 requests
 [✓] POST /api/cart         ▸ 2 fields                          96 requests
 [ ] GET  /old-page                                      ⚠ only 1 request
                                                      [Approve 2 addresses]
```

Every change is reviewed before it is applied. An approved list only records until someone chooses "Start to block". What is being learned is lost when the service restarts, and the page says so.

### W27. Protocols: GraphQL, gRPC, WebSocket
Features: EZ-12, PX-08, PX-09 · Access: Admin

A section of the application, "API protection", with one switch for each: the list of allowed addresses, GraphQL limits, the methods of gRPC, and WebSocket messages.

### W28. Statistics
Features: OP-11 · Access: Viewer

```
 [1h|24h|7d|30d|custom] [Application ▾]                [● Live] [Download]
 [Requests] [Blocks] [Latency p50/p95/p99] [4xx/5xx errors]
 ┌ Traffic ──────────────────┐ ┌ Attack categories ─────────┐
 ┌ Source countries (table) ─┐ ┌ Top IPs ───────────────────┐
 ┌ Most attacked paths ──────┐ ┌ Rule performance ──────────┐
```

There is no world map, to keep the page light.

### W29. Servers
Features: OP-13, OP-18, OP-19, NF-01 · Access: Operator

```
 Servers   Use several servers together: you change settings on one.
 ┌ ✓ All 2 servers are up to date ─────────────────────────────┐
 │ Settings in use 3f2a…                                       │
 └─────────────────────────────────────────────────────────────┘
 [web1 ● Up to date · 5 seconds ago] [web2 ◐ Uses older settings]
 Add a server: [rakitra-waf cluster add-node web1]        [Copy]
```

A server alone says that this is enough, and shows three steps for adding others. Servers are added with the command line, not here.

### W30. Security check (doctor)
Features: EZ-01 · Access: Operator

```
 ┌ ⚠ 2 things to improve ───────────────────── [Check again] ──┐
 └ Last checked … It only sees what this server can see ───────┘
 [ What should I do first? (W25) ]
 ✕ Fix now 0 · ⚠ Better to fix 2 · ℹ Good to know 1
 ┌ The connection is not encrypted ────────────────────────────┐
 │ What happens · What to do                                   │
 │ shop  …                                       [Open HTTPS]  │
 │ blog  …                                       [Open HTTPS]  │
 └─────────────────────────────────────────────────────────────┘
 ▸ Already fine (4)
```

The same problem in several applications is one card. A button leads to the setting. Nothing changes on its own.

### W31. Monitoring (metrics)
Features: OP-09, OP-14 · Access: Admin

```
 ✓ Ready to be read: http://127.0.0.1:9100/metrics
 Share the numbers [●]
   Where does your monitoring program run?
   (●) On this server   ( ) On another computer (needs a token)
   Port [9100]   Ask for a token [○]
 Connect Prometheus: example for prometheus.yml           [Copy]
```

eBPF counters are part of the numbers, and are switched on in the configuration.

### W32. Users and roles
Features: SC-07, SC-02 · Access: Admin

```
 [Invite someone]
 (BS) Budi · email   Operator ● Can sign in   Signed in yesterday
                     Only shop, blog
                                   Turn off  Reset  [Change access]
 What each role may do: Viewer · Operator · Admin

 Invite, or change access: role · applications [All of them | Only some]
   [✓] shop  [✓] blog  [ ] api
```

A role is chosen from cards that say what it may do. "Only some" needs at least one application, and is not asked for an admin, who always has all. An invitation shows the code and the address to open. Nobody can change their own role, and the last administrator cannot be removed.

### W33. API tokens
Features: OP-05 · Access: Admin

```
 Office report  [Applications (view)] [Events (view)]
   All applications · made by …     Stops working in 89 days  [Withdraw]
 ▸ Tokens that no longer work (1)
 How a program uses it: curl example                      [Copy]

 Create a token: program · applications (all / some)
   Events  [No | View | Change]   … · how long [1 month | 3 months | …]
```

A token for some applications gets nothing of the whole server. The token is shown only once.

### W34. Notifications and log server
Features: OP-10, OP-12 · Access: Admin

```
 Where should messages go?
   Telegram [○]  Discord [○]  Another program [●] → address
     ✓ Works. Last message 5 minutes ago    [Send a test message]
 When do you want a message?
   An attack seems to be going on [●] · An application stops answering [●]
   A certificate needs attention [●] · Every blocked request [○]
   Wait between messages about the same thing [15 minutes]
 Log server (SIEM) [●] address · connection · format · ✓ Connected
```

### W35. Data and privacy
Features: OP-07, SC-04, BR-04 · Access: Admin

```
 How long to keep things: Events [30 days] Recorded requests [7 days] Audit log [365 days]
 Record requests [●]  Share of normal requests [10 %]
 Disk space  78 MB of 1 GB used ███░░░  Limit [1024 MB]
 Hide personal data: always passwords, tokens, cookies · also [national_id ×]
```

Keeping less shows how much is deleted, and asks for agreement.

### W36. Configuration
Features: EZ-07, OP-02 · Access: Operator

```
                                     [Download]  [Edit as text]
 History
 ┃ Raise the login limit  (In use)                [What changed?]
   Added application shop      Go back to this    [What changed?]
 What changed: + and - lines compared with the version before | Whole file
```

Going back makes a new version. If it weakens protection, the effect is shown first.

### W37. Audit log
Features: SC-05 · Access: Admin

```
 What [Everything ▾]  Who [______]  [24 hours | 7 days | 30 days | All]   [Export JSON]
 Today
 (BS) budi@… changed the role of a person: ana@…            14:05
      In the panel, from 192.0.2.1
```

Every line is a sentence. It cannot be changed from any interface.

### W38. Backup and updates
Features: OP-23, SC-06, OP-20 · Access: Admin

```
 Backup   ✓ The newest backup is from yesterday      [Back up now]
   Your backups: date · size · Delete [Restore] [Download]
   Passphrase ✓ set [Change]   Automatic [Every day | Every week | Never] keep [7]
 Updates  You run version 0.1.0                [Check for updates]
   Version 0.2.0 is available · what is new   [Download and prepare]
   Install from a file                             [Choose a file]
```

Without a passphrase, the backup page starts with three steps. Restores and updates start at the next restart of the service, and the page shows the command for it.

### W38. AI chat
Features: EZ-15 · Access: Operator, settings: Admin

A menu of its own, below Home. It fills the window: the conversations and the messages scroll, and the box for the question stays in place. The conversations are on the right and closed at first. A button at the top right opens them, and the browser remembers it. On phones they slide in.

```
┌─────────────────────────────────────────────────────────┬──────────────────┐
│ What did 203.0.113.9 try?   [🔒 Only looks, changes…]   │ [✎ New chat]     │
├─────────────────────────────────────────────────────────┤                  │
│                        ┌──────────────────────────────┐ │ Today            │
│                        │ What did 203.0.113.9 try?    │ │ What did 203...  │
│                        └──────────────────────────────┘ │ just now         │
│ ✦ Looked at 2 things ▾                                  │ Yesterday        │
│   ✓ Incidents of 203.0.113.9  fact 1                    │ Which attacks... │
│   ✓ Incident INC-7F3A-91C2-04BD  fact 2                 │                  │
│   203.0.113.9 tried SQL injection on shop. (1) (2)      │                  │
│   │ ? Suggestion of the AI                              │                  │
│   │ This looks like an automatic scanner. (1)           │                  │
│   Copy   See what was sent   OpenAI, MODEL (not tested) │                  │
│ (Was anything not blocked?) (What can I do about it?)   │                  │
│ ┌─────────────────────────────────────────────────────┐ │                  │
│ │ Ask something else…                                 │ │ Only you can     │
│ │ See what is sent             OpenAI · 49 left  (↑)  │ │ read these.      │
│ └─────────────────────────────────────────────────────┘ │                  │
└─────────────────────────────────────────────────────────┴──────────────────┘
```

- While the model works, each step appears as it happens, and Send becomes Stop. Afterwards the steps fold together. A step opens to what the company received, and (1) opens the step of that fact.
- A new conversation starts with four ideas. Ideas only fill in the question. The person sends it.
- "See what was sent" opens at the side, and "See what is sent" shows it before sending.
- States: off (with a link to the settings for an admin), thinking, no answer (with the reason, and "Ask again"), stopped, full, ended, and locked. A locked conversation can only be deleted.
- IDs of events and incidents that the server put back can be opened. Nothing else in an answer is a link. "Ask about this" on W15b writes a question here.
- On a phone, the conversations are behind a button. Someone who asked for less motion sees none.

---

## 4. Visitor pages

These pages are static, under 30 KB, follow the system theme, and never mention rule details.

```
P01 Blocked (EZ-05, OP-08)       P02 Verification (AB-03, AB-04)
┌───────────────────────┐        ┌───────────────────────┐
│    Access denied      │        │ Checking your browser │
│ ID: RKT-7F3A-91C2     │        │  ████████░░           │
│ [Copy]  Contact admin │        │  [CAPTCHA if needed]  │
└───────────────────────┘        └───────────────────────┘

P03 Queue (AB-06)                P04 App sign-in (AB-07, AB-08)
┌───────────────────────┐        ┌───────────────────────┐
│ You are in the queue  │        │ Protected page        │
│ Position 42 · ~3 min  │        │ [Password] [Sign in]  │
│ Keep this page open   │        │ [Sign in with SSO]    │
└───────────────────────┘        └───────────────────────┘
```

| Page | Other states |
|---|---|
| P02 | Without JavaScript: how to turn it on. On failure: try again |
| P03 | The estimate updates by itself |
| All | A JSON version for API clients |

---

## 5. TUI

### 5.1 Rules

| Topic | Requirement |
|---|---|
| Minimum size | 80x24. Above 120 columns, details show on the right |
| Color | Truecolor following the dark tokens; 256/16 color fallback; `NO_COLOR` |
| Status | Always a symbol and text |
| Logo | The text `RAKITRA WAF`, with "WAF" in orange |
| Confirmation | Risky actions ask you to type the object's name |
| Names and texts | The same as in the web panel |
| First line of a page | Says what the page is for, or gives its answer, e.g. `⚠ 2 things to improve` |
| Long forms | Can be opened in `$EDITOR` as YAML, validated before saving |

Global keys:

| Key | Action |
|---|---|
| `1`..`6` | Home, Applications, Activity, Protection, Server, Settings |
| `↑↓` / `j k` | Move between rows |
| `Enter` | Open |
| `Esc` | Back |
| `Tab` | Switch tab or panel |
| `/` | Search |
| `f` | Filter |
| `:` | Command palette |
| `?` | Help for this screen |
| `q` | Quit |

### T00. Sign in and setup

```
┌ RAKITRA WAF ────────────────────────────┐
│ Server  unix:/run/rakitra-waf/admin.sock│
│ Email    > admin@example.com            │
│ Password > ********                     │
│ MFA      > ______                       │
│ [Enter] sign in   [Ctrl+S] switch server│
└─────────────────────────────────────────┘
```

First setup (`rakitra-waf init`): account, MFA QR code drawn with block characters, backup codes.

### T01. Home

```
 RAKITRA WAF                                          ● Online  sari (admin)
 [1 Home] 2 Applications  3 Activity  4 Protection  5 Server  6 Settings
─ Home ───────────────────────────────────────────────────────────────────────
 ● Everything is protected  310 requests/s
 Requests       Blocked        Flagged        Added delay  From the last
 1,204,310 ▲4%  3,421 ▲12%     210 ▼3%        3.100 ms     24 hours
 Requests  ▄▅▅▆▆▇▇▆▅▅▄▃
 Blocked   ▁▂▂▃▇▅▃▂▂▁▁▂
─ To do ───────────────────────────────  ─ Top attacks ─────────────────────
 > ⚑ Blocked by mistake? 4 to check      SQL injection       1,890 ███████
   ✓ 2 rules can start to block          XSS                   702 ███
 [Enter] open  [i] what first?  [p] period  [s] statistics  [?] help
```

A high terminal also shows the latest attacks, and a wide one where attacks come from.

### T02. Applications

```
   NAME    DOMAIN              PROTECTION  SERVERS     REQ/S  BLOCKED 24H
 > shop    shop.example.com    ● Protect   ● 2 up        310        1,204
   blog    blog.example.com    ◐ Detect    ✕ 0 of 1       12            0
 [Enter] open  [n] add  [m] protection  [t] is it working?  [?] help
```

`n` opens a 5-step wizard with the same questions as W05.

### T03. Application detail

```
 [Overview]  Connection   HTTPS   Detection   Limits and logins   Bots  ›
 > Domains                      shop.example.com
   Application address          10.0.0.5:3000  ● Answers, weight 1
   How to divide the work       < In turns >
 The names visitors use. Requests for any other name are refused.
 [←→] change  [Enter] edit  [n] add address  [t] test  [s] save  [?] help
```

More tabs: API protection, Sign-in gate, Block page. The line below the list explains the selected setting.

### T04. Events

```
 ● Live
   TIME      ACTION     WHAT WAS FOUND   REQUEST         IP            FROM
 > 02:14:09  ⊘ Blocked  SQL injection    GET /products   203.0.113.9   ID
   02:13:51  ⚑ Flagged  Rate limit       POST /login     198.51.100.4  SG
 [Enter] open  [f] filter  [space] pause  [x] export  [/] search  [?] help
```

### T05. Event detail

```
 [Overview]  What was sent   Rules   Same visitor
 ⊘ Blocked with status 403
 Looked like SQL injection, in the "id" parameter
 Sent          1' »OR '1'='1«
 Rule          sqli-001  SQL and NoSQL injection
 Was this a real visitor? Press e to let it through, or a when it was an attack.
 [e] let through  [a] an attack  [b] block IP  [i] AI Advisor  [?] help
```

When a setting blocked the request, such as a list of countries, `e` opens that setting.

### T06. Blocked by mistake? and exceptions

```
   LOOKED LIKE     IN                 REQUEST          VISITORS  TIMES
 > XSS             the "note" field   POST /checkout         31     38
 Is this a real visitor? e: Yes, let it through. a: No, an attack.
 [e] yes, let it through  [a] no, an attack  [i] AI Advisor  [?] help
```

Exceptions is the next tab: what each one lets through, on which page, until when, and how often it was used.

### T07. Protection

```
 [Rules]  IPs and countries   API protection   Ready to block?  ›
   RULE                       WHEN IT MATCHES  FOUND 7D  ID
 > SQL and NoSQL injection    ● Block             1,204  sqli-001
   Secret and backup files    ◐ Only record          12  secret-files
 [Enter] open  [n] new  [i] import  [m] block or record  [d] delete
```

| Tab | Purpose |
|---|---|
| Rules | What is looked for, and whether a match is blocked or only recorded |
| IPs and countries | Who is blocked, always let in, or the only one to get in; location database |
| API protection | See T08 |
| Ready to block? | Which recording rules can start to block. `i` asks the AI Advisor (T12) |
| Try a change | Try a change on recorded requests |
| Rule packages | Fixes for known holes, and lists of dangerous IPs |

### T08. API protection

```
   APPLICATION   WHAT IS NOT ON THE LIST
 > shop          ◐ Learning: 9 addresses in 2,832 requests
   api           ◐ Is only recorded
 [Enter] check the list  [d] turn off  [o] use an OpenAPI file  [?] help
```

`Enter` opens the learned addresses as a list to tick. Nothing counts until the list is approved.

### T09. Server

```
 [Security check]  Servers   Monitoring   Backup   Updates
 ⚠ 2 things to improve
   HOW URGENT       WHAT                                  WHERE
 > ⚠ Better to fix  The connection is not encrypted       3 places
   ✓ Good           Attacks are blocked                   3 places
 [Enter] what to do  [i] what first?  [a] open application  [R] check again  [?] help
```

### T10. Settings

| Tab | Purpose |
|---|---|
| Users | Invite, change access (role and applications), reset sign-in, turn off |
| API tokens | Create (shown once), withdraw |
| Notifications | Telegram, Discord, another program, log server; send a test |
| AI Advisor | Which company is asked, what it does with data, limits; test, turn off |
| Data and privacy | How long data is kept, and what is hidden |
| Configuration | What changed, go back to a version, edit as text |
| Audit log | Search, export |

### T11. Statistics

A tab of Activity.

```
 < 24 hours >  < all applications >
 Requests  ▂▃▅▇▆▅    Blocked  ▁▁▂▇▃▁    Added delay p50 0.9, p95 2.0, p99 3.1 ms
 [Kinds of attacks]  Countries   Attackers   Pages   Rules
 [←→] show  [p] period  [d] dates  [a] application  [l] live  [?] help
```

### T12. AI Advisor

Opened with `i` on an event, a group in "Blocked by mistake?", Home, or the security check. On the last two it answers "What should I do first?", and `1` to `5` open a task. On "Ready to block?" it answers "Can this rule start to block?", with `b` to start, `m` for the possible mistakes, and `t` to try it. Nothing is sent before `i` is pressed there.

```
 ✓ Probably a real visitor
 Many customers write the word "select" in this comment field.

 Why
 · 31 visitors sent something similar in 6 days  fact 2

 What to do
 1. Let this value through on this page  [e] open the form
    They write ordinary sentences.
    ⚠ This makes protection weaker for the "note" field of /checkout

 Written by a language model. It can be wrong. OpenAI, MODEL (not tested), asked by Ana.
 Did this help? y: yes, n: no.
 [i] ask again  [s] see what was sent  [e] let through  [?] help
```

While it waits, `x` stops the question. Keys for steps only work when the answer names that step.

### T13. Incidents

```
   SEVERITY    LAST         IP           FROM  STAGES                  EVENTS  NOT BLOCKED
 > ✕ Critical  27 Dec 02:14 203.0.113.9  ID    Attacking › Planting a…      6            2
 [Enter] open  [f] filter  [/] search  [?] help
```

An incident shows its stages and timeline. `Enter` opens an event, `e` lists all of them, and `r` writes a report to a new file. On an event, `n` opens its incident.

### T14. AI chat

```
 > What did 203.0.113.9 try?
 Looked at: Incidents · Incident INC-7F3A-91C2-04BD
 203.0.113.9 tried SQL injection on shop.  fact 1
 Suggestion of the AI: This looks like an automatic scanner.
 [i] write  [s] what was sent  [?] help
```

Under Activity is the list of conversations: `n` starts one, `Enter` opens one, and `d` deletes one. While writing, `Enter` sends and `Tab` shows what would be sent. `x` stops an answer. On an incident, `i` starts a question about it.

### 5.2 Command palette

```
: app shop mode detect
: ip block 203.0.113.9 --expires 24h
: event RKT-7F3A-91C2
: security check
```

Every page can be opened by its name in the menu. The old names, such as `doctor` and `cluster`, still work.

---

## 6. Feature coverage

| Feature | Web | TUI |
|---|---|---|
| PX-01, PX-04..PX-08 | W05, W07 | T02, T03 |
| PX-02 | W04 | T02 |
| PX-03 | W05, W08 | T03 |
| PX-09 | W27 | T08 |
| DT-01..DT-04, DT-09..DT-11, DT-18 | W09 | T03 |
| DT-05..DT-07 | W09, W17..W19 | T03, T06, T07 |
| DT-08, DT-12 | W22 | T07 |
| DT-13, DT-16 | W09, W20 | T07 |
| DT-14, DT-15 | W23 | T07 |
| DT-17 | W24 | T07 |
| AB-01, AB-02 | W10 | T03 |
| AB-03..AB-06, AB-09, AB-10 | W11, P02, P03 | T03 |
| AB-07, AB-08 | W12, P04 | T03 |
| EZ-01 | W30 | T09 |
| EZ-02, EZ-09 | W03, W06 | T01, T03 |
| EZ-03 | W21 | T07 |
| EZ-04, EZ-05 | W13..W15, P01 | T05, T03 |
| EZ-06 | W16, W17 | T06 |
| EZ-07 | W36 | T10 |
| EZ-08 | W05 | T02 |
| EZ-10, EZ-11 | W26 | T08 |
| EZ-12 | W27 | T08 |
| EZ-13 | W25 | T05, T06, T10, T12 |
| EZ-14 | W14b, W15b | T13 |
| EZ-15 | W38, W25 | T14 |
| OP-02, OP-07 | W35, W36 | T10 |
| OP-03, OP-21 | - | CLI and the whole TUI |
| OP-04, OP-06 | W03, W14 | T01, T04 |
| OP-05 | W33 | T10 |
| OP-08 | W13 | T03 |
| OP-09, OP-14 | W31 | T09 |
| OP-10, OP-12 | W34 | T10 |
| OP-11 | W03, W28 | T01, T11 |
| OP-13, OP-18, OP-19 | W29 | T09 |
| OP-20, OP-23 | W38 | T10 |
| OP-22 | W00 | T10 |
| OP-01, OP-15..OP-17 | Installation, outside the screens | `rakitra-waf init` (T00) |
| SC-01..SC-03 | W01, W02, W32 | T00, T10 |
| SC-04 | W15, W35 | T05, T10 |
| SC-05 | W37 | T10 |
| SC-06 | W23, W38 | T07, T10 |
| SC-07 | W32 | T10 |
| UI-01..UI-07 | Sections 1, 2, W00 | - |
| UI-08 | - | 5.1 |
