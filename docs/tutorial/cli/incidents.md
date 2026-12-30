# Incidents in the CLI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [CLI tutorial](README.md)

An incident puts all events of one visitor together, so you see an attack as one story. The commands start with `rakitra-waf incident`. The same topic for the [TUI](../tui/incidents.md) and the [web panel](../web/incidents.md).

## After an attack

1. See the most serious incidents of the week:

   ```sh
   rakitra-waf incident list --level high --since 7d
   ```

2. Open one, and look at the lines that say "not blocked":

   ```sh
   rakitra-waf incident show INC-F8DF-C00C-F21D
   ```

3. Write a report for the person who asks what happened:

   ```sh
   rakitra-waf incident report INC-F8DF-C00C-F21D --output report.pdf
   ```

4. [Deny the address](ips-and-countries.md#block-someone-who-attacks-you) for a while if you do not know the visitor.

## The five stages

| Stage | What the visitor did |
|---|---|
| Looking around | Searched for files and pages, such as backups |
| Trying to sign in | Tried passwords |
| Attacking | Sent requests that try to make your application do something wrong |
| Planting a program | Tried to upload or open a file that can run on the server |
| Leaking data | A response had data in it that should not leave the server |

An incident ends after 30 quiet minutes, or after 24 hours. An incident is critical or high when something serious was not blocked, or when the visitor got far.

## incident list

```
rakitra-waf incident list [OPTIONS]
```

| Argument or option | Default | Meaning |
|---|---|---|
| `--app <APP>` | not set | Only this application. |
| `--client <CLIENT>` | not set | IP address of the visitor. |
| `--level <LEVEL>` | not set | Only this level and what is more serious. One of `critical`, `high`, `medium`, `low` |
| `--since <SINCE>` | `7d` | Time range, e.g. 12h or 7d. |
| `--limit <LIMIT>` | `50` | Largest number of incidents to show. |

```console
$ rakitra-waf incident list
2026-12-30 00:40 +07:00  INC-F8DF-C00C-F21D  High      203.0.113.9  shop  Attacking > Planting a program  8 events, 1 not blocked
2026-12-30 00:40 +07:00  INC-9814-231B-2929  High      192.0.2.24  shop  Attacking  1 event, not blocked
2026-12-30 00:40 +07:00  INC-75F0-8265-5E6C  High      192.0.2.23  shop  Attacking  1 event, not blocked
2026-12-30 00:40 +07:00  INC-3221-FBED-FB52  High      192.0.2.22  shop  Attacking  1 event, not blocked
2026-12-30 00:40 +07:00  INC-B09A-8256-7C6D  High      192.0.2.21  shop  Attacking  1 event, not blocked
2026-12-30 00:40 +07:00  INC-353D-6BA4-16BA  High      127.0.0.1  blog, shop  Attacking  7 events, 7 not blocked
```

The columns are the last time, the ID, the level, the visitor, the applications, the stages, and the number of events. "8 events, 1 not blocked" means that one request reached your application.

`--level medium` also shows what is more serious, so `medium`, `high`, and `critical`.

## incident show

Shows the stages and the timeline of one incident.

```
rakitra-waf incident show [OPTIONS] <ID>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<ID>` | required | E.g. INC-7F3A-91C2-04BD. |

```console
$ rakitra-waf incident show INC-F8DF-C00C-F21D
INC-F8DF-C00C-F21D  High
Visitor       203.0.113.9
Applications  shop
Time          2026-12-30 00:40 +07:00 to 2026-12-30 00:40 +07:00
Total         8 events, 1 not blocked

Stages
  Attacking           7 events, 1 not blocked
  Planting a program  1 event, blocked

Timeline
  2026-12-30 00:40 +07:00  ◐ not blocked  Path traversal           shop  GET /download  RKT-15CC-2900
  2026-12-30 00:40 +07:00  ✕ blocked      Path traversal  2 times  shop  GET /.env  RKT-7BC1-3ADB
  2026-12-30 00:40 +07:00  ✕ blocked      SQL injection  2 times   shop  GET /search  RKT-2F52-B997
  2026-12-30 00:40 +07:00  ✕ blocked      Command injection        shop  GET /ping  RKT-75F5-23C0
  2026-12-30 00:40 +07:00  ✕ blocked      XSS                      shop  GET /search  RKT-A88C-9FB2
  2026-12-30 00:40 +07:00  ✕ blocked      Webshell                 shop  POST /upload  RKT-6821-082E

Report: rakitra-waf incident report INC-F8DF-C00C-F21D --output report.pdf
```

Similar requests are put on one line, such as "Path traversal 2 times". The ID at the end is the first event of the line. Open it with [`events show`](events.md#events-show).

## incident report

Writes a report for people who do not use Rakitra WAF. It says in plain words what happened, what it means, and what to do now.

```
rakitra-waf incident report [OPTIONS] --output <OUTPUT> <ID>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<ID>` | required | E.g. INC-7F3A-91C2-04BD. |
| `-o, --output <OUTPUT>` | required | A new file, or - for stdout. |
| `--format <FORMAT>` | not set | Taken from the name of the file when absent. One of `pdf`, `html`, `md` |

```console
$ rakitra-waf incident report INC-F8DF-C00C-F21D --output report.pdf
✓ Report written to report.pdf
```

The end of the file name decides the format: `.pdf`, `.html`, or `.md`. With `--output -`, name the format yourself:

```sh
rakitra-waf incident report INC-F8DF-C00C-F21D --output - --format md
```

The report starts like this:

```
# Incident report INC-F8DF-C00C-F21D

**Severity: High**

...

On 30 December 2026, a visitor sent 8 suspicious requests to shop at 00:40.
Rakitra WAF blocked 7 of them. It recorded the other one but let it through.
```

Reports from the CLI are in English. The [web panel](../web/incidents.md) can also write them in Indonesian, Chinese, Russian, and Hindi. Times are in your time zone, or the one of `--time-zone`, and the report names the zone.

A report contains the address of the visitor. Share it only with people who may see that.

## What an incident cannot tell

- "Not blocked" means that the request reached your application. Rakitra WAF cannot see whether the attack worked. Look in the logs of the application.
- People who share an address, for example in an office, can become one incident. An attacker who changes address becomes several.
- Your own rules are shown as "Other", because Rakitra WAF does not know which stage they belong to.
- PDF files have the letters of the language of the report and of Western Europe. Other letters become `?`. Use HTML or Markdown to keep them.

---

Previous: [Events in the CLI](events.md) · Next: [False positives and exceptions in the CLI](false-positives-and-exceptions.md)
