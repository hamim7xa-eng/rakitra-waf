# Rules in the CLI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [CLI tutorial](README.md)

A rule says what to look for in a request. The commands start with `rakitra-waf rule`. The same topic for the [TUI](../tui/rules.md) and the [web panel](../web/rules.md). All fields and comparisons are in [Rules](../../configuration/rules.md).

## Close a hole with a virtual patch

A security report says that `/report` in your shop has a hole in the parameter `format`. The real fix takes a week. A virtual patch stops the attack until then.

1. Write the rule in a file, `patch.yaml`:

   ```yaml
   id: patch-001
   name: Format parameter on /report
   note: CVE-2026-0001
   when:
     all:
       - { field: path, equals: /report }
       - { field: "param:format", regex: "[^a-z]" }
   action: block
   apps: [shop]
   expires: 2027-01-31
   ```

   It matches when `format` has anything else than the letters a to z.

2. Test it with a bad request and a good one, without installing it:

   ```sh
   rakitra-waf rule test --file patch.yaml --path "/report?format=a%3Bb"
   rakitra-waf rule test --file patch.yaml --path "/report?format=pdf"
   ```

3. Add it. It starts in detect mode:

   ```sh
   rakitra-waf rule add patch.yaml --note CVE-2026-0001
   ```

4. See what it finds:

   ```sh
   rakitra-waf events list --rule patch-001
   ```

5. If only bad requests match, let it block:

   ```sh
   rakitra-waf rule mode patch-001 block
   ```

6. Remove it when your application is fixed, or let it end by itself on the date in `expires`.

## rule list

Shows all rules, in the order in which they run.

```
rakitra-waf rule list [OPTIONS]
```

It has no options of its own.

```console
$ rakitra-waf rule list
sqli-001         ● block     score 5                1  SQL and NoSQL injection
xss-001          ● block     score 5                2  Cross-site scripting
rce-001          ● block     score 5                1  Command and code execution
traversal-001    ● block     score 5                4  Path traversal
ssrf-001         ● block     score 5                0  Server-side request forgery
xxe-001          ● block     score 5                0  XML external entity
ldap-001         ● block     score 5                0  LDAP injection
xpath-001        ● block     score 5                0  XPath injection
crlf-001         ● block     score 5                0  CRLF injection
webshell-001     ● block     score 5                0  Webshells and backdoors
upload-001       ● block     score 5                0  Dangerous uploads
body-001         ◐ detect    score 5                0  Broken body
...
```

The columns are the ID, the mode, what happens on a match, how often it matched in the last 7 days, and the name.

## rule show

Prints one rule, the way it stands in the configuration file.

```
rakitra-waf rule show [OPTIONS] <ID>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<ID>` | required | ID of the rule, from `rule list` |
| `--settings` | off | Show as name=value, as `rule set` accepts. |

```console
$ rakitra-waf rule show patch-001
id: patch-001
name: "Format parameter on /report"
note: CVE-2026-0001
when:
  all:
    - { field: path, equals: /report }
    - { field: "param:format", regex: "[^a-z]" }
action: block
apps: [shop]
expires: "2027-01-31"
```

With `--settings`, you see each setting with the name that [`rule set`](#rule-set) takes:

```console
$ rakitra-waf rule show patch-001 --settings
action=block
apps=["shop"]
detector=null
expires=2027-01-31
id=patch-001
mode=detect
name=Format parameter on /report
note=CVE-2026-0001
score=5
upload=null
when.all=[{"equals":"/report","field":"path"},{"field":"param:format","regex":"[^a-z]"}]
```

You can save a rule to a file, change the `id`, and use it as the start of a new one:

```sh
rakitra-waf rule show patch-001 > new-rule.yaml
```

## rule add

Adds a rule from a file.

```
rakitra-waf rule add [OPTIONS] <FILE>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<FILE>` | required | One rule, written as in the rules section of the configuration file. |
| `--note <NOTE>` | empty | Note for the history. |
| `--dry-run` | off | Only show the effect. Nothing changes. |
| `--yes` | off | Do not ask for confirmation. |

```console
$ rakitra-waf rule add patch.yaml --dry-run
--- active
+++ new
@@ -82,6 +82,16 @@
       field: path
       regex: "(?i)/\\.(?:env|git|svn|hg|aws|ssh|htpasswd|DS_Store)(?:[./]|$)|\\.(?:sql|bak|old|swp)(?:\\.(?:gz|zip))?$"
     apps: [shop]
+  - id: patch-001
+    name: "Format parameter on /report"
+    note: CVE-2026-0001
+    when:
+      all:
+        - { field: path, equals: /report }
+        - { field: "param:format", regex: "[^a-z]" }
+    action: block
+    apps: [shop]
+    expires: "2027-01-31"

 storage:
   path: /var/lib/rakitra-waf/rakitra-waf.db
```

```console
$ rakitra-waf rule add patch.yaml --yes --note CVE-2026-0001
Applied as version 6.
```

The file has one rule, without the word `rules:` above it. A new rule starts in `detect`, and you can also write `mode: off`. A new rule cannot start in `block`, because nobody has seen yet what it matches. The rule goes to the end of the list. One with `action: allow` goes to the top.

## rule set

Changes settings of a rule.

```
rakitra-waf rule set [OPTIONS] <ID> <SETTINGS>...
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<ID>` | required | ID of the rule, from `rule list` |
| `<SETTINGS>...` | required | One or more `name=value` pairs, with the names from `rule show --settings` |
| `--note <NOTE>` | empty | Note for the history. |
| `--accept-loosening` | off | With --yes: also accept changes that weaken protection. |
| `--dry-run` | off | Only show the effect. Nothing changes. |
| `--yes` | off | Do not ask for confirmation. |

```console
$ rakitra-waf rule set patch-001 score=8 expires=2027-03-31 --yes
Applied as version 7.
```

Values are written the same way as in [`app set`](applications.md#app-set):

```sh
rakitra-waf rule set patch-001 apps='["shop","blog"]'
rakitra-waf rule set patch-001 name="Format on /report"
rakitra-waf rule set patch-001 expires=null
```

`expires=null` removes the end date. To write a whole new condition, change the file with [`config apply`](configuration-and-history.md#config-apply).

## rule mode

Switches one rule between `detect`, `block`, and `off`.

```
rakitra-waf rule mode [OPTIONS] <ID> <MODE>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<ID>` | required | ID of the rule, from `rule list` |
| `<MODE>` | required | The new mode. One of `block` (its score or action applies), `detect` (record only), `off` (not checked) |
| `--note <NOTE>` | empty | Note for the history. |
| `--accept-loosening` | off | With --yes: also accept changes that weaken protection. |
| `--dry-run` | off | Only show the effect. Nothing changes. |
| `--yes` | off | Do not ask for confirmation. |

```console
$ rakitra-waf rule mode patch-001 block --yes
Applied as version 8.
```

A rule in `block` only blocks in applications that are in block mode too. Going back weakens protection, so a script has to say so:

```console
$ rakitra-waf rule mode patch-001 detect --yes
Failed: this change weakens protection:
- rule patch-001: mode block becomes detect
Add --accept-loosening if you accept it
```

Do not turn off a whole rule because of one normal request. [Make an exception](false-positives-and-exceptions.md#exception-add) for that one place.

## rule test

Tries a rule on a request that you make up. Nothing is sent to your application, and no event is recorded.

```
rakitra-waf rule test [OPTIONS] [ID]
```

| Argument or option | Default | Meaning |
|---|---|---|
| `[ID]` | optional | ID of an existing rule. |
| `--file <FILE>` | not set | Rule from a YAML file that is not installed yet. |
| `--method <METHOD>` | `GET` | Method of the made-up request. |
| `--path <PATH>` | `/` | Path and query, e.g. "/search?q=a". |
| `--header <HEADER>` | not set | "Name: value", may be repeated. |
| `--body <BODY>` | empty | Body of the made-up request. |
| `--client <CLIENT>` | not set | Client IP address. |

Give either the ID of a rule that exists or `--file`. This tests a rule file:

```console
$ rakitra-waf rule test --file patch.yaml --path "/report?format=a%3Bb"
✓ matches in query:format
  ✓ condition 1
  ✓ condition 2
```

A request that does not match shows which condition failed. The exit code is then 1:

```console
$ rakitra-waf rule test --file patch.yaml --path "/report?format=pdf"
✕ no match
  ✓ condition 1
  ✕ condition 2
```

This tests a built-in rule:

```console
$ rakitra-waf rule test sqli-001 --path "/search?q=%27%20OR%201=1--"
✓ matches in query:q
```

A form that is sent with POST needs its content type, so that the body is read as a form:

```console
$ rakitra-waf rule test xss-001 --method POST --path /comment --header "Content-Type: application/x-www-form-urlencoded" --body "text=<script>alert(1)</script>"
✓ matches in body:text
```

`--client` sets the address of the visitor, for rules with the field `ip`:

```sh
rakitra-waf rule test --file office-only.yaml --path /admin --client 203.0.113.9
```

## rule remove

Deletes a rule.

```
rakitra-waf rule remove [OPTIONS] <ID>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<ID>` | required | ID of the rule, from `rule list` |
| `--accept-loosening` | off | With --yes: also accept changes that weaken protection. |
| `--dry-run` | off | Only show the effect. Nothing changes. |
| `--yes` | off | Do not ask for confirmation. |

```console
$ rakitra-waf rule remove patch-001 --dry-run
--- active
+++ new
@@ -82,18 +82,6 @@
       field: path
       regex: "(?i)/\\.(?:env|git|svn|hg|aws|ssh|htpasswd|DS_Store)(?:[./]|$)|\\.(?:sql|bak|old|swp)(?:\\.(?:gz|zip))?$"
     apps: [shop]
-  - id: patch-001
-    name: "Format parameter on /report"
-    note: CVE-2026-0001
-    when:
-      all:
-        - { field: path, equals: /report }
-        - { field: "param:format", regex: "[^a-z]" }
-    action: block
-    apps: [shop]
-    expires: "2027-03-31"
-    score: 8
-    mode: block

 storage:
   path: /var/lib/rakitra-waf/rakitra-waf.db

This change weakens protection:
- rule patch-001 was removed
```

```sh
rakitra-waf rule remove patch-001 --yes --accept-loosening
```

Without `--accept-loosening`, `--yes` is refused, because a deleted rule protects nothing.

## A different mode on one path

A rule can record on one path and block everywhere else. That is a setting of the application, `endpoints`:

```sh
rakitra-waf app set shop endpoints='[{"path":"/admin/articles/*","methods":["POST"],"rules":{"xss-001":"detect"}}]'
```

This lasts until you change it. For something temporary, use an [exception](false-positives-and-exceptions.md#exception-add), which has an end date. [Endpoints](../../configuration/apps.md#endpoints) has more examples.

---

Previous: [Applications in the CLI](applications.md) · Next: [IPs and countries in the CLI](ips-and-countries.md)
