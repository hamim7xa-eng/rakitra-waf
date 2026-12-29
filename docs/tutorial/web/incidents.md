# Incidents in the web panel

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [Web panel tutorial](README.md)

An incident puts the suspicious requests of one visitor together, so that you see how far an attack went. Choose Activity, Incidents. The same topic for the [CLI](../cli/incidents.md) and the [TUI](../tui/incidents.md).

## The list

The most serious ones are at the top, at most 200. Each line has the severity, the visitor with the country, how far the attack went, the applications, and how many requests were not blocked.

| Filter | Choices |
|---|---|
| Severity | All, Medium and up, or High and up |
| Time | 24 hours, 7 days, or 30 days |
| Application | One, or all |

## Open an incident

Select a line.

`How far it went` shows the stages. A stage that did not happen says `Not seen`.

| Stage | What the visitor did |
|---|---|
| Looking around | Tried pages that do not exist or files that should not be there |
| Trying to sign in | Guessed passwords |
| Attacking | Sent something that uses a hole, such as SQL injection |
| Planting a program | Tried to leave a program on the server |
| Leaking data | An answer of your application contained something that should stay inside |

`Not blocked` means that the request reached the application. Rakitra WAF cannot see whether the attack worked. Check the log of your application for those requests.

`Timeline` shows the requests in the order in which they happened. Select one to open the event.

| Button | What it does |
|---|---|
| `All events` | Shows the events of this incident in the list |
| `Block this visitor` | Opens the window of [IPs and countries](ips-and-countries.md#block-an-ip-address), filled in |
| `Ask about this` | Starts an [AI chat](ai-advisor-and-chat.md#ai-chat) with the question what happened |
| `← All incidents` | Goes back |

## Make a report

The part Report explains the incident in plain words, with what to do now. You can send it to a colleague, a customer, or your hosting company.

1. Open the incident.
2. Under Report, look at the Language. `Choose another language` opens [Language and time](getting-started.md#language-and-time).
3. Download it as PDF to send or print, as HTML for a browser, or as Markdown to edit.
4. Read it before you send it. It holds IPs and addresses of pages, so share it only with people who may see them.

---

Previous: [Events in the web panel](events.md) · Next: [False positives and exceptions in the web panel](false-positives-and-exceptions.md)
