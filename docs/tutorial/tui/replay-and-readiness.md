# Replay and readiness in the TUI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [TUI tutorial](README.md)

Two screens help you to block without refusing real visitors. `Ready to block?` tells which rules can start. `Try a change` shows what a change would have done to recorded requests. Both are under `4` Protection. The same topic for the [CLI](../cli/replay-and-readiness.md) and the [web panel](../web/replay-and-readiness.md).

## Ready to block?

Press `4`, then Tab three times.

```text
─ Protection ───────────────────────────────────────────────────────────────────────────────────────────────────────
  Rules   IPs and countries   API protection  [Ready to block?]  Try a change   Rule packages
 Some rules only record. This page tells when it is safe to let them block, so that no real visitor is turned
 away by mistake.

   APPLICATION                    RULE                                           CAN IT BLOCK?              FOUND
 > blog                           SQL and NoSQL injection                        ◐ Still collecting               0
   blog                           Cross-site scripting                           ◐ Still collecting               0
   blog                           Command and code execution                     ◐ Still collecting               0
   blog                           Path traversal                                 ◐ Still collecting               1
   blog                           Server-side request forgery                    ◐ Still collecting               0
   blog                           XML external entity                            ◐ Still collecting               0
   blog                           LDAP injection                                 ◐ Still collecting               0
   blog                           XPath injection                                ◐ Still collecting               0
   blog                           CRLF injection                                 ◐ Still collecting               0
   blog                           Webshells and backdoors                        ◐ Still collecting               0
   blog                           Dangerous uploads                              ◐ Still collecting               0
   blog                           Broken body                                    ◐ Still collecting               0
   blog                           Secret and backup files                        ◐ Still collecting               1
   blog                           wp-config.php copies and debug logs            ◐ Still collecting               1
 ...
 [b] start to block  [i] AI Advisor  [Enter] open rule  [a] open application  [/] search  [?] help
```

The list has every rule that does not block yet, because the rule only records or because the application is not in Protect mode.

| Text | Meaning |
|---|---|
| `✓ Safe to start` | Enough days and requests, and no likely mistakes |
| `⚑ Check the mistakes first` | It may have found real visitors. Look at [Blocked by mistake?](false-positives-and-exceptions.md) first |
| `◐ Still collecting` | Not enough days or requests to judge yet |

FOUND is how often the rule matched. The lines below the list say what is still missing. By default, a rule needs 7 days and 1000 requests.

| Key | What it does |
|---|---|
| `b` | [Starts to block](#start-to-block) |
| `i` | Asks the [AI Advisor](ai-advisor-and-chat.md) whether it is safe |
| Enter | Opens the rule |
| `a` | Opens the application |
| `/` | Searches the list |

## Start to block

Select a line with `✓` and press `b`. Read the change and press Enter.

Look at the last line above the keys first. If it says that the application itself only records, `b` switches the whole application to Protect, and not only this rule.

After that, look at the [events](events.md) more often for a few days. If a real visitor is refused, [let the request through](false-positives-and-exceptions.md#let-a-request-through).

## Try a change

Press `4`, then Tab four times. Nothing reaches your applications, and no visitor notices.

```text
─ Protection ───────────────────────────────────────────────────────────────────────────────────────────────────────
  Rules   IPs and countries   API protection   Ready to block?  [Try a change]  Rule packages
 See who would be blocked before it is real. The change is tried on requests that were recorded earlier.
 Nothing reaches your applications, and no visitor notices.

 > What to try    < Block with every rule that only records >
   File
   Application    < All >
   From the last  24h

 For a single rule, open it under Rules and press r.

 [Enter] fill in  [Tab] switch tab  [?] help
```

Press Enter to go into the form.

| Field | Meaning |
|---|---|
| What to try | `Block with every rule that only records`, `The configuration, changed in your editor first`, or `Another configuration from a file` |
| File | Only for the last choice. The path of a whole configuration in YAML |
| Application | One, or All |
| From the last | How far back to look, such as `24h` or `7d` |

Example: what happens when you make the shop stricter?

1. Press Enter, and choose `The configuration, changed in your editor first` with `→`.
2. Press Enter. Your editor opens with the settings that are in use.
3. Change `threshold: 5` to `threshold: 4` at `shop`. Save the file and close the editor.
4. Read the result.
5. Press `a` to use this configuration, or Esc to forget it.

To try a single rule, [open it](rules.md#see-who-would-be-blocked) and press `r`. To try a draft of one application, press [`v`](applications.md#who-would-be-blocked) there.

## Read the result

```text
─ Protection › Rule sqli-001 › If sqli-001 blocked ─────────────────────────────────────────────────────
   Checked        68 of 68 recordings
   Now blocked    0
   Now allowed    0
   Now flagged    0
   No longer hit  0
   Unchanged      68

 [↑↓] scroll  [Esc] back  [?] help
```

| Line | Meaning |
|---|---|
| Checked | How many of the recordings were tested |
| Now blocked | Passed before, and would be refused |
| Now allowed | Refused or recorded before, and would pass |
| Now flagged | Would be recorded, and was not before |
| No longer hit | Was recorded, and matches no rule now |
| Unchanged | Same result |

If something changes, examples of the requests follow. A line such as `xss-001  4 → 3` says how often a rule matched before and after.

Not all normal requests are recorded, only 10% by default. `Now blocked 0` is a good sign, and still no proof. You can [record more](data-and-privacy.md) for some time before a big change.

---

Previous: [Statistics in the TUI](statistics.md) · Next: [AI Advisor and AI chat in the TUI](ai-advisor-and-chat.md)
