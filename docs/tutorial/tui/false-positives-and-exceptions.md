# False positives and exceptions in the TUI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [TUI tutorial](README.md)

A false positive is a normal request that looked like an attack. You find likely ones under `Blocked by mistake?`, and let them through with an exception. Both are under `3` Activity. The same topic for the [CLI](../cli/false-positives-and-exceptions.md) and the [web panel](../web/false-positives-and-exceptions.md).

## Check what may be a mistake

Press `3`, then Tab twice.

```text
─ Activity ─────────────────────────────────────────────────────────────────────────────────────────────
  Events   Incidents  [Blocked by mistake?]  Exceptions   Statistics   AI chat
 Sometimes an ordinary visitor writes something that looks like an attack. These may be such cases,
 and only you can tell.

   LOOKED LIKE                  IN                          REQUEST                      VISITORS TIMES
 > Path traversal               the "note" parameter        GET /orders                         5     5

 What was sent looks like a way to files outside the website. 5 of 5 IPs never triggered any other
 rule. Attackers usually trigger several.
 5 visitors of shop, last 2026-12-30 01:08 +07:00.
 Is this a real visitor? e: Yes, let it through. a: No, an attack.

 [e] yes, let it through  [a] no, an attack  [i] AI Advisor  [Enter] see the whole request  [?] help
```

| Column | Meaning |
|---|---|
| LOOKED LIKE | The kind of attack |
| IN | The place in the request |
| REQUEST | The page |
| VISITORS | How many different addresses did this |
| TIMES | How often it happened |

Below the list you read why this is probably a mistake. Here, five visitors sent something similar in their order note, and none of them did anything else that looked wrong. Attackers usually trigger several rules.

Nobody can know for sure from the outside. You know your website, so you decide:

| Key | What it does |
|---|---|
| `e` | Yes, a real visitor: [let it through](#let-a-request-through) |
| `a` | No, an attack. The line disappears, and similar requests are no longer shown here |
| `i` | Asks the [AI Advisor](ai-advisor-and-chat.md) for a second opinion |
| Enter | Shows the whole request |

## Let a request through

Press `e` here or on an [event](events.md#open-an-event).

```text
┌ Let this through (RKT-B31C-CCF1) ────────────────────────────────────────┐
│ > For how long    7d                                                     │
│   Why is it safe                                                         │
│   What is safe    < This value on this page >                            │
│                                                                          │
│ E.g. 7d or 12h. An exception always ends by itself.                      │
│                                                                          │
└──────────────────────────────────────────────────────────────────────────┘
[↑↓] move between fields  [←→] change choice  [Enter] next  [Esc] cancel
```

| Field | Meaning |
|---|---|
| For how long | Such as `7d` or `12h`. An exception always ends by itself |
| Why is it safe | Your team sees this later |
| What is safe | `This value on this page` is the smallest choice. `The whole request on this page` also lets other fields through |

Only the rule that matched skips the request. All other rules still look at it.

Example: customers of the shop write `../` in their delivery note.

1. Select the line and press `e`.
2. Leave `7d`. Press `↓` and type `Delivery note may contain ../`.
3. Leave `This value on this page`.
4. Press Enter, read what is added, and press Enter again.
5. Ask your developer whether the note is handled safely in the application. Extend the exception if the answer is yes.

Some requests were not stopped by a rule but by a setting, such as a rate limit, the IP list, or a size limit. An exception cannot help there. `e` then opens the setting itself, and the line at the bottom says which one, for example `Change the limits`.

## The list of exceptions

Press `3`, then Tab three times.

```text
─ Activity ─────────────────────────────────────────────────────────────────────────────────────────────────────────
  Events   Incidents   Blocked by mistake?  [Exceptions]  Statistics   AI chat
 What you decided to let through, because it was blocked by mistake. Each one covers a single value on a
 single page, and ends by itself.

   STATUS    LETS THROUGH                        ON PAGE                                         ENDS        USED
 > ● Active  Path traversal                      shop /checkout                                  13/01 00:48      0

 Covers the "note" parameter. Because: Delivery note contains ../
 By alex (uid 1000)

 [Enter] details  [e] extend  [d] end now  [n] new  [h] show ended  [Tab] switch tab  [?] help
```

| Column | Meaning |
|---|---|
| STATUS | `● Active`, `○ Expired`, or `○ Revoked` |
| LETS THROUGH | The kind of attack that is not looked for |
| ON PAGE | The application and the page |
| ENDS | When it ends |
| USED | How many requests it let through |

Below the list you see the place in the request, the reason, and who made it.

| Key | What it does |
|---|---|
| Enter | [Shows all details](#see-the-details) |
| `e` | [Extends it](#extend-an-exception) |
| `d` | [Ends it now](#end-an-exception) |
| `n` | [Makes a new one](#make-an-exception-without-an-event) |
| `h` | Shows also the ones that have ended, or hides them again |

## See the details

```text
┌ Exception 1 ─────────────────────────────────────────────────────────────────────────────────┐
│ Page      shop GET /checkout                                                                 │
│ Value     query:note                                                                         │
│ Rules     traversal-001                                                                      │
│ Because   Delivery note contains ../                                                         │
│ Until     2027-01-13 00:48 +07:00                                                            │
│ Made by   alex (uid 1000)                                                                    │
│ Used      0 times                                                                            │
└──────────────────────────────────────────────────────────────────────────────────────────────┘
[↑↓] scroll  [Esc] close
```

`Used 0 times` after a week means that you probably do not need it anymore.

## Extend an exception

Press `e`.

```text
┌ Extend exception 1 ──────────────────────────────────────────────────────┐
│ > For how long  7d                                                       │
│                                                                          │
│ Counted from now, e.g. 7d or 12h.                                        │
└──────────────────────────────────────────────────────────────────────────┘
[↑↓] move between fields  [←→] change choice  [Enter] next  [Esc] cancel
```

The time counts from now. `7d` means seven days from today, also when the exception still had three days left.

## End an exception

Press `d` and Enter. From then on, the rules apply to this request again.

## Make an exception without an event

Press `n`, for example before you import data that you know will look strange.

```text
┌ New exception ───────────────────────────────────────────────────────────┐
│ > Application                                                            │
│   Page                                                                   │
│   Method                                                                 │
│   Rules                                                                  │
│   Value                                                                  │
│   For how long    7d                                                     │
│   Why is it safe                                                         │
│                                                                          │
│                                                                          │
└──────────────────────────────────────────────────────────────────────────┘
[↑↓] move between fields  [←→] change choice  [Enter] next  [Esc] cancel
```

| Field | What to type | Example |
|---|---|---|
| Application | Its name | `shop` |
| Page | End with `*` for everything below it | `/admin/articles/*` |
| Method | Empty means all | `POST` |
| Rules | Their IDs, separated by commas | `xss-001` |
| Value | The place in the request. Empty means the whole request | `body:content` |
| For how long | At most what your server allows | `7d` |
| Why is it safe | Your team sees this later | `Editors write HTML` |

Places are written as `query:NAME`, `body:NAME`, and so on. The easiest way to find the right one is to open an event and look at the words after the kind of attack.

An exception that you need forever is better as a setting: an [exception for a page](applications.md#detection), or a change of the [rule](rules.md).

---

Previous: [Incidents in the TUI](incidents.md) · Next: [Statistics in the TUI](statistics.md)
