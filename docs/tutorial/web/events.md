# Events in the web panel

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [Web panel tutorial](README.md)

An event is a request that looked like an attack. Choose Activity. The same topic for the [CLI](../cli/events.md) and the [TUI](../tui/events.md).

## A customer was blocked

Your customer sees a page with a block ID, such as `RKT-6821-082E`, and sends it to you.

1. Choose Activity, Events.
2. Paste the ID in `Search events` and press Enter.
3. Select the event. Read why it was blocked and what was sent.
4. Was this a real visitor? Choose [`Yes, let it through`](false-positives-and-exceptions.md#let-a-request-through). Otherwise choose `No, an attack`.

## The list

Each line says what was found, whether the request was Blocked or Let through, the page, the application, the place in the request, the country, the address, and the time. Hold the mouse over the time to see it exactly.

| Filter | Meaning |
|---|---|
| Search events | A block ID, IP address, or rule. Press Enter |
| Time | 1 hour, 24 hours, 7 days, or 30 days |
| Result | All, Blocked, or Let through |
| Kind of attack | Such as SQL injection |
| Country | One, or all |
| Application | One, or all |
| `Clear filters` | Shows everything again |
| `Update live` | New events appear by themselves. Turn it off to read in peace |

`Export JSON` downloads the events that fit the filters. The file contains IP addresses of visitors, so keep it carefully. `Show more` loads older events, up to 1000. For more, use a filter or the export.

When you choose a country, the page asks `Too many attacks from Indonesia?` `Block this country` opens the window of [IPs and countries](ips-and-countries.md#block-countries-or-let-in-only-some).

## Open an event

Select a line. The window has these parts:

| Part | What it tells you |
|---|---|
| Top | Whether the request was stopped and never reached your application, or got through because the rule or application only records |
| Block ID | The ID that the visitor saw. `Copy` copies it |
| Why it was blocked, Why it was flagged | What was found and where, with the text that the rule recognized marked. The rule and the score are here too |
| Was this right? | [Your answer](#what-you-can-do) |
| AI Advisor | [A second opinion](ai-advisor-and-chat.md#ask-about-an-event), when it is on |
| Who sent it | IP address, country, and network |
| What was sent | The recorded request. Passwords, tokens, and cookies are hidden. If it was not recorded, or was deleted already, the page says so |

If the event belongs to an [incident](incidents.md), `See what else this visitor did` opens it.

## What you can do

| Button | What it does |
|---|---|
| `Yes, let it through` | Opens the window for an [exception](false-positives-and-exceptions.md#let-a-request-through) |
| `No, an attack` | Similar requests are no longer listed as possible mistakes |
| `Not sure, decide later` | Adds it to [Blocked by mistake?](false-positives-and-exceptions.md), so that someone can decide later |
| `Everything from this IP` | Shows all events of this visitor in the last 30 days |
| `Block IP`, `Block country` | Opens the window of [IPs and countries](ips-and-countries.md#block-an-ip-address), filled in |

Only an operator or admin can answer.

Some requests were stopped by a setting, such as a rate limit or a size limit, and not by what was sent. An exception cannot help there. You then see a button to the setting itself:

| What was found | Button |
|---|---|
| Country not allowed, Network not allowed, Not on the allow list, IP on the deny list | `Open IPs and countries` |
| Too many requests, Too many sign-in attempts | `Change the limits` |
| Bot | `Change bot protection` |
| Request too large | `Change the size limits` |

The panel has no button for a curl command that repeats the request. The [TUI](../tui/events.md#send-the-request-again) has one.

---

Previous: [API protection in the web panel](api-protection.md) · Next: [Incidents in the web panel](incidents.md)
