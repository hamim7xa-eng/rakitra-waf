# False positives and exceptions in the web panel

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [Web panel tutorial](README.md)

Sometimes an ordinary visitor writes something that looks like an attack. This is called a false positive. The panel finds likely ones, and you let them through with an exception. The same topic for the [CLI](../cli/false-positives-and-exceptions.md) and the [TUI](../tui/false-positives-and-exceptions.md).

## Blocked by mistake?

Choose Activity, Blocked by mistake?. The page has requests from the last 7 days that could be a mistake. Only you can tell. With Application you choose one application, or all.

Each card shows:

| Part | Meaning |
|---|---|
| `Looked like Path traversal, in the "note" parameter` | What was recognized, and where |
| `What a visitor sent` | An example. The marked part is what the rule recognized |
| `Why it may be a mistake` | For example that five visitors sent it, and none of them did anything else that looked wrong. Attackers usually trigger several rules |
| `Is this a real visitor?` | The buttons for your answer |

Ask yourself whether a normal visitor would write this, and choose:

| Button | What it does |
|---|---|
| `Yes, let it through` | [Makes an exception](#let-a-request-through) |
| `No, an attack` | It stays blocked and leaves this list. `Undo` takes it back |
| `See the whole request` | Opens the [event](events.md#open-an-event) |
| `Ask the Advisor` | [A second opinion](ai-advisor-and-chat.md), when the AI Advisor is on |

Only an operator or admin can answer. `Nothing to check` means that no blocked request looks like a mistake. If a visitor says they were blocked, ask for the ID on their block page and search for it under Events.

## Let a request through

Example: customers of the shop write `../` in their delivery note.

1. Choose `Yes, let it through` on the card or on an event.
2. Read what will be let through. `No longer checks` names the rule, `For` the place, and `Only on` the page. Everything else about the request is still checked.
3. If several values were stopped, choose one under `Which value is safe?` Make one exception for each.
4. Under `Why is this safe?`, type `Delivery note may contain ../`. Your team sees this later.
5. Choose a number of days under `For how long?` Then it is checked again. You can give it more time later.
6. Choose `See the effect`. The panel tells how many of the requests of the last 7 days would now get through, and whether some of them were marked as attacks. Attacks in other values and on other pages are still blocked.
7. Choose `Let it through`.

If some requests were marked as attacks, look at them first. Your page may be a target, and then the value is not safe.

## Exceptions

Choose Activity, Exceptions. You see what you decided to let through. Each one covers a single value on a single page, and ends by itself.

| Control | What it does |
|---|---|
| State | `Active` or `Ended` |
| Search exceptions | Finds a page, field, reason, or person |

Each line says which rule is not checked, where, why, who made it, and when it ends. Labels point at the ones to look at:

| Label | Meaning |
|---|---|
| Ends soon | Decide whether visitors still need it |
| Not used | It let nothing through so far. You can probably end it |
| Broad | It covers a whole request or many pages |

| Button | What it does |
|---|---|
| `See the request` | Opens the event that it was made for |
| `More time` | Asks `For how long?` The days count from today, and not from the old end |
| `End now` | The rule checks this value again right away. Requests like the ones that it let through can be blocked again |

The panel makes exceptions from an event. To make one without an event, use the [CLI](../cli/false-positives-and-exceptions.md) or the [TUI](../tui/false-positives-and-exceptions.md#make-an-exception-without-an-event).

An exception that you need forever is better as a setting: see [Exceptions for some pages](applications.md#exceptions-for-some-pages).

---

Previous: [Incidents in the web panel](incidents.md) · Next: [Statistics in the web panel](statistics.md)
