# Events in the TUI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [TUI tutorial](README.md)

An event is a request that looked like an attack. Press `3` to see them. The same topic for the [CLI](../cli/events.md) and the [web panel](../web/events.md).

## A customer was blocked

Your customer sees a page with a block ID, such as `RKT-6821-082E`, and sends it to you.

1. Press `:`, type `event RKT-6821-082E`, and press Enter.
2. Read what was found. Press Tab to see what was sent.
3. If this was a real visitor, press `e` to [let it through](false-positives-and-exceptions.md). If it was an attack, press `a`.

## The list

```text
─ Activity ─────────────────────────────────────────────────────────────────────────────────────────────────────────
 [Events]  Incidents   Blocked by mistake?   Exceptions   Statistics   AI chat
 Requests that looked like an attack. Select one to see why, and what was sent.

 ● Live
   TIME     ACTION    WHAT WAS FOUND                   REQUEST                     IP              FROM APPLICATION
 > 00:49:04 ⊘ Blocked Too many sign-in attempts        POST /login                 203.0.113.77    -    shop
   00:49:04 ⊘ Blocked Too many sign-in attempts        POST /login                 203.0.113.77    -    shop
   00:49:04 ⊘ Blocked Too many sign-in attempts        POST /login                 203.0.113.77    -    shop
   00:49:04 ⊘ Blocked Too many sign-in attempts        POST /login                 203.0.113.77    -    shop
   00:49:04 ⊘ Blocked Too many sign-in attempts        POST /login                 203.0.113.77    -    shop
   00:48:52 ⊘ Blocked Too many sign-in attempts        POST /login                 203.0.113.77    -    shop
   00:48:52 ⊘ Blocked Too many sign-in attempts        POST /login                 203.0.113.77    -    shop
   00:48:16 ⊘ Blocked XSS                              GET /rakitra-waf-test-e60b5 127.0.0.1       ID   shop
   00:43:34 ⊘ Blocked Too many sign-in attempts        POST /login                 203.0.113.77    -    shop
   00:43:34 ⊘ Blocked Too many sign-in attempts        POST /login                 203.0.113.77    -    shop
   00:43:34 ⊘ Blocked Too many sign-in attempts        POST /login                 203.0.113.77    -    shop
   00:43:34 ⊘ Blocked Too many sign-in attempts        POST /login                 203.0.113.77    -    shop
   00:43:32 ⚑ Flagged Too many sign-in attempts        POST /login                 203.0.113.77    -    shop
   00:40:44 ⊘ Blocked Webshell +1                      POST /upload                203.0.113.9     -    shop
   00:40:44 ⊘ Blocked XSS                              GET /search                 203.0.113.9     -    shop
   00:40:44 ⊘ Blocked Command injection +1             GET /ping                   203.0.113.9     -    shop
 ...
 [Enter] open  [f] filter  [space] pause  [x] export  [/] search  [Tab] switch tab  [?] help
```

| Column | Meaning |
|---|---|
| TIME | When the request came in |
| ACTION | `⊘ Blocked`: refused. `⚑ Flagged`: recorded, but let through |
| WHAT WAS FOUND | The kind of attack. `+1` means that one more thing was found |
| REQUEST | The method and the page |
| IP | Address of the visitor |
| FROM | The country, in two letters. Needs a [location database](ips-and-countries.md#install-a-location-database) |
| APPLICATION | Hidden on a narrow terminal |

`● Live` means that new events appear by themselves. On a wide terminal, the selected event is shown next to the list.

| Key | What it does |
|---|---|
| Enter | [Opens the event](#open-an-event) |
| `f` | [Filters the list](#filter-the-list) |
| Space | Pauses the list, so that it does not move while you read. Space again continues |
| `x` | [Exports the events](#export-events) |
| `/` | Searches the events that are loaded |

## Filter the list

Press `f`.

```text
┌ Filter events ───────────────────────────────────────────────────────────┐
│ > Application     < All >                                                │
│   What happened   < All >                                                │
│   Kind of attack  < All >                                                │
│   Rule                                                                   │
│   IP                                                                     │
│   Country                                                                │
│   From the last   < Everything stored >                                  │
│                                                                          │
│                                                                          │
└──────────────────────────────────────────────────────────────────────────┘
[↑↓] move between fields  [←→] change choice  [Enter] next  [Esc] cancel
```

| Field | Meaning |
|---|---|
| Application | One application, or All |
| What happened | All, Blocked, or Flagged |
| Kind of attack | Such as SQL injection |
| Rule | The ID of a rule, such as `sqli-001` |
| IP | Of the visitor |
| Country | Two letters, such as `ID` |
| From the last | 1 hour, 24 hours, 7 days, 30 days, or Everything stored |

Example: to see what one visitor did today, type `203.0.113.9` in IP, choose `24 hours`, and press Enter. The top of the list then says what it is limited to. To see everything again, press `f`, empty the fields, and press Enter.

## Open an event

```text
─ Home › RKT-B31C-CCF1 ─────────────────────────────────────────────────────────────────────────────────
 [Overview]  What was sent   Rules   Same visitor

 ⚑ Flagged

 Looked like Path traversal, in the "note" parameter
 Parameter "note" points to a file outside the intended folder.
 Sent          »../«gate left side/../etc
               The marked part looks like a way to files outside the website.
 Rule          traversal-001  Path traversal

 Visitor       192.0.2.21
 Application   shop
 Request       GET /checkout
 Points        5, blocked from 5
 Time          2026-12-30 00:40 +07:00

 Was this a real visitor? Press e to let it through, or a when it was an attack.

 [e] let through  [a] an attack  [b] block IP  [i] AI Advisor  [n] incident  [Tab] tab  [?] help
```

The tab Overview says what was found and why:

| Line | Meaning |
|---|---|
| Looked like … | The kind of attack and the place in the request |
| Sent | The text that was found. The part between `»` and `«` is what the rule recognized |
| Rule | The rule that matched |
| Visitor | IP address, country, and network |
| Points | The score of this request, and from which score it is blocked |
| Time | Date and time with the time zone |

Tab goes to the other three:

**What was sent** shows the recorded request. Passwords, tokens, and cookies are masked. When nothing was recorded, or it is already deleted, the tab says so.

```text
─ Home › RKT-6821-082E ─────────────────────────────────────────────────────────────────────────────────
  Overview  [What was sent]  Rules   Same visitor

 Passwords, tokens, and cookies are masked.

 POST /upload
 host: shop.example.com
 user-agent: Mozilla/5.0
 accept: */*
 x-forwarded-for: 203.0.113.9
 content-length: 235
 content-type: multipart/form-data; boundary=REDACTED

 REDACTED\r
 Content-Disposition: form-data; name="file"; filename="shell.php"\r
 Content-Type: application/x-php\r
 \r
 <?php system($_GET["c"]); ?>
 \r
 REDACTED\r

 [e] let through  [a] an attack  [b] block IP  [i] AI Advisor  [n] incident  [Tab] tab  [?] help
```

**Rules** lists everything that matched. Enter opens the rule. A built-in check, such as a rate limit, cannot be opened as a rule.

```text
─ Home › RKT-6821-082E ─────────────────────────────────────────────────────────────────────────────────
  Overview   What was sent  [Rules]  Same visitor

   WHAT WAS FOUND                        WHERE                                 RULE
 > Webshell                              the uploaded file                     webshell-001
   Upload                                the file name                         upload-001

 [e] let through  [a] an attack  [b] block IP  [i] AI Advisor  [n] incident  [Tab] tab  [?] help
```

**Same visitor** lists other events from this address. Enter opens one.

```text
─ Home › RKT-6821-082E ─────────────────────────────────────────────────────────────────────────────────
  Overview   What was sent   Rules  [Same visitor]

   TIME     ACTION    WHAT WAS FOUND              REQUEST                IP              FROM APPLICATI
 > 00:40:44 ⊘ Blocked Webshell +1                 POST /upload           203.0.113.9     -    shop
   00:40:44 ⊘ Blocked XSS                         GET /search            203.0.113.9     -    shop
   00:40:44 ⊘ Blocked Command injection +1        GET /ping              203.0.113.9     -    shop
   00:40:44 ⊘ Blocked SQL injection               GET /search            203.0.113.9     -    shop
   00:40:44 ⊘ Blocked SQL injection               GET /search            203.0.113.9     -    shop
   00:40:44 ⊘ Blocked Path traversal +1           GET /.git/config       203.0.113.9     -    shop
   00:40:44 ⊘ Blocked Path traversal +1           GET /.env              203.0.113.9     -    shop
   00:40:43 ⚑ Flagged Path traversal              GET /download          203.0.113.9     -    shop

 [e] let through  [a] an attack  [b] block IP  [i] AI Advisor  [n] incident  [Tab] tab  [?] help
```

| Key | What it does |
|---|---|
| `e` | [Lets this request through](false-positives-and-exceptions.md#let-a-request-through) from now on |
| `a` | Marks it as an attack. Similar requests no longer show up under `Blocked by mistake?` |
| `F` | Reports it as a mistake, without changing anything. Your team sees it under `Blocked by mistake?` |
| `b` | [Blocks the IP address](#block-the-visitor) |
| `i` | Asks the [AI Advisor](ai-advisor-and-chat.md#ask-about-an-event) for a second opinion |
| `n` | Opens the [incident](incidents.md) that this event belongs to |
| `c` | [Shows a curl command](#send-the-request-again) |

Use `F` when you want a colleague to decide. The request stays blocked until someone lets it through.

## Block the visitor

Press `b` on an event. The form is filled in:

```text
┌ Add to the lists ────────────────────────────────────────────────────────┐
│ > What        < IP addresses >                                           │
│   Which       203.0.113.9                                                │
│   What to do  < Block >                                                  │
│   For         < shop >                                                   │
│   Ends after                                                             │
│   Reason      Event RKT-6821-082E                                        │
│   CSV file                                                               │
│                                                                          │
│                                                                          │
│                                                                          │
└──────────────────────────────────────────────────────────────────────────┘
[↑↓] move between fields  [←→] change choice  [Enter] next  [Esc] cancel
```

Add an end, such as `7d`, and press Enter. [IPs and countries](ips-and-countries.md#block-an-ip-address) explains the fields.

## Send the request again

Press `c` to get a curl command that repeats the request. Developers use it to see how the application reacts.

```text
┌ curl command ────────────────────────────────────────────────────────────────────────────────┐
│ curl -g --path-as-is -X 'POST' \                                                             │
│   -H 'user-agent: Mozilla/5.0' \                                                             │
│   -H 'accept: */*' \                                                                         │
│   -H 'x-forwarded-for: 203.0.113.9' \                                                        │
│   -H 'content-type: multipart/form-data; boundary=REDACTED' \                                │
│   --data-raw $'REDACTED\\r\x0aContent-Disposition: form-data; name="file";                   │
│ filename="shell.php"\\r\x0aContent-Type: application/x-php\\r\x0a\\r\x0a<?php                │
│ system($_GET["c"]); ?>\x0a\\r\x0aREDACTED\\r\x0a' \                                          │
│   --url 'https://shop.example.com/upload'                                                    │
└──────────────────────────────────────────────────────────────────────────────────────────────┘
[↑↓] scroll  [c] copy  [Esc] close
```

Press `c` once more to copy it. Hidden values are replaced by `REDACTED`, so the copy does not contain passwords. Be careful: it goes to your real website and may be a real attack. Change the address to a test server first.

## Export events

Press `x`, type a file name, and press Enter. All events that match the filter are written, one JSON object per line. The file must not exist yet. The default name is `rakitra-waf-event.jsonl`.

The file contains IP addresses of visitors. Keep it as carefully as other personal data.

---

Previous: [API protection in the TUI](api-protection.md) · Next: [Incidents in the TUI](incidents.md)
