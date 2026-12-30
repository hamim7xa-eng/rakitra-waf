# API protection in the TUI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [TUI tutorial](README.md)

The rules stop what looks dangerous. API protection also stops what is unknown: you approve a list of what your API is used for, and everything else can be blocked. Press `4`, then Tab twice. The same topic for the [CLI](../cli/api-protection.md) and the [web panel](../web/api-protection.md).

Use it for an application that is only an API. For a normal website it is not needed, and `○ Not used` is fine.

## The list

```text
─ Protection ───────────────────────────────────────────────────────────────────────────────────────────
  Rules   IPs and countries  [API protection]  Ready to block?   Try a change   Rule packages
 The rules stop what looks dangerous. This also stops what is unknown: you approve a list of what your
 API is used for, and everything else can be blocked.

   APPLICATION               WHAT IS NOT ON THE LIST
   blog                      ○ Not used
 > shop                      ◐ Learning: 4 addresses in 11 requests

 Wait until every part of your app was used, usually a few days. Then press Enter to check the list.
 It starts again when the service restarts.

 [Enter] check the list  [d] turn off  [o] use an OpenAPI file  [s] all settings  [?] help
```

| Text in the second column | Meaning |
|---|---|
| `○ Not used` | The other rules protect this application |
| `◐ Learning, nothing seen yet` | Waiting for the first request |
| `◐ Learning: 4 addresses in 11 requests` | It remembers what your application is used for |
| `◐ Is only recorded` | There is a list. What is not on it is recorded |
| `● Is blocked` | There is a list. What is not on it is refused |
| `○ Paused, the list is kept` | There is a list, but it is not used now |

The keys change with the state:

| Key | When | What it does |
|---|---|---|
| `n` | Not used | Starts learning |
| `n` | There is a list | Learns again, for a new version of your API |
| Enter | Learning | Checks the list that was learned |
| Enter | There is a list | Shows the list |
| `b` | Only recorded | Starts to block |
| `m` | Blocked | Goes back to only recording |
| `v` | There is a list | Shows the requests that did not fit |
| `d` | Learning, or there is a list | Stops using it |
| `o` | Always | [Uses an OpenAPI file](#use-an-openapi-file) |
| `s` | Always | Opens [all settings](#all-settings) |

## From learning to blocking

1. Press `4`, then Tab twice. Select `shop` and press `n`. Press Enter to approve.
2. Use your app as you normally do, or let your visitors do it. Wait until every part was used. That is usually a few days. Learning starts again when the service restarts.
3. Come back, select `shop`, and press Enter:

   ```text
   ─ Protection › Addresses of shop ───────────────────────────────────────────────────────────────────────
    Does your app really use all of these? Leave out what you do not know, because an attacker may have
    asked for it.

          METHOD  ADDRESS                                                                        SEEN
    > [x] GET     /                                                                                      2
      [x] GET     /api/orders                                                                            3
      [x] POST    /api/orders                                                                            3
      [x] GET     /api/products/{id1}                                                                    3

    Nothing is sent with it.

    [space] leave out/keep  [A] all/none  [Enter] approve the list  [Esc] back  [?] help
   ```

4. Go through the list. Leave out what you do not know with space, because an attacker may have asked for it. `A` selects all or none. The line below says what can be sent with an address, such as `Can be sent with it: id, name (required)`.
5. Press Enter, read the change, and press Enter again. What is not on the list is now recorded.
6. After a few days, press `v` to see what did not fit. If those are real uses of your app, press `n` to learn again.
7. When only strange requests are left, press `b`.

| Column | Meaning |
|---|---|
| `[x]` | On the list. `[ ]` is left out |
| METHOD | GET, POST, and so on |
| ADDRESS | The path. `{id1}` stands for a value that is different each time |
| SEEN | How many requests asked for it |

If you see `Nothing is blocked yet, because the application itself is not in Protect mode`, change the [protection of the application](applications.md#change-the-protection) too.

## Use an OpenAPI file

If you already have a description of your API, you do not need to learn it. Export it as JSON. Press `o`, type the path of the file on this computer, and press Enter. You then check the list in the same way.

## All settings

`s` opens the tab API protection of the application. You reach the same tab from Applications.

```text
─ Applications › shop ──────────────────────────────────────────────────────────────────────────────────
 ‹  Connection   HTTPS   Detection   Limits and logins   Bots  [API protection]  Sign-in gate  ›

 > List of allowed addresses      < On >
     Mode                         < Detect >
     Learn from traffic           < Yes >
     File with the list           -
   GraphQL                        < Off >
   gRPC                           < Off >
   WebSocket messages             < Off >

 For an application that is only an API: what is not on the list stands out. Easier under Protection,
 API protection.

 [←→] change  [Enter] edit  [v] who would be blocked  [s] save  [e] edit as text  [?] help
```

| Setting | Meaning |
|---|---|
| List of allowed addresses | On or Off |
| Mode, below the list | Detect only records what is not on the list. Protect refuses it |
| Learn from traffic | Remembers addresses and fields of requests that your application answered well |
| File with the list | On the server. Filled in when you approve a list. It can also be your own OpenAPI file. Without a file, nothing is compared |
| GraphQL | Refuses queries that are so deep or large that they would overload your application |
| Mode, below GraphQL | Detect, Protect, or Off |
| Address of GraphQL | Such as `/graphql` |
| Levels | How deep a query may be nested |
| Complexity | How much a query may ask for in total |
| Queries per request | How many queries may be sent together |
| Allow introspection | Lets tools ask for a list of everything in your API. Attackers use that too, so turn it off for a public website |
| gRPC | The contents of gRPC messages are always inspected. Turn this on to also check which methods are called |
| Mode, below gRPC | Detect, Protect, or Off |
| Descriptor file | A `.protoset` file on the server that describes your service. With it, methods that do not exist are refused |
| WebSocket messages | Also inspects the messages after a WebSocket connection was made |
| Largest message | A larger message is not accepted |

Example: refuse GraphQL queries deeper than 8 levels. Set GraphQL to On, select Levels, press Enter, type `8`, and press Enter. Set the Mode below GraphQL to Protect, press `s`, and press Enter.

---

Previous: [Bots, limits, and gate in the TUI](bots-limits-and-gate.md) · Next: [Events in the TUI](events.md)
