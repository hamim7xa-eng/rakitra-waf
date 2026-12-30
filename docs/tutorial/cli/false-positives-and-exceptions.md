# False positives and exceptions in the CLI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [CLI tutorial](README.md)

A false positive is a normal request that a rule took for an attack. An exception lets it through. The same topic for the [TUI](../tui/false-positives-and-exceptions.md) and the [web panel](../web/false-positives-and-exceptions.md).

## Let a normal request through

Customers of the shop write delivery notes such as `../gate left side/..`. The rule for path traversal matches them.

1. See the list of likely mistakes:

   ```sh
   rakitra-waf false-positive list
   ```

2. Open the example and make sure that it is normal:

   ```sh
   rakitra-waf events show RKT-B31C-CCF1
   ```

3. Look at what an exception would change:

   ```sh
   rakitra-waf exception add --event RKT-B31C-CCF1 --expires 7d --reason "Delivery note contains ../" --dry-run
   ```

4. If only normal requests are let through, make it. Leave out `--dry-run` and answer `y`.

5. Tell your developers. When the application or the rule is improved, the exception can end.

## false-positive list

Shows groups of events that are probably mistakes. A group is one rule that matches in one place of one application. It gets on the list when several visitors match there and never do anything else that is suspicious.

```
rakitra-waf false-positive list [OPTIONS]
```

It has no options of its own.

```console
$ rakitra-waf false-positive list
shop  GET /checkout  traversal-001 in query:note
  events: 4, IPs: 4, last 2026-12-30 00:40 +07:00
  Reason   4 of 4 IPs never triggered any other rule
  Example  RKT-E083-40BE
```

"4 of 4 IPs never triggered any other rule" is why the group is here. The ID after "Example" is an event of the group.

## false-positive report

Puts the group of an event on the list, for example after a customer called. It does not change what is blocked.

```
rakitra-waf false-positive report [OPTIONS] <ID>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<ID>` | required | ID of the event, e.g. `RKT-B31C-CCF1` |

```console
$ rakitra-waf false-positive report RKT-B31C-CCF1
This group was added to the false positive list.
```

The reason in the list then says `reported by a user`.

## false-positive dismiss

Says that the group is an attack. It leaves the list and does not come back by itself. [Readiness](replay-and-readiness.md#readiness) does not count it as a mistake either.

```
rakitra-waf false-positive dismiss [OPTIONS] <ID>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<ID>` | required | ID of any event of the group, e.g. `RKT-B31C-CCF1` |

```console
$ rakitra-waf false-positive dismiss RKT-6821-082E
This group is marked as an attack.
```

If you change your mind, use `false-positive report` on the same event.

## exception list

```
rakitra-waf exception list [OPTIONS]
```

| Argument or option | Default | Meaning |
|---|---|---|
| `--all` | off | Include expired and revoked ones. |

```console
$ rakitra-waf exception list
3  ● active  shop  all methods /import
  Rules   sqli-001 in whole request
  Reason  Data import tonight
  Owner   alex (uid 1000)
  Until   2026-12-30 12:40 +07:00
  Uses    0
2  ● active  shop  POST /admin/articles/*
  Rules   xss-001 in body:content
  Reason  Editors write HTML
  Owner   alex (uid 1000)
  Until   2027-01-29 00:40 +07:00
  Uses    0
1  ● active  shop  GET /checkout
  Rules   traversal-001 in query:note
  Reason  Delivery note contains ../
  Owner   alex (uid 1000)
  Until   2027-01-06 00:40 +07:00
  Uses    0
```

"Uses" counts how often the exception let something through. One that stays at 0 is probably not needed.

`--all` also shows the ones that ended. They are kept so that you can see later what was allowed, and why:

```console
$ rakitra-waf exception list --all
3  ○ revoked  shop  all methods /import
  Rules   sqli-001 in whole request
  Reason  Data import tonight
  Owner   alex (uid 1000)
  Until   2026-12-30 12:40 +07:00
  Uses    0
2  ● active  shop  POST /admin/articles/*
...
```

## exception add

Creates an exception. The easy way is to start from an event. The application, path, method, rules, and place are then taken from it.

```
rakitra-waf exception add [OPTIONS] --expires <EXPIRES> --reason <REASON>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `--event <EVENT>` | not set | Take the scope from this event. |
| `--app <APP>` | not set | Name of the application. Needed without `--event` |
| `--path <PATH>` | not set | An exact path, or a prefix ending with *. |
| `--method <METHOD>` | not set | May be repeated. |
| `--rule <RULE>` | not set | Rule ID, may be repeated. |
| `--location <LOCATION>` | not set | One value to skip, e.g. query:id or body:address. |
| `--whole-request` | off | Turn the rules off for the whole request on this path. |
| `--expires <EXPIRES>` | required | How long it lasts, e.g. 12h or 7d. |
| `--reason <REASON>` | required | Why the exception is needed. Shown in the list and in the audit log. |
| `--dry-run` | off | Only show the effect. Nothing changes. |
| `--yes` | off | Do not ask for confirmation. |

```console
$ rakitra-waf exception add --event RKT-B31C-CCF1 --expires 7d --reason "Delivery note contains ../" --dry-run
shop  GET /checkout
  Rules   traversal-001 in query:note
  Reason  Delivery note contains ../
  Owner   alex (uid 1000)
  Until   2027-01-06 00:40 +07:00

Effect on the last 7 days of recordings
  Checked        25 of 25 recordings
  Now blocked    0
  Now allowed    4
  Now flagged    0
  No longer hit  0
  Unchanged      21
  traversal-001  11 → 7
  ✓ now allowed  shop  GET /checkout  traversal-001 (query:note)
  ✓ now allowed  shop  GET /checkout  traversal-001 (query:note)
  ✓ now allowed  shop  GET /checkout  traversal-001 (query:note)
  ✓ now allowed  shop  GET /checkout  traversal-001 (query:note)
```

The second half shows what would have happened to recorded requests. Here 4 requests would be allowed, all to `/checkout`. If you see a request here that is an attack, the exception is too wide.

```console
$ rakitra-waf exception add --event RKT-B31C-CCF1 --expires 7d --reason "Delivery note contains ../" --yes
Exception 1 is active until 2027-01-06 00:40 +07:00.
```

You can also write the scope yourself. This lets editors save articles with HTML in the field `content`:

```console
$ rakitra-waf exception add --app shop --path "/admin/articles/*" --method POST --rule xss-001 --location body:content --expires 30d --reason "Editors write HTML" --yes
Exception 2 is active until 2027-01-29 00:40 +07:00.
```

The places that `--location` takes are the same as in [`events list`](events.md#events-list): `query:NAME`, `body:NAME`, `header:NAME`, `cookie:NAME`, and `path`.

`--whole-request` turns the rules off for everything in the request. That is wide, so keep it short:

```console
$ rakitra-waf exception add --app shop --path /import --rule sqli-001 --whole-request --expires 12h --reason "Data import tonight" --yes
Warning: broad scope: the rules are off for the whole request on this path
Exception 3 is active until 2026-12-30 12:40 +07:00.
```

`--expires` and `--reason` are always needed.

## exception extend

Changes the end date. The time counts from now, so it can also make an exception shorter.

```
rakitra-waf exception extend [OPTIONS] --expires <EXPIRES> <ID>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<ID>` | required | Number of the exception, from `exception list` |
| `--expires <EXPIRES>` | required | How long it lasts from now, e.g. `7d` |

```console
$ rakitra-waf exception extend 1 --expires 30d
Exception 1 is valid until 2027-01-29 00:40 +07:00.
```

## exception revoke

Ends an exception now.

```
rakitra-waf exception revoke [OPTIONS] <ID>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<ID>` | required | Number of the exception, from `exception list` |

```console
$ rakitra-waf exception revoke 3
Exception 3 revoked.
```

```console
$ rakitra-waf exception revoke 99
Failed: there is no active exception with number 99
```

---

Previous: [Incidents in the CLI](incidents.md) · Next: [Statistics in the CLI](statistics.md)
