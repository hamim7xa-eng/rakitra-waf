# Rules in the TUI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [TUI tutorial](README.md)

Rules describe what Rakitra WAF looks for in every request. Press `4` to see them. The same topic for the [CLI](../cli/rules.md) and the [web panel](../web/rules.md).

## The list

```text
─ Protection ───────────────────────────────────────────────────────────────────────────────────────────────────────
 [Rules]  IPs and countries   API protection   Ready to block?   Try a change   Rule packages
 What Rakitra WAF looks for in every request. A rule can block what it finds, or only record it.

   RULE                                                      WHEN IT MATCHES FOUND 7D  ID
 > SQL and NoSQL injection                                   ● Block                 3 sqli-001
   Cross-site scripting                                      ● Block                 4 xss-001
   Command and code execution                                ● Block                 2 rce-001
   Path traversal                                            ● Block                12 traversal-001
   Server-side request forgery                               ● Block                 0 ssrf-001
   XML external entity                                       ● Block                 0 xxe-001
   LDAP injection                                            ● Block                 0 ldap-001
   XPath injection                                           ● Block                 0 xpath-001
   CRLF injection                                            ● Block                 0 crlf-001
   Webshells and backdoors                                   ● Block                 1 webshell-001
   Dangerous uploads                                         ● Block                 1 upload-001
   Broken body                                               ◐ Only record           0 body-001
   Secret and backup files                                   ◐ Only record           1 blog-secret-files
   wp-config.php copies and debug logs                       ◐ Only record           1 blog-wp-config
   PHP run from the upload folder                            ◐ Only record           0 blog-wp-upload-php
   Internal WordPress PHP opened directly                    ◐ Only record           0 blog-wp-includes
   XML-RPC, often used to guess passwords                    ◐ Only record           0 blog-wp-xmlrpc
   Username lookup through ?author=                          ◐ Only record           0 blog-wp-author
   Secret and backup files                                   ◐ Only record           3 shop-secret-files

 Stops commands that would read or change your database. Adds 5 to the score.

 [Enter] open  [n] new  [i] import  [m] block or record  [space] on/off  [d] delete  [/] search  [?] help
```

| Column | Meaning |
|---|---|
| RULE | What the rule stops |
| WHEN IT MATCHES | `● Block` refuses the request in applications that are in Protect mode. `◐ Only record` never refuses anything. `○ Off` does nothing |
| FOUND 7D | How often it matched in the last 7 days |
| ID | The short name, which you also see on events |

Below the list you read what the selected rule is for, how many points it adds, and for which applications it works.

| Key | What it does |
|---|---|
| Enter | [Opens the rule](#open-a-rule) |
| `n` | [Makes a new rule](#make-a-rule) in your editor |
| `i` | [Imports a rule](#import-a-rule) from a file |
| `m` | [Changes what happens when it matches](#block-or-only-record) |
| Space | Turns the rule off. Pressed on a rule that is off, it lets the rule record again |
| `d` | [Deletes the rule](#delete-a-rule) |
| `/` | Searches the list |

## Make a rule

A rule of your own can close a hole in your application until you have repaired it. In this example, `/admin/export` of the shop gives away customer data, and you want to refuse every request for it.

1. Press `4`, then `n`. Your editor opens with an example:

   ```yaml
   # Save and close the editor. The changes are shown for review before they are applied.
   id: patch-001
   name: Block access to the example path
   mode: detect
   action: score
   score: 5
   when:
     field: path
     starts_with: /example
   ```

2. Change it to this:

   ```yaml
   id: shop-export
   name: Customer export is closed until it is repaired
   mode: detect
   action: score
   score: 5
   when:
     field: path
     starts_with: /admin/export
   apps: [shop]
   ```

3. Save the file and close the editor. If there is a mistake, a window shows the line. Press Enter to correct it.
4. Read what is added, and press Enter.
5. [Test the rule](#test-a-rule), then press `m` and choose Block.

[Rules in the configuration](../../configuration/rules.md) explains every field and condition, with more examples.

## Import a rule

Press `i` and type the path of a YAML file on this computer. The file holds one rule, written like the example above. The TUI shows what is added and asks for approval.

## Open a rule

Press Enter on a rule.

```text
─ Protection › Rule sqli-001 ───────────────────────────────────────────────────────────────────────────
 Name          SQL and NoSQL injection
 Looks for     SQL injection
 When it finds ● Block
 Then          Adds 5 to the score.

 Stops commands that would read or change your database.

 id: sqli-001
 name: "SQL and NoSQL injection"
 detector: sql_injection
 mode: block

 [e] edit in $EDITOR  [m] block or record  [t] test  [r] who would be blocked  [d] delete  [?] help
```

The upper part says in words what the rule does. Below it is the rule as it is written in the configuration.

| Key | What it does |
|---|---|
| `e` | Opens the rule in your editor. You can change everything except the `id` |
| `m` | Changes what happens when it matches |
| `t` | [Tests the rule](#test-a-rule) on a request that you make up |
| `r` | Shows [who would be blocked](#see-who-would-be-blocked) |
| `d` | Deletes the rule |
| Esc | Goes back |

`rule sqli-001` in the [command palette](keys-and-commands.md#the-command-palette) opens a rule from any screen.

## Block or only record

Press `m` in the list or on an open rule.

```text
┌ Rule sqli-001 ───────────────────────────────────────────────────────────┐
│ > When it matches  < Block >                                             │
│                                                                          │
│ "Only record" blocks nobody. It shows what the rule would find.          │
│                                                                          │
└──────────────────────────────────────────────────────────────────────────┘
[↑↓] move between fields  [←→] change choice  [Enter] next  [Esc] cancel
```

| Choice | Meaning |
|---|---|
| Only record | It blocks nobody and shows what it would find |
| Block | It counts for blocking, in every application that is in Protect mode |
| Off | It does nothing |

Choose with `←` and `→`, press Enter, read the change, and press Enter again. A step to a softer mode weakens protection, so you type the ID of the rule first.

To use another mode on one page only, make an [exception for a page](applications.md#detection) in the application.

## Test a rule

Open a rule and press `t`. The test uses a request that you make up. It is not sent anywhere.

```text
┌ Test sqli-001 ───────────────────────────────────────────────────────────┐
│ Try the rule on a request that you make up. It is not sent anywhere.     │
│                                                                          │
│ > Method   GET                                                           │
│   Address  /                                                             │
│   Header                                                                 │
│   Body                                                                   │
│   IP                                                                     │
│                                                                          │
│                                                                          │
└──────────────────────────────────────────────────────────────────────────┘
[↑↓] move between fields  [←→] change choice  [Enter] next  [Esc] cancel
```

| Field | What to type | Example |
|---|---|---|
| Method | The HTTP method | `GET` |
| Address | The page and what follows | `/search?q=1%27%20OR%201=1--` |
| Header | One header, written as `Name: value` | `User-Agent: sqlmap` |
| Body | The body of the request | `{"id": 1}` |
| IP | Address of the visitor. Optional | `203.0.113.9` |

Press Enter to test:

```text
┌ Test result ─────────────────────────────────────────────────────────────────────────────────┐
│ ✓ Matches in query:q                                                                         │
└──────────────────────────────────────────────────────────────────────────────────────────────┘
[Esc] edit request
```

`✓ Matches in query:q` means that the rule found something in the parameter `q`. `✕ Does not match` means that it found nothing. For a rule with conditions of its own, you also see which conditions hold. Esc goes back to the form, so that you can try another request.

Test two requests: one that the rule must stop, and a normal one that must get through.

## See who would be blocked

Open a rule and press `r`. The TUI goes through the recorded requests as if this rule blocked.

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

`Now blocked 0` means that no recorded request would be refused that was let through before. [Replay](replay-and-readiness.md#read-the-result) explains the other lines.

## Delete a rule

Press `d` in the list or on an open rule. Read the change, type the ID of the rule, and press Enter. If you only want to stop it for a while, turn it off with space.

---

Previous: [Applications in the TUI](applications.md) · Next: [IPs and countries in the TUI](ips-and-countries.md)
