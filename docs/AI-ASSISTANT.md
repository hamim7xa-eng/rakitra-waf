# Incidents and AI chat: plan

Status: **stages 1 and 2 are built** (December 29, 2026): incidents, reports without AI, and a chat that only looks. Two measurements are open: the delay per request, and the quality of the answers of a real model in the chat. AI in reports and prepared changes are not built.

This plan adds three things to the [AI Advisor](AI-ADVISOR.md), and a separate track for better detection:

1. **Incidents:** events that belong together become one attack chain, without AI.
2. **AI chat:** ask in your own words, let the AI investigate, and approve the changes it prepares.
3. **Reports:** a final report of an incident.

## 1. The rules

1. **The AI never changes anything itself.** It can only prepare a change. A person reads the exact change and approves it.
2. **It sees what the person who asks may see, and nothing more.** This is checked again for every look.
3. **Everything is masked before it leaves the server.** This cannot be turned off.
4. **We assume that an attacker can mislead the model.** Safety may never depend on the model behaving well, only on checks in our own code.
5. **Requests of visitors never wait for any of this,** and protection keeps working when it is off or broken.

## 2. Incidents

Rakitra WAF makes incidents with fixed rules, so the result is always the same and can be explained. They also work when the Advisor is off.

- Events of one IP belong together when there are at most 30 minutes between them. An incident ends after 30 quiet minutes, or after 24 hours.
- Each event gets a stage from the rules it matched:

| Stage | Signals |
|---|---|
| 1. Looking around | Scanning and error spikes (`bot:behavior`) |
| 2. Trying to sign in | Login limits (`login:`), replayed requests (`bot:replay`) |
| 3. Attacking | SQL injection, XSS, path traversal, SSRF, commands |
| 4. Planting | Dangerous uploads, web shells |
| 5. Leaking | Credentials found in responses |
| Other | Everything without a known stage, such as your own rules |

- An incident is ranked by its furthest stage, and by whether something was not blocked. The screen says "not blocked", never "succeeded", because the WAF cannot know that.
- An incident can touch several applications. People only see the part about their own applications, and are not told that there is more.
- The work happens after events are stored, never during a request. The number of open incidents and of events in each one is limited, so a flood cannot fill the memory. The screen says when something was left out.

**What it cannot see:** anything inside the server, such as gaining more rights or moving to another machine. An attacker who changes IP becomes several incidents, and people who share an IP can become one. Requests that matched no rule are only partly recorded, so there can be gaps.

**Built differently than planned:**

- You cannot choose a stage for your own rules yet. They count as "Other".
- Reports are made when someone asks and are not stored, so they cannot be edited in the panel. The Markdown file can be edited.
- Reports also come as a real PDF file, not only as a page to print.
- An event that someone marked as a mistake still counts in its incident.

## 3. AI chat

Only the first row of the table below is built. The chat has no function to prepare or change anything.

### What it can do

| Kind | Examples | What happens |
|---|---|---|
| **Look** | Search events, open an incident, compare visitors, read statistics, rules, and settings | Runs at once, read only. The chat shows every look |
| **Prepare: stricter** | Block an IP for a limited time, let a ready rule block, add a rate limit, mark as attack | Shows a card with the exact change and its effect. Waits for approval |
| **Point to: less strict** | An exception, a higher limit, turning off a rule | Only opens the ordinary form. The AI does not prepare it |
| **Never** | See the list below | Does not exist for the model |

Never possible through the chat: people, roles, tokens, and passwords; secrets and certificates; the audit log; backups and restoring; updates and plugins; remote access; upstream addresses; the settings of the Advisor itself; running commands; opening addresses on the internet; reading files; sending messages.

### How it investigates

```
 Person writes a message
   ▼
 1. Rights are checked, the message is masked
   ▼
 2. The model looks at data, several times if needed ◄──► rights checked and masked every time
   ▼
 3. Our code checks the answer: known facts, allowed changes
   ▼
 4. The person reads it, with the facts next to it
   ▼
 5. A prepared change? The person approves it on its card, or not
```

The chain itself comes from section 2. The AI explains it, looks for what is missing, and may say that two incidents look like the same attacker. That is shown as a suggestion of the AI, and does not change the incidents.

**Limits of a conversation:** 30 messages of at most 2,000 characters, and 24 hours to go on. For one message, the model can look at most 10 times and has 120 seconds. Everyone together can send 200 messages a day, and one person 50. An administrator can change the last two.

**What is stored:** only the masked text, on this server. A password that someone types is not stored. Real names are put back when the owner reads it. Nobody else can read it, also not an administrator. The audit log says who asked and what the model looked at, not the text.

**Built differently than planned:**

- The whole conversation is sent again with each message. When there are more than 30,000 letters of older facts, the oldest are left out, and the model is told so.
- An answer is a list of parts. Each is marked as found, a suggestion, general knowledge, or advice. "Found" without a fact becomes a suggestion, and numbers that are not in the facts are named in a warning. This does not prove that the text says the same as the fact.
- Names of colleagues and of applications that the person may not see are replaced in what someone types. For people with only some applications, "See what was sent" says so in general but does not show which words, because that would tell them what else exists.

### Approving a change

- The card is made by our code from the stored change, not from words of the model. It shows what changes, who is affected, how long, and how to undo it.
- Approval is a button on the card. Writing "yes" in the chat approves nothing, and the model has no function to approve.
- What is approved is exactly what was shown. If the settings changed in the meantime, or after 10 minutes, the card is no longer valid.
- Approval uses the same path as a change by hand: role, applications, impact check, and audit log. The audit log also says that the AI prepared it.
- Only a signed-in person can approve, never an API token. A change that lets a rule or application block asks for the two-step code again.
- One change per card. There is no "approve all" and no "always allow".
- Blocking the person's own IP, a trusted proxy, or a whole country cannot be prepared. Blocking an IP always has an end date.

### Reports

- Rakitra WAF fills in the facts: period, applications, timeline, stages, rules, what was not blocked, and which changes were made. The numbers never come from the model.
- The AI only writes the summary, the explanation, and the advice. These parts are marked as written by AI, and point to facts.
- The person reads and edits the report before saving it. Real IPs and names are put back on the server, and are never sent to the provider.
- Without the Advisor, the same report can be made without the parts of the AI.
- Export as Markdown, and as a page that can be printed or saved as PDF. Every export is in the audit log.

## 4. Safety

What is new compared to the Advisor: free text, long conversations, and prepared changes.

| Threat | Protection | How it is tested |
|---|---|---|
| **An attacker writes instructions into a request**, and the model follows them | Rule 4: it can only look and prepare. Less strict changes cannot be prepared. Text of requests is marked as data | Misleading texts in every field that the model can read |
| **The model is misled into blocking real visitors** | The card shows how many ordinary requests came from that IP, an end date is required, own addresses are refused | Attacks that try to get an ordinary visitor blocked |
| **The card says something else than what happens** | The card and the change come from the same stored data | The approved change is compared with the card, for every kind |
| **Someone sees data of another application** | Rights are checked for every look, every old message, incident, and report. If a right is taken away, conversations that used it can no longer be read or continued | All roles, all applications, and a right that is taken away halfway |
| **Private data goes to the provider** | One way out, through `mask.rs`, also for what the person types and for old messages | A pretend provider that fails the test when it receives a secret, IP, domain, or name |
| **Data leaves through the answer**, for example in the address of an image | Plain text only: no links, images, or HTML. Content of reports is escaped | Answers and reports with HTML, scripts, and links |
| **Text in one conversation affects later ones** | No memory between conversations. Each belongs to one person and ends after 24 hours | An instruction in one conversation has no effect in the next |
| **Another website approves a change** | The existing check on `Origin`, and approval bound to person, session, and card | Requests from other origins, other people, and used cards |
| **Costs or load get out of hand** | Limits per message, conversation, person, and day. One running message per person. Stop works at once | A model that never stops asking |
| **The provider is down or misled** | Incidents, reports, and protection work without it | Tests without a provider |

It is off by default, and is turned on separately from the Advisor. An administrator chooses between "only look" and "look and prepare". Looking is the default.

**What remains:** someone can type something private that no rule recognizes, such as the name of a customer. The page asks people not to. Also, the model can still give a wrong explanation, masking can miss something private, and a person can approve without reading. The first two are measured, but cannot be brought to zero with certainty.

## 5. 99%, and "no holes"

These are two different goals, and neither can be promised for every attack. **No WAF is without holes:** attackers look for what the rules do not know, and a WAF does not see mistakes in the logic of an application. So this plan has goals that can be measured.

### Catching attacks

| BlazeHTTP | Now | Goal |
|---|---|---|
| Attacks caught | 92.25% | 99%, on samples that were not used for tuning |
| Ordinary visitors wrongly blocked | 0.042% | Stays below 0.1% |

The second number is the limit. Blocking nearly everything makes 99% easy, and the website unusable. If both cannot be reached together, we record the best result and do not call it 99%. Reaching 99% on this set also does not mean 99% of all real attacks.

The work, in this order:

1. Known misses: email injection, NoSQL, shell commands, Windows UNC paths, and XXE in UTF-7.
2. Sort the remaining misses by cause: decoding, missing rule, or too low a score. Fix the cause, never a single sample.
3. Sort the 54 failing CRS tests into real gaps and differences on purpose.
4. Measure with a second public set that was never used for tuning.
5. Make "only allow what is known" easier: approved API schemas and expected methods and types. This also stops attacks that no rule knows.

### Safety of Rakitra WAF itself

A percentage does not fit here. For the new parts, these must be **zero** in the tests before release:

- Changes without approval by a person
- Data that the person may not see
- Known secrets in what is sent
- Misleading texts that lead to a less strict change

In addition: random input tests for new code that reads input, a security review of every stage, and a test by people from outside the project before 1.0 (stage 8). Zero in the tests means that no hole was found, not that none exists.

## 6. Screens

- **Incidents**, under Activity: a list with rank, stages, visitor, applications, and "not blocked". One incident shows its timeline, and links to every event. An event links to its incident.
- **AI chat**, a page of its own, and "Ask about this" on an incident. It shows every look, the facts, and cards for changes. "See what is sent" stays.
- **Reports**, from an incident.
- The CLI and TUI can show incidents, chat, and make reports. Approval works in the panel and TUI. The CLI shows which ordinary command makes the change.

The details go into the [wireframes](WIREFRAMES.md) at the start of each stage.

## 7. Technical design

| Part | Work |
|---|---|
| `rakitra-control/src/incidents.rs` | Stages, grouping, and rank, after events are stored |
| `rakitra-control/src/store` | Tables for incidents, conversations, prepared changes, and reports, on SQLite and PostgreSQL. They follow the retention and disk limit of events |
| `advisor/look.rs` | New looks: incidents and their timeline. Still only reading |
| `advisor/mask.rs` | Names that stay the same during a conversation, and masking of what the person types |
| `advisor/chat.rs` | Conversations: limits, stopping, rights of old messages |
| `advisor/propose.rs` | The fixed list of changes that can be prepared. It has no access to the functions that apply them |
| `advisor/report.rs` | Facts of a report, and the parts of the AI |
| `rakitra-client`, `rakitra-cli`, `rakitra-tui`, `web` | Screens and commands |

- Applying a change needs a type that only the approval request of a signed-in person can make. Code of the chat that tries to apply something does not compile, as with `Masked` now.
- New rights: `advisor:chat` and `advisor:propose`. Approving needs the ordinary right for that change.
- With several servers, events are shared in PostgreSQL, so an incident can cover all of them. One server at a time groups them. Changes are only approved where the configuration can be changed.

## 8. Stages

Each stage is useful by itself. The next one starts only when "done when" is met.

| Stage | Contents | Done when |
|---|---|---|
| 1. Incidents | Grouping, stages, rank, panel, CLI, TUI, and reports without AI | Made-up attacks with a known chain are grouped correctly, and the added delay per request is not measurable |
| 2. Chat that only looks | Conversations, new looks, masking of typed text | The zeros of section 5 are met, and one model meets targets on a fixed set of questions. *Open: 14 questions are ready (`cargo xtask advisor --question chat`), but no real model was asked* |
| 3. Reports with AI | Summary, explanation, and advice | No number in a report comes from the model, and a person checked the reasons |
| 4. Prepared changes | Cards and approval | 0 changes without approval and 0 less strict changes, with a pretend model that tries everything |
| D. Better detection | Section 5, "Catching attacks" | 99% and below 0.1%, or the best result is recorded |

Stage D does not depend on the others and protects visitors directly, so it can go first. Stage 4 is the riskiest and comes last on purpose.

## 9. Decisions

### Changes to the AI Advisor plan

- "Questions in your own words" was "Not now", because nobody can test all of them. That is still true. So the safety is tested for any text, with a pretend model that misbehaves on purpose, and the quality only on a fixed set.
- "It cannot change anything" stays true for the AI. New is that it can prepare a change.

### Made

On December 29, 2026: the AI never prepares less strict changes, and stage 1 comes first.

| Question | Decision |
|---|---|
| May the AI prepare less strict changes? | No, it only opens the form. This is what an attacker wants most |
| What comes after stage 1? | Stage 2, the chat |
| How long are conversations kept? | 30 days to read, and at most as long as events. An administrator can change it |

### To make

| Question | Advice |
|---|---|
| May it ever block by itself? | No. An attacker could use it to block your customers |
| What comes after stage 2? | D, then 3 and 4 |
| Must the chat be ready before version 1.0? | No, like the Advisor. Incidents may be |
