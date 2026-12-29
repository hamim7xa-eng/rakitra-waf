# AI Advisor and AI chat in the web panel

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [Web panel tutorial](README.md)

A language model of a company that you choose can look at an event and give its opinion, or answer a question in your own words. Both are off until an admin turns them on. They cannot change anything. The same topic for the [CLI](../cli/ai-advisor-and-chat.md) and the [TUI](../tui/ai-advisor-and-chat.md).

## What leaves your server

Nothing is sent before an admin turns this on, and only when someone asks. Then the company receives facts about what was asked, for example what a rule matched and what else this visitor did.

| | |
|---|---|
| Replaced first | Values of parameters and forms, headers, cookies, IPs, domains, application names, people, tokens, and card numbers |
| Sent | The kind of request, which rules matched, the times, and the value that a rule matched, without passwords, email addresses, card numbers, and the like. An admin can turn the last one off |
| In the chat | Also the text that you write, after masking |

> [!IMPORTANT]
> Masking works by rules and can miss something private, such as a name in a comment. Do not write personal data in the chat. Choose `See what is sent` before you ask. That sends nothing.

## Turn it on

You need an account at one of the companies, and you pay that company for each question.

1. Choose Settings, AI Advisor.
2. Choose under `Which company?` The page shows what the company says about training with your data, how long it is kept, and where it is stored, with a link to read it there.
3. At that company, make a separate key for this, and set a spending limit there.
4. Paste the key in `API key`. For Google Cloud, paste the whole content of the JSON file of a service account in `Key of a service account`. The account only needs the role Vertex AI User. Also fill in `Region`, such as `europe-west4`.
5. Choose a Model.
6. Under `What leaves this server`, choose `See an example` to look at what would be sent about your newest event.
7. Choose `Review and save`. Read `What you agree to`, tick `I agree that this data goes to` the company, and apply it.
8. Choose `Test the connection`. This sends one fixed sentence, and no data of yours.

DeepSeek does not rule out training with your data, stores it in China, and gives no end date. Check first whether your rules about personal data allow that.

| Setting | Meaning |
|---|---|
| Use a language model | Turns everything on or off |
| API key | Stored in a file that only the service can read, and never shown again. `Replace the key` takes a new one |
| Model | `(not tested)` means that nobody measured how good its answers are here. `Another model…` lets you type a name |
| Project | Google Cloud only. Empty means the project of the key |
| Questions per day | For everyone together, so that the costs stay under control |
| Viewers may ask too | Otherwise only operators and admins. Everyone only gets answers about what they may see |
| Send the value that a rule matched | When this is off, answers are less certain |
| AI chat | A choice of its own. People ask in their own words |
| Messages per day, For one person | Limits for the chat |
| Keep conversations | Days. Never longer than events are kept |

Only `deepseek-flash` was measured. Read the [results](../../development/testing.md#ai-advisor) before you trust an answer.

## Ask about an event

The part AI Advisor is on every [event](events.md#open-an-event) and on [Blocked by mistake?](false-positives-and-exceptions.md).

1. Choose `See what is sent` if you want to look first. `Who is who` tells which name stands for what. Only you see that part.
2. Choose `Ask the Advisor`. `Stop` ends it while the model is thinking.
3. Read the answer: `Probably an attack`, `Probably a real visitor`, or `Not sure`.
4. Check the reasons under Why. Each one has `fact 1`, `fact 2`, and so on. Select it to see the fact.
5. Under `What to do` are the next steps, each with a button. You still decide and confirm everything yourself.
6. Answer `Did this help?` with Yes or No. This stays on your server.

If a colleague asked the same before, you see that answer with their name. `Ask again` asks anew.

Always decide yourself. A language model can be wrong, and an attacker can write text that tries to mislead it.

## Ask what to do first

On Home and on [Security check](security-check-and-cluster.md), `What should I do first?` looks at the security check, possible mistakes, and rules that can start to block. It says what matters most, in at most five steps. If there is only one thing or nothing to do, Rakitra WAF writes the answer itself and sends nothing.

## Ask if a rule can start to block

On [Ready to block?](replay-and-readiness.md), the Advisor says `It can start to block` or `Better wait`, and why.

## AI chat

Choose AI chat in the menu. This needs the role Operator.

1. Type a question, or choose one of the ideas, such as `Which attacks were not blocked this week?`
2. Choose `See what is sent` to check the text after masking. Nothing is sent by that.
3. Choose `Send`. The chat shows each step that it looks up. `Stop` ends it.
4. Read the answer. `fact 1` opens the fact behind a sentence. A part named `Suggestion of the AI` is an idea and not proven by a fact.
5. Ask the next question, or choose one of the `Ideas for your next question`.

| Button | What it does |
|---|---|
| Top right | Opens the list `Your conversations`, sorted by day |
| `New chat` | Starts a new conversation |
| `Copy` | Copies an answer |
| `See what was sent` | Shows everything that the company received for this answer |
| `Ask again` | Repeats the question |
| Delete, next to a conversation | Deletes it from this server. The company may keep what it received |

Below the text field you see the company and how many messages are left today.

A conversation ends after 24 hours or 30 messages, and is deleted after 30 days or the number in `Keep conversations`. Only you can read your conversations, not even an admin can. `Locked` means that it uses something that you may no longer see. You can only delete it.

The chat only sees what you may see. It answers in the language of your question. No model has been tested with the chat yet, so check important answers.

You can also start from an [incident](incidents.md#open-an-incident) with `Ask about this`.

---

Previous: [Replay and readiness in the web panel](replay-and-readiness.md) · Next: [Users, tokens, and audit in the web panel](users-tokens-and-audit.md)
