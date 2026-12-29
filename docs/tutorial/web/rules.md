# Rules in the web panel

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [Web panel tutorial](README.md)

Rules describe what Rakitra WAF looks for in every request. Choose Protection, Rules. The same topic for the [CLI](../cli/rules.md) and the [TUI](../tui/rules.md).

Everyone can see the list. Operators can open a rule, and only admins can change one.

## The page

The page has two parts. `Your own rules` are made for your applications, for example to close a page or a known hole. `Built-in protection` covers the known kinds of attacks.

| Control | What it does |
|---|---|
| `What rules do` | Shows only rules that `Block`, `Only record`, or are `Off` |
| `Search rules` | Searches the name, ID, or CVE |
| `See which can start to block` | Opens [Ready to block?](replay-and-readiness.md) |
| `Close a known hole` | Starts a rule for a hole in your software, also called a virtual patch |
| `Add rule` | Starts an empty rule |
| `Start from an example` | Starts with a rule that is already filled in |

| State | Meaning |
|---|---|
| Block | Acts on what it finds, in applications that are in Protect mode |
| Only record | Writes down what it finds. The request gets through |
| Off | Does nothing, but keeps its settings |

Change the state of a rule in the list or on its page. The panel shows the effect first.

## Make a rule

In this example, `/admin/export` of the shop gives away customer data. You want to refuse every request for it until it is repaired.

1. Choose `Close a known hole`.
2. **Which requests?** Under Conditions, choose Request part `the page address`, Comparison `starts with`, and type the Value `/admin/export`. The line `In words` repeats what you made.
3. **What should happen on a match?** Choose `Block right away`.
4. **Name and place.** Type the Name `Customer export is closed until it is repaired`. Under Applications, choose `shop`.
5. Try it before you save: under `Try it on one request`, type `/admin/export?all=1` as Page address and choose `Try it`. You see `✓ This rule matches`. Then try `/admin/orders`, which must not match.
6. Choose `Start recording`, and then `Apply`. The rule only writes down what it finds.
7. Look at the [events](events.md) after a day. If only wrong requests are there, open the rule and set it to Block.

### Conditions

`Match when` says whether `all of these are true` or `one of these is true`. `Add a condition` adds a line.

| Part of a condition | Choices |
|---|---|
| Request part | Any parameter, Parameter named, The page address, Whole query, Whole body, Header named, Cookie named, Name of an uploaded file, Method, IP of the visitor, Country of the visitor, Network (ASN) of the visitor |
| Name | For a parameter, header, or cookie |
| Comparison | equals, contains, starts with, ends with, matches the pattern (regex), is one of, is greater than, is less than, exists, and the opposite of most of these |
| Value | What to compare with |
| Ignore case | `Admin` and `admin` are the same |

### What happens on a match

| Choice | Meaning |
|---|---|
| Add to the score | Blocks once the score of all rules together is high enough. Best for signs that are not certain. Points is how much it adds. Applications block from 5 points, unless you changed that |
| Block right away | One match is enough. Best when a real visitor never sends this |
| Let it through | Skips every rule that comes after this one. This weakens the protection. For one value that is blocked by mistake, an [exception](false-positives-and-exceptions.md) is safer |

### Name and place

| Field | Meaning |
|---|---|
| Name | Shown in events, so that others understand it later |
| ID | Lowercase letters, numbers, and `-`. It stays the same, because events refer to it |
| CVE, ticket, or reason | Optional |
| Last day | Optional. After this day (UTC) the rule does nothing |
| Applications | None selected means all of them |

### Save

`Start recording` saves the rule so that it only records. `Save, but keep it off` saves it without using it. `Discard` throws it away.

## Examples

`Start from an example` has these. Choose one, change the values, and save it.

| Example | What it does |
|---|---|
| Close a page | Refuses a page that nobody should use |
| Admin pages only from the office | Refuses `/admin` for other IP addresses |
| Admin pages only from one country | Refuses `/admin` for all other countries. Needs a [location database](ips-and-countries.md#install-a-location-database) |
| Refuse a program by its name | Refuses programs with a certain User-Agent, such as `sqlmap` |
| Allow only letters in one parameter | Refuses other characters in one parameter |

## Open a rule

Select a rule in the list. You see its conditions, what it does, and its name. Built-in rules have no conditions that you can change, but you can choose the state, the points, and the applications.

For the rule about dangerous uploads, `Set limits for all uploads` gives more settings: `Largest size (bytes)`, `Only these file types`, and `Never these file types`. Files that could run on a server are always refused.

`Edit as` changes between Form and YAML. In YAML you can write everything that [rules in the configuration](../../configuration/rules.md) allow, also things that the form does not have. If the YAML has a mistake, the page shows the line.

`Delete` removes the rule. To stop it for a while, set it to Off.

## Try a rule on one request

`Try it on one request` on the page of a rule tests a request that you make up. Nothing is sent to your application.

| Field | Example |
|---|---|
| Method | `GET` |
| Page address | `/search?q=1%27%20OR%201=1--` |
| IP of the visitor | Optional |
| Headers | One per line, such as `Content-Type: application/json` |
| Body | `{"id": 1}` |

The answer is `✓ This rule matches` with the place, or `✕ This rule does not match`. For your own conditions you see for each one whether it fits.

To try a rule on all recorded requests at once, use [Try a change](replay-and-readiness.md#try-a-change).

---

Previous: [Applications in the web panel](applications.md) · Next: [IPs and countries in the web panel](ips-and-countries.md)
