# API protection in the web panel

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [Web panel tutorial](README.md)

The rules stop what looks dangerous. API protection also stops what is unknown: you approve a list of what your API is used for, and everything else can be blocked. Choose Protection, API protection. The same topic for the [CLI](../cli/api-protection.md) and the [TUI](../tui/api-protection.md).

Use this for an application that is only an API, such as `api.example.com`. For a website with normal pages you can skip it: every page that is missing from the list would be blocked too.

An operator can look. Only an admin can change it.

## From learning to blocking

Each application has a card with three steps: Learn, Check the list, and Guard.

1. **Learn.** Choose `Start learning`, and then `Apply`. Rakitra WAF watches which addresses and fields are used. It remembers names, not values. Use your app as you normally do, or wait for your visitors. The card then says `Found 4 addresses in 11 requests`.
2. Wait until every part of your app was used, usually a few days. Learning starts again when the service restarts.
3. **Check the list.** Choose `Check the list`. You see every address that answered normally, with the names of what can be sent with it. `, always needed` means that a field was in every request. A part between `{ }` can be anything, for example the number of an order.
4. Untick what does not belong to your API. An attacker may have asked for it. `Search the addresses` helps with a long list.
5. Choose `Approve 4`, and then `Apply`.
6. **Guard.** The card says `◐ Only records what is not on the list`. If requests did not fit in the last 24 hours, choose `Look at them`.
7. Are those real uses of your app? Choose `Learn again`. Are they strange? Then choose `Start to block`.

| Text on the card | Meaning |
|---|---|
| Not used | Fine for a normal website. The other rules protect it |
| Waiting for the first request | It learns, and nothing was seen yet |
| `● Blocks what is not on the list` | Everything else is refused |
| `◐ Only records what is not on the list` | Everything else is written down |
| `○ Paused. The list is kept, but not used` | It is off for now |
| `⚠ Nothing is blocked yet, because the application itself is not in Protect mode.` | Change the [protection](applications.md#change-the-protection) of the application too |

| Button | What it does |
|---|---|
| `See the list` | Shows the approved addresses. Untick one to take it off, and choose `Keep` |
| `Only record` | Stops blocking, and goes on recording |
| `Learn again` | Makes a new list, for a new version of your API |
| `Turn off` | Stops using the address list |
| `Upload an OpenAPI file` | [Uses a description that you already have](#use-an-openapi-file) |
| `All settings` | Opens the section API protection of the application |

## Use an OpenAPI file

If you already have an OpenAPI description of your API, you do not need to learn. Export it as JSON, choose `Upload an OpenAPI file`, and check the list in the same way.

## All settings

The section API protection of an application has everything together. The card shows under `Also checked` which of the last three are on.

| Part | Setting | Meaning |
|---|---|---|
| List of allowed addresses | Mode | Detect only records what is not on the list. Protect refuses it |
| | Learn from traffic | Remembers addresses and fields of requests that your application answered well |
| | File with the list, on the server | Filled in when you approve a list. It can also be your own OpenAPI file. Without a file, nothing is compared |
| GraphQL | | Refuses queries that are so deep or large that they would overload your application |
| | Address of GraphQL | Such as `/graphql` |
| | Levels | How deep a query may be nested |
| | Complexity | How much a query may ask for in total |
| | Queries per request | How many may be sent together |
| | Allow introspection | Lets tools ask for a list of everything in your API. Attackers use that too, so turn it off for a public website |
| gRPC | | The contents of messages are always inspected. Turn this on to also check which methods are called |
| | Descriptor file on the server (.protoset) | Describes your service. With it, methods that do not exist are refused |
| WebSocket messages | | Also inspects the messages after a WebSocket connection was made |
| | Largest message | A larger message is not accepted |

Example: refuse GraphQL queries deeper than 8 levels. Open the application, choose API protection, turn on GraphQL, type `8` in Levels, and leave Mode at Detect for a few days. Then choose Protect.

---

Previous: [Bots, limits, and gate in the web panel](bots-limits-and-gate.md) · Next: [Events in the web panel](events.md)
