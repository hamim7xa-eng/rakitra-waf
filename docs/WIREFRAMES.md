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
│ [Logo] Rakitra   │ [All applications ▾] 🔍 Search / Ctrl+K  ◐ 🔔3 (SP ▾) │
├──────────────────┼───────────────────────────────────────────────────────┤
│ ⌂ Home           │                                                       │
│ ▣ Applications   │   Page title                           [Main action]  │
│ ≋ Activity   (4) │   One line description                                │
│ ⛨ Protection     │                                                       │
│ {} API           │   ┌─────────────────────────────────────────────┐     │
│ ▤ Server         │   │ Content                                     │     │
│ ⚙ Settings       │   └─────────────────────────────────────────────┘     │
│                  │                                                       │
│ « Collapse       │                                                       │
└──────────────────┴───────────────────────────────────────────────────────┘
```

| Element | Notes |
|---|---|
| Application picker | Filters every page |
| Activity badge | Number of false positives waiting |
| Bell | Notices: attack spike, node down, certificate, update |
| User menu | Name, role, theme, language, sign out |

Submenus: **Activity** (Events, False positives, Exceptions, Statistics). **Protection** (Rules, IPs and regions, Replay, CRS, patches, and feeds, Plugins, AI suggestions). **API** (Schemas, Protocols). **Server** (Cluster, Doctor, Metrics, Backup, Updates). On phones the sidebar becomes a slide-out menu.

### W01. First setup
Features: SC-01, SC-02, SC-03 · Access: holder of the setup token

```
┌──────────────── [Rakitra WAF logo] ────────────────┐
│  Step  ① Account ─ ② MFA ─ ③ Backup codes ─ ④      │
│                                                    │
│  Setup token  [______________]  (from terminal)    │
│  Name         [______________]                     │
│  Email        [______________]                     │
│  Password     [______________]  Strength: ███░     │
│                                        [Next]      │
└────────────────────────────────────────────────────┘
```

| Step | Shows |
|---|---|
| Account | One-time setup token, name, email, password, password rules |
| MFA | TOTP QR code, manual key, 6-digit code field |
| Backup codes | One-time codes, download button, "I saved them" checkbox |
| Done | Panel address, "panel is local only" status, "Add your first application" button |

Rule: there is no default account. The setup token expires once used.

### W02. Sign in
Features: SC-02 · Access: public (panel)

```
┌──────── [Logo] ────────┐      ┌─── Verification ───┐
│ Email      [________]  │      │ 6-digit code       │
│ Password   [______] 👁 │  →   │ [_ _ _ _ _ _]      │
│           [Sign in]    │      │ Use a backup code  │
└────────────────────────┘      └────────────────────┘
```

| Element | Notes |
|---|---|
| Failure message | Generic, does not say whether the email or the password was wrong |
| Lockout | Time left after repeated attempts |
| Expired session | "Your session ended, sign in again", then back to the same page |

### W03. Home
Features: OP-04, OP-11, EZ-09 · Access: Viewer

```
 Home                                   [1 hour|24 hours|7 days] [+ Application]
 ┌ Everything protected ●  3 applications · 2 nodes · 1 thing needs attention ─┐
 └─────────────────────────────────────────────────────────────────────────────┘
 ┌ Requests ─────┐ ┌ Blocked ──────┐ ┌ Flagged ──────┐ ┌ p99 latency ──┐
 │ 1.2M   ▲4%    │ │ 3,421  ▲12%   │ │ 210           │ │ 3.1 ms        │
 └───────────────┘ └───────────────┘ └───────────────┘ └───────────────┘
 ┌ Traffic and blocks (line chart) ─────────────────────────────────────────┐
 └──────────────────────────────────────────────────────────────────────────┘
 ┌ To do ──────────────────────────┐ ┌ Top attacks ───────────────────────┐
 │ ⚑ 4 false positives   [Review]  │ │ SQL injection        1,890  ███    │
 │ ◐ "blog" ready to block [View]  │ │ XSS                    702  ██     │
 │ ⚠ Certificate 12 days [Renew]   │ │ Path traversal         311  █      │
 └─────────────────────────────────┘ └────────────────────────────────────┘
 ┌ Applications: name · status · RPS · blocks · upstream ───────────────────┐
 └──────────────────────────────────────────────────────────────────────────┘
```

| Block | Contents |
|---|---|
| Overall status | Health, number of applications, nodes, problems |
| Number cards | Total requests, blocked, flagged, p99 latency, change from the previous period |
| Chart | Requests and blocks over time |
| To do | At most 5 tasks by priority, each with a button |
| Top attacks | Category and count. Clicking opens Activity with a filter |
| Empty | "No applications yet" and a wizard button |

### W04. Application list
Features: PX-02 · Access: Viewer, changes: Admin

```
 Applications                                              [+ Add application]
 🔍 Search   [Status ▾] [Profile ▾]
 ┌──────────┬──────────────────┬──────────────┬─────────┬──────┬────────┬────┐
 │ Name     │ Domain           │ Status       │Upstream │ RPS  │Blocked │    │
 │ shop     │ shop.example.com │ ● Protect    │ 2/2 ✓   │ 310  │ 1,204  │ ⋯  │
 │ blog     │ blog.example.com │ ◐ Detect     │ 1/1 ✓   │  12  │     0  │ ⋯  │
 │ api      │ api.example.com  │ ✕ Offline    │ 0/2     │   0  │     0  │ ⋯  │
 └──────────┴──────────────────┴──────────────┴─────────┴──────┴────────┴────┘
```

The `⋯` menu: Open, Change mode, Duplicate settings, Turn off, Delete (type the name).

### W05. Add application wizard
Features: EZ-08, PX-01, PX-03, PX-05 · Access: Admin

```
 ① Address ─── ② Type ─── ③ Certificate ─── ④ Protection ─── ⑤ Test
 ┌──────────────────────────────────────────────────────────────┐
 │ Name            [shop__________]                             │
 │ Domain          [shop.example.com___] [+ domain]             │
 │ Upstream        [http://127.0.0.1:3000] [Test] ✓ 12ms        │
 │ Is there a CDN or proxy in front?  (•) No ( ) Yes [IP...]    │
 │                                        [Cancel]  [Next]      │
 └──────────────────────────────────────────────────────────────┘
```

| Step | Choices and information |
|---|---|
| Address | Name, domain, upstream (HTTP, HTTPS, gRPC), test result, trusted proxies |
| Type | Cards: WordPress, Laravel, API, General site. Each card explains which rules are on |
| Certificate | Let's Encrypt, your own upload, or no TLS (with a warning) |
| Protection | "Recommended": base rules block, profile rules detect. Summary in plain language |
| Test | How to point DNS, DNS check, test request, result |

### W06. Application detail: Overview
Features: EZ-02, EZ-09 · Access: Viewer, mode changes: Operator

```
 ‹ Applications   shop  shop.example.com   ● Protect               [Mode ▾]
 [Overview] [Proxy] [TLS] [Detection] [Limits] [Bot] [Access] [Block page]
 ┌ Mode ─────────────────────────────────────────────────────────────────┐
 │ (•) Protect      ( ) Detect      ( ) Disabled                         │
 └───────────────────────────────────────────────────────────────────────┘
 ┌ Per endpoint ─────────────────────────────────────────────────────────┐
 │ /checkout     ◐ Detect     Ready to block? Yes, 0 FP in 12,400 req    │
 │ /login        ● Protect                                   [Change]    │
 └───────────────────────────────────────────────────────────────────────┘
 [number cards]  [chart]  [last 10 events]
```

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
 Activity                                           [● Live] [Export JSON]
 🔍 Block ID, IP, path...  [Time ▾] [Application ▾] [Action ▾] [Category ▾] [Country ▾]
 ┌ bar chart of event counts, drag to select a range ───────────────────────┐
 └──────────────────────────────────────────────────────────────────────────┘
 ┌──────────┬───────────┬──────┬─────────────────┬──────────────┬───────────┐
 │ Time     │ Action    │ App  │ Threat          │ Request      │ IP        │
 │ 02:14:09 │ ⊘ Blocked │ shop │ SQL injection   │ GET /products  │ 203.0.113.9│
 │ 02:13:51 │ ⚑ Flagged │ api  │ Rate limit      │ POST /login  │ 198.51.100.4│
 └──────────┴───────────┴──────┴─────────────────┴──────────────┴───────────┘
 With selected: [Allow] [Block IP] [Mark as false positive]
```

Live mode holds updates while the user scrolls, with a "12 new events" button.

### W15. Event detail (drawer)
Features: EZ-04, EZ-05, SC-04 · Access: Viewer, actions: Operator

```
 ⊘ SQL injection attempt blocked                                 [×]
 RKT-7F3A-91C2 · Dec 27 02:14:09 · shop
 ┌ Why it was blocked ────────────────────────────────────────┐
 │ Parameter "id" contains a database command.                │
 │ Value:  1' OR '1'='1        ← matching part highlighted    │
 │ Rule: sqli-014 · score 8 with a threshold of 5             │
 └────────────────────────────────────────────────────────────┘
 [Overview] [Request] [Response] [Rules] [IP history]
 Client: IP, country, ASN, user agent      Processing time: 0.4 ms
 [This is a false positive]   [Block IP]   [Copy as curl]
```

| Tab | Contents |
|---|---|
| Request | Method, path, query, headers, body. Passwords, tokens, and cookies are masked |
| Response | Status, size, upstream time |
| Rules | Every matching rule with its score |
| IP history | Other events from the same IP |

"Copy as curl" uses the masked values and warns that the contents may be harmful.

### W16. False positives
Features: EZ-06 · Access: Operator

```
 False positives   Similar blocks that may be wrong                (4 waiting)
 ┌──────────────────────────────────────────────────────────────────────────┐
 │ POST /checkout · parameter "note" · rule xss-007                         │
 │ 38 times · 31 users · first Dec 25 · last 10 minutes ago                 │
 │ Why suspected: many different IPs, normal sessions                       │
 │ Example: "Deliver <before> 5 pm"                                         │
 │            [View examples] [It is an attack] [Create exception]          │
 └──────────────────────────────────────────────────────────────────────────┘
```

Groups can come from user reports (block ID) or from automatic patterns. The system never creates an exception on its own.

### W17. Exceptions
Features: EZ-06, DT-07 · Access: Operator

```
 Create exception
 ① Scope     Application [shop] Path [/checkout] Method [POST]
             Parameter [note] Rule [xss-007]
 ② Valid for [7 days | 30 days | 90 days | date]
 ③ Reason    [______________________________]  (required)
 ④ Effect    38 real requests will pass · 0 known attacks pass with them
             ⚠ A wide scope is shown here
                                           [Cancel] [Apply]
```

Exception list: scope, owner, reason, created, expires, times used, [Extend] [Revoke]. An exception for "every rule on every path" is rejected.

### W18. Rules
Features: DT-05, DT-06, DT-07, EZ-02 · Access: Viewer, changes: Admin

```
 Rules                                    [Import ▾] [+ Rule] [+ Virtual patch]
 [Built-in] [Custom] [OWASP CRS] [Packages]   🔍  [Category ▾] [Status ▾]
 ┌────┬───────────┬──────────────────────┬─────────┬──────────────┬─────────┐
 │ On │ ID        │ Name                 │ Score   │ Mode         │ Hits 7d │
 │ ●  │ sqli-014  │ SQL tautology        │ 8       │ ● Protect    │ 1,204   │
 │ ●  │ cust-002  │ Close /wp-config     │ block   │ ◐ Detect     │ 3       │
 └────┴───────────┴──────────────────────┴─────────┴──────────────┴─────────┘
```

### W19. Rule editor
Features: DT-05, DT-07, EZ-03 · Access: Admin

```
 [Visual | YAML | SecLang]
 Name [______]  Application [▾]  Mode [Detect ▾]  Score [5]
 IF     [Path ▾] [starts with ▾] [/admin]                 [×]
 AND    [IP ▾]   [is not in ▾]   [list:office]            [×]  [+ condition]
 THEN   [Block ▾]   Note [CVE/ticket ____]  Expires [optional]
 ┌ Quick test: method, path, headers, body ─ [Run] → matches condition 1 ───┐
 └─────────────────────────────────────────────────────────────────────────┘
                              [Save draft] [Replay] [Turn on]
```

Syntax errors point to the line. New rules start in detect mode.

### W20. OWASP CRS and ModSecurity import
Features: DT-13, DT-16 · Access: Admin

```
 Installed CRS: version x.y · [Check for updates] · paranoia [1 ▾]
 Rule groups: REQUEST-942 SQLi [●] ... rule count, hits in 7 days
 ┌ Import SecRule ─ [Choose file] ─────────────────────────────┐
 │ Imported 212 · Warnings 6 · Not supported 2                 │
 │ line 48: operator not supported   [View]                    │
 │                        [Cancel] [Import in detect mode]     │
 └─────────────────────────────────────────────────────────────┘
```

No rule is skipped silently.

### W21. Replay
Features: EZ-03, SC-04 · Access: Operator

```
 Try a change  [Rule draft ▾]  against  [last 24 hours ▾]  [shop ▾]
 Sample: 48,000 recorded requests                              [Run]
 ████████████░░░░ 72%   [Cancel]
 ┌ Result ──────────────────────────────────────────────────────┐
 │ Newly blocked 41   Now let through 0   Unchanged 47,959      │
 │ [Tab: Newly blocked | Now let through]  list of requests     │
 └──────────────────────────────────────────────────────────────┘
 [Turn on in detect mode]   [Turn on and block]
```

Shows what the sample covers and its limits. Replay sends no requests to the application.

### W22. IPs and regions
Features: DT-08, DT-12 · Access: Operator

```
 [IP lists] [Countries] [ASN]
 [+ IP/CIDR] [Import CSV]   🔍
 IP/CIDR          List     Reason       By     Expires     Hits
 203.0.113.0/24   Deny     scanning     SP     Jan 3       812
 10.0.0.0/8       Allow    office       SP     never       -
 Country: search + pick · mode (•) Deny selected ( ) Allow only selected
 GeoIP database: version, date, [Upload]
```

A warning appears if a rule would block the IP the administrator is using.

### W23. Virtual patches and threat feeds
Features: DT-14, DT-15, SC-06 · Access: Admin

```
 ┌ Available virtual patches ───────────────────────────────────────┐
 │ CVE-XXXX-NNNN · Critical · example plugin  ✓ valid signature     │
 │ Affected: blog             [Details] [Test by replay] [Install]  │
 └──────────────────────────────────────────────────────────────────┘
 ┌ Threat feeds ────────────────────────────────────────────────────┐
 │ Name · source · IP count · updated · action [Detect ▾] [●]       │
 │ [+ Feed]                                                         │
 └──────────────────────────────────────────────────────────────────┘
```

A package with an invalid signature cannot be installed.

### W24. WASM plugins
Features: DT-17 · Access: Admin

```
 [Upload .wasm]
 Name  Version  Hash     Permissions     Max CPU/mem    App       Status
 geo+  1.2.0    9f3a…    headers (read)  2 ms / 16 MB   shop      ● active
 Details: logs, errors, p99 run time, [Turn off] [Delete]
```

Permissions are shown before a plugin is turned on. A plugin that goes over its limits is stopped and logged.

### W25. AI rule suggestions
Features: EZ-13 · Access: Admin

```
 AI suggestions  [○ Off]  Provider: not set   [Set up in Settings]
 ┌ Suggestion #12 ───────────────────────────────────────────┐
 │ "Block the scanning pattern on /backup*"                  │
 │ Based on: 214 events · Rule: (YAML)                       │
 │ Replay: 214 blocked, 0 real requests                      │
 │              [Reject] [Edit] [Approve in detect mode]     │
 └───────────────────────────────────────────────────────────┘
```

The approve button is enabled only after the replay finishes. The data sent to the provider is shown.

### W26. API schemas
Features: EZ-10, EZ-11 · Access: Admin

```
 Application [api ▾]  Learning [● on, 6 days]   [Import OpenAPI] [Export]
 Endpoint              Requests  Parameters  Schema status       Violations
 GET  /users/{id}      12,040    2           ✓ Approved          3
 POST /orders           1,220    9           ◐ Proposed          -
 ── Detail POST /orders ──────────────────────────────────────────
 Parameter   Location  Type     Required  Limits       Example (masked)
 qty         body      integer  yes       1..100       2
 On violation [Detect ▾]           [Reject] [Edit] [Approve]
```

Endpoints that are not known yet are listed on the "Unlisted" tab.

### W27. Protocols: GraphQL, gRPC, WebSocket
Features: EZ-12, PX-08, PX-09 · Access: Admin

```
 [GraphQL] [gRPC] [WebSocket]
 GraphQL:   endpoint [/graphql] depth [8] complexity [1000]
            aliases [15] batch [5] introspection [○]
 gRPC:      [Upload .protoset descriptor] · services and methods · action per method
            max message size [4 MB]
 WebSocket: path [/ws] inspect messages [●] max size [64 KB]
            messages/second [20] allowed origins [+]
 Statistics: inspected · rejected · top reasons
```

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

### W29. Nodes and cluster
Features: OP-13, OP-18, OP-19, NF-01 · Access: Admin

```
 Cluster                                                     [+ Join node]
 Name     Role         Status     Version Config      CPU  RAM    RPS
 waf-1    control+data ● Online   1.0.0   #128 ✓      21%  310MB  420
 waf-2    data         ✕ Offline  1.0.0   #126 old    -    -      -
 Join: one-time token, expiry, command ready to copy
 Details: logs, [Sync] [Remove]
 Kubernetes (if present): Ingress/Gateway detected, sync status
 Shared rate limits: Redis/Valkey [address] ● connected
```

### W30. Doctor
Features: EZ-01 · Access: Operator

```
 Doctor   Last run: 10 minutes ago                              [Check now]
 ✕ Critical  The shop upstream is reachable from the internet   [How to fix]
 ⚠ Medium    The client IP header can be faked                  [How to fix]
 ✓ Passed    TLS · panel not public · MFA · server time
```

Each finding has the impact, the evidence, the fix, and a button to check again. Nothing changes on its own.

### W31. Metrics and eBPF
Features: OP-09, OP-14 · Access: Admin

```
 Prometheus [●] endpoint [127.0.0.1:9100/metrics] token [••••] [Copy]
 eBPF [○]  Kernel support: ✓/✕ · privileges: ✓/✕
   Connections per IP · retransmits · network latency to upstream · drops
```

If it is not supported, the reason is shown. Other features keep working.

### W32. Users and roles
Features: SC-07, SC-02 · Access: Admin

```
 [+ Invite]   Name · email · role · MFA ✓/✕ · last sign-in · [⋯]
 ⋯ : change role, reset MFA, end sessions, disable
```

The last administrator cannot be deleted.

### W33. API tokens
Features: OP-05 · Access: Admin

```
 [+ Token]  name · rights (read/write per area) · applications · expiry · IP
 New token: rkt_••••  "Shown only once" [Copy]
 List: name · rights · last used · [Revoke]         API documentation ↗
```

### W34. Notifications and SIEM
Features: OP-10, OP-12 · Access: Admin

```
 Channels: [Telegram] [Discord] [Webhook]  → credentials [Send test]
 When:     [●] block spike  [●] node down  [●] certificate  [○] every block
 Pause between notices [15 min]
 SIEM:     syslog [host:port] [TLS ▾] format [JSON ▾] status, queue [Test]
```

### W35. Data and privacy
Features: OP-07, SC-04, BR-04 · Access: Admin

```
 Retention: events [30 days] replay recordings [7 days] audit [365 days]
 Recording sample [10%]   Disk limit [10 GB]   Used: ███░ 3.2 GB
 Masked: password, token, cookie, authorization, [+ field name]
 AI provider: [None ▾]      Telemetry: [○] off
 ClickHouse (optional): address [___] [Test]
```

Lowering retention shows how much data will be deleted.

### W36. Configuration history
Features: EZ-07, OP-02 · Access: Operator

```
 #128  Dec 27 02:00  SP   "add checkout exception"       [Diff] [Restore]
 #127  Dec 26 21:10  CLI  "shop: mode protect"           [Diff] [Restore]
 [Export YAML]  [Apply YAML] → validate → diff → confirm
```

A rollback creates a new version. If it loosens protection, the effect is shown.

### W37. Audit log
Features: SC-05 · Access: Admin

```
 Time · actor · interface (Web/CLI/TUI/API) · action · object · IP · result
 [Filter] [Export]
```

It cannot be changed or deleted from any interface.

### W38. System: updates and backup
Features: OP-23, SC-06, OP-20 · Access: Admin

```
 Version 1.0.0 · Lite mode · [Check for updates] · [Upload offline package]
 Package: version, release notes, ✓ signature         [Install]
 Backup: [Create now] schedule [daily ▾] encrypted [●]
 List: date · size · [Download] [Restore]
```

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
| Long forms | Can be opened in `$EDITOR` as YAML, validated before saving |

Global keys:

| Key | Action |
|---|---|
| `1`..`7` | Home, Applications, Activity, Protection, API, Server, Settings |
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
 RAKITRA WAF  [1]Home 2 3 4 5 6 7                     waf-1 ● Online  SP(admin)
 Req 1.2M   Blocked 3,421   Flagged 210   p99 3.1ms       period: [24 hours]
 Blocks ▁▂▂▃▇▅▃▂▂▁▁▂
─ To do ──────────────────────────────┬─ Top attacks ──────────────────────────
 > ⚑ 4 false positives              │ SQL injection   1,890 ███████
   ◐ blog ready to block            │ XSS               702 ███
   ⚠ shop certificate 12 days       │ Path traversal    311 █
 [Enter] open  [p] period  [?] help
```

### T02. Applications

```
 Applications                               [n] new  [m] mode  [/] search
   NAME    DOMAIN              STATUS         UPSTREAM  RPS  BLOCKED
 > shop    shop.example.com    ● Protect      2/2       310  1204
   blog    blog.example.com    ◐ Detect       1/1        12     0
```

`n` opens a 5-step wizard with the same content as W05.

### T03. Application detail

```
 shop ● Protect   [Overview] Proxy  TLS  Detection  Limits  Bot  Access  Block
 Mode        < Protect >
 Endpoint    /checkout  ◐ Detect      ready to block: yes (12,400 req, 0 FP)
─ Detection ────────────────────────────────────────────
 SQL injection        < Block >        1890
 XSS                  < Block >         702
 [←→] change value  [e] edit YAML  [v] preview effect  [s] save
```

Each tab shows the same information as W06 to W13. Proxy, rate limits, and upstreams are tables (`n` add, `e` edit, `d` delete).

### T04. Events

```
 Activity ● live       [f] filter  [space] pause  [x] export
   TIME      ACTION      APP   THREAT          REQUEST        IP
 > 02:14:09  ⊘ Blocked   shop  SQL injection   GET /products    203.0.113.9
   02:13:51  ⚑ Flagged   api   Rate limit      POST /login    198.51.100.4
```

### T05. Event detail

```
 ⊘ SQL injection blocked · RKT-7F3A-91C2
 Parameter "id" contains a database command
 Value   1' OR '1'='1          Rule sqli-014 · score 8/5
 Client  203.0.113.9 · ID · AS64500
 [Tab] Overview | Request | Response | Rules | IP history
 [F] false positive  [b] block IP  [c] copy curl  [Esc] back
```

### T06. False positives and exceptions

```
 > POST /checkout  note     xss-007   38x  31 users
   GET  /search    q        sqli-021   6x   5 users
 [Enter] examples  [a] it is an attack  [e] create exception  [Tab] active list
─ New exception ─────────────────────────────
 Scope     shop /checkout POST note xss-007
 Valid for < 7 days >    Reason > ________
 Effect    38 real requests pass · 0 known attacks
```

### T07. Protection

```
 [Rules] CRS  IPs/Regions  Replay  Patches/Feeds  Plugins  AI suggestions
   ON ID        NAME              SCORE  MODE          HITS
 > ●  sqli-014  SQL tautology     8      ● Protect     1204
 [n] new  [e] edit in $EDITOR  [i] import  [r] replay  [space] on/off
```

| Tab | Purpose |
|---|---|
| CRS | Version, groups, paranoia, SecRule import with an error report |
| IPs/Regions | Add, delete, and import IPs; countries; ASNs; GeoIP database |
| Replay | Pick a draft and range, progress bar, list of differences, turn on |
| Patches/Feeds | Install signed patches, manage feeds |
| Plugins | Upload from a path, permissions, limits, on/off, logs |
| AI suggestions | Read suggestions, replay, approve or reject |

### T08. API

```
 [Schemas] GraphQL  gRPC  WebSocket          application < api >
   METHOD PATH            REQ     STATUS        VIOLATIONS
 > GET    /users/{id}     12040   ✓ Approved    3
 [Enter] parameters  [a] approve  [x] reject  [i] import  [o] export
```

### T09. Server

```
 [Cluster] Doctor  Metrics/eBPF
   NAME   ROLE           STATUS     CONFIG    CPU  RAM
 > waf-1  control+data   ● Online   #128 ✓    21%  310MB
   waf-2  data           ✕ Offline  #126      -    -
 [j] join token  [s] sync  [d] remove  [R] run doctor
```

### T10. Settings

```
 > Users and roles         | Invite, change role, reset MFA
   API tokens              | Create (shown once), revoke
   Notifications and SIEM  | Set up, send test
   Data and privacy        | Retention, masking, AI, ClickHouse
   Configuration history   | Diff, rollback, export/apply YAML
   Audit log               | Search, export
   System                  | Updates, offline package, backup, restore
   Appearance              | Theme, language, web UI on/off
```

### T11. Statistics

```
 Statistics  < 24 hours >  < all applications >             ● live
 Requests ▂▃▅▇▆▅   Blocks ▁▁▂▇▃▁   p50 0.9  p95 2.0  p99 3.1 ms
 Top countries   Top IPs   Attacked paths   Rule performance
 [Tab] panel  [x] export
```

### 5.2 Command palette

```
: app shop mode detect
: ip block 203.0.113.9 --expires 24h
: event RKT-7F3A-91C2
: doctor
```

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
| EZ-13 | W25 | T07 |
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
