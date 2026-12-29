# AI Advisor and AI chat in the CLI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [CLI tutorial](README.md)

A language model of a company that you choose can look at an event and give its opinion. It is off until an admin turns it on. It only gives advice. The same topic for the [TUI](../tui/ai-advisor-and-chat.md) and the [web panel](../web/ai-advisor-and-chat.md).

- The AI Advisor answers three fixed questions: was this a real visitor, what should I do first, and can this rule start to block?
- The AI chat answers questions in your own words.

> [!IMPORTANT]
> Both send facts about requests to another company. Addresses, domains, names, and values are replaced first, but that works by rules and can miss something, such as a name in a comment. Look at what is sent with `--show-facts` and `--preview`, which send nothing.

## Turn it on

1. Read what each company does with the data:

   ```sh
   rakitra-waf advisor status --companies
   ```

2. Make a separate API key at that company, with a spending limit. For Google Cloud, make a service account with the role Vertex AI User, and download its JSON file.

3. Write the key to a file, and turn the Advisor on:

   ```sh
   rakitra-waf advisor set --provider openai --model gpt-6-luna --key-file key.txt
   ```

4. Test the connection. This sends one fixed sentence and none of your data:

   ```sh
   rakitra-waf advisor test
   ```

5. Delete the key file. The server has its own copy.

## advisor status

Shows whether it is on, which company is asked, and how many questions are left today.

```
rakitra-waf advisor status [OPTIONS]
```

| Argument or option | Default | Meaning |
|---|---|---|
| `--companies` | off | Show all companies that can be chosen. |

```console
$ rakitra-waf advisor status
The AI Advisor is off, and no company is chosen. Nothing is sent.
```

`--companies` lists the companies, their models, and what they promise. The dates say when their pages were read:

```console
$ rakitra-waf advisor status --companies
The AI Advisor is off, and no company is chosen. Nothing is sent.

OpenAI, api.openai.com
  Models    gpt-6.3-astra (not tested), gpt-6.2-sol (not tested), gpt-6.1-terra (not tested), gpt-6-luna (not tested)
  Training  Not used, unless you agree to it at OpenAI
  Kept      Up to 30 days, to find abuse
  Stored    Not stated on that page
  Source    https://developers.openai.com/api/docs/guides/your-data, read on 2026-12-29
Anthropic, api.anthropic.com
  Models    claude-opus-5-6 (not tested), claude-sonnet-5-6 (not tested), claude-haiku-5-5 (not tested)
  Training  Not used without your permission
  Kept      Depends on the model. Claude Opus 5.6 requires 30 days, and flagged text may be kept up to 2 years
  Stored    Not stated on that page
  Source    https://platform.claude.com/docs/en/manage-claude/api-and-data-retention, read on 2026-12-29
Google Cloud, REGION-aiplatform.googleapis.com
  Models    gemini-3.8-flash (not tested), gemini-3.5-flash (not tested)
  Training  Not used without your permission
  Kept      Up to 24 hours in a cache. Google may log requests to find abuse, without saying how long
  Stored    Processed in the region you choose. With "global" it can be anywhere
  Source    https://docs.cloud.google.com/vertex-ai/generative-ai/docs/data-governance, read on 2026-12-29
...
```

"not tested" means that nobody has checked yet how good the answers of this model are here. Only `deepseek-flash` was measured. The [results](../../development/testing.md#ai-advisor) are in the development pages.

DeepSeek does not rule out training with your data, stores it in China, and gives no end date. Check first whether your rules about personal data allow that.

## advisor set

Turns the Advisor on, or changes its settings. What you leave out stays as it is.

```
rakitra-waf advisor set [OPTIONS]
```

| Argument or option | Default | Meaning |
|---|---|---|
| `--provider <PROVIDER>` | not set | The company that offers the model. One of `openai`, `anthropic`, `google` (google Cloud, with Gemini in Vertex AI), `deepseek` |
| `--model <MODEL>` | not set | Name of the model, see `advisor status --companies` |
| `--key-file <KEY_FILE>` | not set | File with the API key, or - to read it from stdin. For Google Cloud the JSON file of a service account. |
| `--region <REGION>` | not set | Google Cloud: where data is processed, e.g. europe-west4. |
| `--project <PROJECT>` | not set | Google Cloud: if not given, the project of the key. |
| `--questions-per-day <QUESTIONS_PER_DAY>` | not set | For everyone together. |
| `--viewers-may-ask <true\|false>` | not set | Whether people with the viewer role may ask. One of `true`, `false` |
| `--send-marked-values <true\|false>` | not set | Send the value that a rule matched, masked. Without it, answers are less certain. One of `true`, `false` |
| `--chat <CHAT>` | not set | The AI chat, where people ask in their own words. `look` lets it read, and never change anything. One of `off`, `look` |
| `--chat-messages-per-day <NUMBER>` | not set | For everyone together. |
| `--chat-messages-per-person <NUMBER>` | not set | Chat messages per day for one person. |
| `--chat-keep-days <DAYS>` | not set | How long people can read their conversations. |
| `--dry-run` | off | Only show the effect. Nothing changes. |
| `--yes` | off | Do not ask for confirmation. |
| `--accept-loosening` | off | With --yes: also accept changes that weaken protection. |

```console
$ rakitra-waf advisor set --provider anthropic --model claude-sonnet --key-file key.txt --dry-run
--- active
+++ new
@@ -110,5 +110,10 @@
 notifications:
   every_block: true
   pause_minutes: 30
+advisor:
+  api_key_file: /var/lib/rakitra-waf/secrets/advisor-3e9744d525170e7e
+  enabled: true
+  model: claude-sonnet
+  provider: anthropic
 exception 2: shop POST /admin/articles/* rules xss-001 in body:content, until 2027-01-28 17:40 UTC
 exception 1: shop GET /checkout rules traversal-001 in query:note, until 2027-01-28 17:40 UTC

This change weakens protection:
- facts about requests, with sensitive data masked, are sent to Anthropic
```

Turning it on counts as a change that weakens protection, because data leaves the server.

More examples:

```sh
# Read the key from another program
pass show openai | rakitra-waf advisor set --provider openai --model gpt-6-luna --key-file - --yes --accept-loosening

# Google Cloud, with a region
rakitra-waf advisor set --provider google --model gemini-3.5-flash --key-file account.json --region europe-west4

# At most 20 questions a day, and viewers may ask too
rakitra-waf advisor set --questions-per-day 20 --viewers-may-ask true

# Do not send the value that a rule matched
rakitra-waf advisor set --send-marked-values false

# Turn on the chat, with limits
rakitra-waf advisor set --chat look --chat-messages-per-day 100 --chat-messages-per-person 20 --chat-keep-days 7
```

You cannot enter another address or a model of your own.

## advisor test

```
rakitra-waf advisor test [OPTIONS]
```

It has no options of its own.

```console
$ rakitra-waf advisor test
OpenAI answered with gpt-6-luna. No data of yours was sent.
```

Before it is set up:

```console
$ rakitra-waf advisor test
Failed: the AI Advisor is not set up. See: rakitra-waf advisor set --help
```

## advisor event

Asks: was this a real visitor?

```
rakitra-waf advisor event [OPTIONS] <ID>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<ID>` | required | ID from the block page, e.g. RKT-7F3A-91C2. |
| `--again` | off | Ask again, also when there is an answer about the same facts. |
| `--sent` | off | Also show everything that the company received. |
| `--show-facts` | off | Only show the facts that would be sent first. Sends nothing. |

First see the facts. This works without a company and a key, and it can help you by itself:

```console
$ rakitra-waf advisor event RKT-6821-082E --show-facts
Nothing was sent. A language model would get to see this:

Fact 1  The request of event 1
    Time: 2026-12-29 17:40 UTC
    Application: application 1
    Result: blocked
    Status that the visitor got: 403
    Visitor: visitor 1
    Method: POST
    Path: /upload
    Score, and from which score it blocks: 10 of 5
    Rule: webshell-001 · File uploads or opens a webshell. · called: Webshells and backdoors
    Rule: upload-001 · File name is a file type that is not allowed. · called: Dangerous uploads
    Body: (without a name) = [text, 158 characters]
    A part of the request could not be read, and is left out
    Header: user-agent = Mozilla/5.0
    Header: accept = */*
    Header: content-length = 235
    Header: content-type = multipart/form-data
    Other headers, only their names: host, x-forwarded-for [hidden]

Fact 2  Similar events: webshell-001, file, /upload
    Since: 2026-12-22 17:40 UTC
    Events, with this one: 1
    Different visitors: 1
    Days with such events: 1
    First: 2026-12-29 17:40 UTC
    Last: 2026-12-29 17:40 UTC
    Visitors among them that also triggered other rules: 1
    Normal requests of these visitors that were recorded: 0 (about 100 of 100 normal requests are recorded)
    What a person decided about them before: attack

Fact 3  Similar events: upload-001, file name file, /upload
    Since: 2026-12-22 17:40 UTC
    Events, with this one: 1
    Different visitors: 1
    Days with such events: 1
    First: 2026-12-29 17:40 UTC
    Last: 2026-12-29 17:40 UTC
    Visitors among them that also triggered other rules: 1
    Normal requests of these visitors that were recorded: 0 (about 100 of 100 normal requests are recorded)
    What a person decided about them before: attack

Fact 4  Other requests of visitor 1
...
```

At the end is a list of who is who. It stays with you:

```
Only you see these names. They are never sent:
    event 1          RKT-6821-082E
    application 1    shop
    visitor 1        203.0.113.9
```

Then ask:

```console
$ rakitra-waf advisor event RKT-6821-082E
OpenAI is thinking… Ctrl+C stops it.
Probably an attack
The visitor uploaded a file that runs commands on the server, after trying several other attacks.

Why
- The file is a small program that runs what the visitor sends. (fact 1)
- The same visitor also tried SQL injection and command injection. (fact 4)

What to do
1. Block this visitor for some time
   Eight attacks came from this address within a minute. (fact 4)
   rakitra-waf access add 203.0.113.9 --expires 7d

Written by a language model. It can be wrong. OpenAI, gpt-6-luna (not tested), asked by alex on 2026-12-30 00:45.

Did this help? rakitra-waf advisor helped RKT-6821-082E yes|no
```

Each reason names the facts it is based on, so you can check it. The commands below the steps are suggestions. Nothing happens until you type them.

When someone asked the same before and the facts did not change, you see the earlier answer. `--again` asks anew. `--sent` also prints everything that the company received.

While it is off:

```console
$ rakitra-waf advisor event RKT-6821-082E
Failed: the AI Advisor is off. An admin can turn it on under Settings
```

## advisor next

Asks: what should I do first? Rakitra WAF makes the list of tasks from the [security check](security-check-and-cluster.md#doctor), likely mistakes, and exceptions that end soon. The model puts them in order and explains them. You get at most five.

```
rakitra-waf advisor next [OPTIONS]
```

| Argument or option | Default | Meaning |
|---|---|---|
| `--again` | off | Ask again, also when nothing new came up. |
| `--sent` | off | Also show everything that the company received. |
| `--show-facts` | off | Only show the facts that would be sent first. Sends nothing. |

```console
$ rakitra-waf advisor next --show-facts
Nothing was sent. A language model would get to see this:

Fact 1  What can be done now, and how urgent it is
    task 1 · soon · Turn on HTTPS · application 1, application 2 · found: No HTTPS
    task 2 · soon · Trust fewer proxies · application 2 · found: Client IP headers can be forged
    task 3 · can wait · Start to block attacks · application 1 · found: Attacks are only recorded

Fact 2  Security check
    medium · application 1 · No HTTPS · This application has no tls section · Passwords and cookies can be read on the network, unless a proxy in front handles HTTPS. · Add tls with acme: true, or your own certificate.
    medium · application 2 · Client IP headers can be forged · trusted_proxies [internal IP address] is very wide · Anyone on that network can claim to be another IP and get past the IP lists. · List only the addresses of the CDN or proxy actually in front of Rakitra WAF.
    medium · application 2 · No HTTPS · This application has no tls section · Passwords and cookies can be read on the network, unless a proxy in front handles HTTPS. · Add tls with acme: true, or your own certificate.
    info · application 1 · Attacks are only recorded · mode: detect · Attacks still reach the application. · See `rakitra-waf readiness`, then change the mode to block.
...
```

A task that you finished later gets the word "done" in the answer.

## advisor ready

Asks: can this rule start to block? The model reads what the rule found so far. It can only be more careful than [`readiness`](replay-and-readiness.md#readiness). When that says that it is too early, so does the Advisor.

```
rakitra-waf advisor ready [OPTIONS] [RULE]
```

| Argument or option | Default | Meaning |
|---|---|---|
| `[RULE]` | optional | ID of a rule that only records, see `readiness` |
| `--app <APP>` | not set | Only this application. |
| `--again` | off | Ask again, also when nothing new was found. |
| `--sent` | off | Also show everything that the company received. |
| `--show-facts` | off | Only show the facts that would be sent first. Sends nothing. |

```sh
rakitra-waf advisor ready body-001
rakitra-waf advisor ready body-001 --app shop
rakitra-waf advisor ready --app blog      # everything in an application that only records
```

For a rule that found nothing yet, nothing is sent. A rule that already blocks is refused:

```console
$ rakitra-waf advisor ready sqli-001 --show-facts
Failed: "sqli-001" is not something that only records
```

## advisor helped

Says whether the last answer helped. This stays on your server and is not sent to the company.

```
rakitra-waf advisor helped [OPTIONS] <ID> <ANSWER>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<ID>` | required | ID of the event or of the rule, app:NAME, or next for: what should I do first? |
| `<ANSWER>` | required | Whether the answer helped you. One of `yes`, `no` |

```console
$ rakitra-waf advisor helped RKT-6821-082E yes
thank you, noted
```

The other forms are `next`, the ID of a rule, and `app:blog`:

```sh
rakitra-waf advisor helped next no
rakitra-waf advisor helped app:blog yes
```

## advisor off

Turns the Advisor and the chat off. The settings and the key stay, so you can turn it on again with `advisor set`.

```
rakitra-waf advisor off [OPTIONS]
```

| Argument or option | Default | Meaning |
|---|---|---|
| `--dry-run` | off | Only show the effect. Nothing changes. |
| `--yes` | off | Do not ask for confirmation. |
| `--accept-loosening` | off | With --yes: also accept changes that weaken protection. |

```sh
rakitra-waf advisor off
```

## chat ask

Asks something in your own words. The model looks things up on this server, and it only sees what your account may see. It cannot change anything.

```
rakitra-waf chat ask [OPTIONS] [TEXT]
```

| Argument or option | Default | Meaning |
|---|---|---|
| `[TEXT]` | optional | E.g. "What did 203.0.113.9 try yesterday?". |
| `--in <ID>` | not set | Go on with this conversation, see `chat list` |
| `--sent` | off | Also show everything that the company received for this message. |
| `--preview` | off | Only show what would be sent of the text. Sends nothing. |

See first what would be sent of your text. Known names and addresses are replaced:

```sh
rakitra-waf chat ask "What did 203.0.113.9 try?" --preview
```

Then ask:

```console
$ rakitra-waf chat ask "Which attacks were not blocked today?"
OpenAI is thinking… Ctrl+C stops it.
Looks at: events that were not blocked
One request got through: a path traversal on /download in shop. (fact 1)

What you could do: open the event and check the logs of shop at that time.

Written by a language model. It can be wrong, and it changed nothing. OpenAI, gpt-6-luna (not tested).
Read it again: rakitra-waf chat show 7
```

A line that starts with "Suggestion of the AI" is not proven by a fact. Without a text, you can ask one question after the other. An empty line ends it:

```sh
rakitra-waf chat ask
```

Go on with an earlier conversation, or see everything that was sent:

```sh
rakitra-waf chat ask "And yesterday?" --in 7
rakitra-waf chat ask "Which rule matches most often?" --sent
```

Do not write personal data, such as the name of a customer. It is not always recognized. No model has been tested with the chat yet.

## chat list

Shows your own conversations. Nobody else can read them, not even an admin.

```
rakitra-waf chat list [OPTIONS]
```

It has no options of its own.

```console
$ rakitra-waf chat list
You have no conversations.
```

With conversations, each line has the ID, the time, whether you can go on, the number of messages, and the first question.

## chat show

```
rakitra-waf chat show [OPTIONS] <ID>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<ID>` | required | ID of the conversation, from `chat list` |
| `--sent` | off | Also show everything that the company received. |

```sh
rakitra-waf chat show 7
rakitra-waf chat show 7 --sent
```

You can go on with a conversation for 24 hours, up to 30 messages. It is deleted after 30 days, or after the number of days in `--chat-keep-days`.

## chat delete

```
rakitra-waf chat delete [OPTIONS] <ID>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<ID>` | required | ID of the conversation, from `chat list` |

```sh
rakitra-waf chat delete 7
```

This deletes it from your server. The company keeps what it received for as long as `advisor status` says.

---

Previous: [Replay and readiness in the CLI](replay-and-readiness.md) · Next: [Users, tokens, and audit in the CLI](users-tokens-and-audit.md)
