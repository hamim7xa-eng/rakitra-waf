# API: AI Advisor and AI chat

[Rakitra WAF documentation](../README.md) › [HTTP API](README.md)

The AI Advisor and the AI chat are off until an admin chooses a company and adds a key. They only read. Names and addresses are replaced before anything is sent. See [AI Advisor and AI chat](../tutorial/web/ai-advisor-and-chat.md) for what they do.

`MODEL_NAME`, `ANSWER_ID`, and `CHAT_ID` are placeholders.

## Get the state

Whether it is on, how it is set up, how many questions are left today, and which companies and models there are.

```
GET /api/v1/advisor
```

Permission: `events:read`.

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/advisor"
```

Example answer, shortened:

```json
{
  "enabled": false,
  "may_ask": true,
  "provider": null,
  "model": "",
  "project": null,
  "region": null,
  "key": false,
  "questions_per_day": 100,
  "questions_left": 100,
  "viewers_may_ask": false,
  "send_marked_values": true,
  "chat": {
    "on": false,
    "mode": "off",
    "may_chat": false,
    "messages_per_day": 200,
    "messages_per_person": 50,
    "messages_left": 50,
    "keep_days": 30
  },
  "providers": [
    {
      "id": "openai",
      "name": "OpenAI",
      "host": "api.openai.com",
      "models": [{"id": "gpt-6.3-astra", "tested": false}, "..."],
      "training": "Not used, unless you agree to it at OpenAI",
      "kept": "Up to 30 days, to find abuse",
      "place": "Not stated on that page",
      "warning": null,
      "source": "https://developers.openai.com/api/docs/guides/your-data",
      "read_on": "2026-12-29"
    },
    {
      "id": "anthropic",
      "name": "Anthropic",
      "host": "api.anthropic.com",
      "models": [{"id": "claude-opus-5-6", "tested": false}, "..."],
      "training": "Not used without your permission",
      "kept": "Depends on the model. Claude Opus 5.6 requires 30 days, and flagged text may be kept up to 2 years",
      "place": "Not stated on that page",
      "warning": null,
      "source": "https://platform.claude.com/docs/en/manage-claude/api-and-data-retention",
      "read_on": "2026-12-29"
    },
    "..."
  ]
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `chat` | object | Settings and state of the AI chat. |
| `chat.keep_days` | number | Days that conversations are kept. |
| `chat.may_chat` | true or false | Whether the person who asks this may chat. |
| `chat.messages_left` | number | For the person who asks this, until midnight, UTC. |
| `chat.messages_per_day` | number | Messages per day for everyone together. |
| `chat.messages_per_person` | number | Messages per day for one person. |
| `chat.mode` | `off` or `look` | `off`, or `look` when the AI chat may read. |
| `chat.on` | true or false | Whether it works: it is turned on, and so is the Advisor. |
| `enabled` | true or false | Whether it is on. |
| `key` | true or false | Whether there is an API key that can be read. |
| `may_ask` | true or false | Whether the person who asks this may ask the Advisor. |
| `model` | text | Name of the model. |
| `project` | text | Only for Google Cloud, and only shown to people who may read the configuration. |
| `provider` | `openai` or `anthropic` or `google_vertex` or `deepseek` | The company that offers the model. |
| `providers` | list of objects | Everyone who can be chosen. |
| `providers[].host` | text | Where the data goes. `REGION` stands for the region that was chosen at Google Cloud. |
| `providers[].id` | `openai` or `anthropic` or `google_vertex` or `deepseek` | ID of this item. |
| `providers[].kept` | text | How long the company keeps what it receives. |
| `providers[].models` | list of objects | Models of this company that can be chosen. |
| `providers[].models[].id` | text | ID of this item. |
| `providers[].models[].tested` | true or false | Whether it passed the tests of the plan. |
| `providers[].name` | text | Name. |
| `providers[].place` | text | Where it is stored. |
| `providers[].read_on` | text | When that was read. |
| `providers[].source` | text | The page of the provider that says so. |
| `providers[].training` | text | Whether it uses what it receives to train models, by its own terms. |
| `providers[].warning` | text | Something that is worse than elsewhere. |
| `questions_left` | number | Until midnight, UTC. |
| `questions_per_day` | number | Questions per day for everyone together. |
| `region` | text | Google Cloud region where data is processed. |
| `send_marked_values` | true or false | Whether the value that a rule matched is sent, masked. |
| `viewers_may_ask` | true or false | Whether people with the viewer role may ask. |

Errors: `401` without a valid token or session, `403` without the permission.

## Change the settings

`key` is the API key of the company. Leave it out to keep the current one. For Google Cloud, it is the content of the JSON file of a service account.

```
POST /api/v1/advisor
```

Permission: `config:write`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `accept_loosening` | true or false | optional | Agrees that data goes to this company. |
| `chat` | object | optional | The AI chat. It stays as it is when this is absent. |
| `chat.keep_days` | number | required | Days that conversations are kept. |
| `chat.messages_per_day` | number | required | For everyone together. |
| `chat.messages_per_person` | number | required | Messages per day for one person. |
| `chat.mode` | `off` or `look` | required | `off`, or `look` to let the AI chat read. |
| `dry_run` | true or false | optional | Only show what would change. |
| `enabled` | true or false | required | Whether the AI Advisor is on. |
| `key` | text | optional | The API key, or the JSON file of a service account. The present one stays when it is absent, but not for another provider. |
| `model` | text | required | Name of the model. |
| `project` | text | optional | Google Cloud project. |
| `provider` | `openai` or `anthropic` or `google_vertex` or `deepseek` | required | The company that offers the model. |
| `questions_per_day` | number | required | Questions per day for everyone together. |
| `region` | text | optional | Google Cloud region where data is processed. |
| `send_marked_values` | true or false | required | Whether the value that a rule matched is sent, masked. |
| `viewers_may_ask` | true or false | required | Whether people with the viewer role may ask. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{
    "enabled": true,
    "provider": "openai",
    "model": "MODEL_NAME",
    "questions_per_day": 100,
    "viewers_may_ask": false,
    "send_marked_values": true,
    "key": "YOUR_API_KEY",
    "dry_run": true
  }' \
  "$WAF/api/v1/advisor"
```

Example answer:

```json
{
  "applied": false,
  "version": null,
  "diff": "--- active\n+++ new\n@@ -116,5 +116,10 @@\n notifications:\n   every_block: true\n   pause_minutes: 30\n+advisor:\n+  api_key_file: /var/lib/rakitra-waf/secrets/advisor-b55d56d7978b863b\n+  enabled: true\n+  model: MODEL_NAME\n+  provider: openai\n exception 2: shop POST /admin/articles/* rules xss-001 in body:content, until 2027-01-28 17:40 UTC\n exception 1: shop GET /checkout rules traversal-001 in query:note, until 2027-01-28 17:40 UTC\n",
  "loosened": ["facts about requests, with sensitive data masked, are sent to OpenAI"],
  "warnings": []
}
```

The answer is a [plan](README.md#plans-and-dry-runs).

Errors: `401` without a valid token or session, `403` without the permission, `409` when the change weakens protection and `accept_loosening` is not `true`, `422` when a value is not valid or the action is not possible now.

## Test the settings

Sends one fixed sentence to the company, and no data of yours. Nothing is saved.

```
POST /api/v1/advisor/test
```

Permission: `config:write`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `accept_loosening` | true or false | optional | Agrees that data goes to this company. |
| `chat` | object | optional | The AI chat. It stays as it is when this is absent. |
| `chat.keep_days` | number | required | Days that conversations are kept. |
| `chat.messages_per_day` | number | required | For everyone together. |
| `chat.messages_per_person` | number | required | Messages per day for one person. |
| `chat.mode` | `off` or `look` | required | `off`, or `look` to let the AI chat read. |
| `dry_run` | true or false | optional | Only show what would change. |
| `enabled` | true or false | required | Whether the AI Advisor is on. |
| `key` | text | optional | The API key, or the JSON file of a service account. The present one stays when it is absent, but not for another provider. |
| `model` | text | required | Name of the model. |
| `project` | text | optional | Google Cloud project. |
| `provider` | `openai` or `anthropic` or `google_vertex` or `deepseek` | required | The company that offers the model. |
| `questions_per_day` | number | required | Questions per day for everyone together. |
| `region` | text | optional | Google Cloud region where data is processed. |
| `send_marked_values` | true or false | required | Whether the value that a rule matched is sent, masked. |
| `viewers_may_ask` | true or false | required | Whether people with the viewer role may ask. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{
    "enabled": true,
    "provider": "openai",
    "model": "MODEL_NAME",
    "questions_per_day": 100,
    "viewers_may_ask": false,
    "send_marked_values": true,
    "key": "YOUR_API_KEY"
  }' \
  "$WAF/api/v1/advisor/test"
```

Example answer:

```json
{"message": "OpenAI answered with MODEL_NAME. No data of yours was sent."}
```

The answer has one field, `message`, with a sentence that says what happened.

Errors: `401` without a valid token or session, `403` without the permission, `409` when the change weakens protection and `accept_loosening` is not `true`, `422` when a value is not valid or the action is not possible now.

## See what would be sent

Shows the facts for a question. Nothing is sent. `names` shows who is who, and stays on your server.

```
POST /api/v1/advisor/facts
```

Permission: `events:read`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `app` | text | optional | An application where no rule blocks, for the question `ready` in place of `rule`. |
| `event` | text | optional | The ID of the event, for the question `event`. |
| `question` | text | required | `event`: was this a real visitor? `next`: what should I do first? `ready`: can this rule start to block?. |
| `rule` | text | optional | The ID of a rule that only records, for the question `ready`. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{"question": "event", "event": "RKT-6821-082E"}' \
  "$WAF/api/v1/advisor/facts"
```

Example answer, shortened:

```json
{
  "facts": [
    {
      "number": 1,
      "about": "The request of event 1",
      "lines": [
        "Time: 2026-12-29 17:40 UTC",
        "Application: application 1",
        "Result: blocked",
        "Status that the visitor got: 403",
        "Visitor: visitor 1",
        "..."
      ]
    },
    {
      "number": 2,
      "about": "Similar events: webshell-001, file, /upload",
      "lines": [
        "Since: 2026-12-22 17:40 UTC",
        "Events, with this one: 1",
        "Different visitors: 1",
        "Days with such events: 1",
        "First: 2026-12-29 17:40 UTC",
        "..."
      ]
    },
    "..."
  ],
  "names": [{"alias": "event 1", "name": "RKT-6821-082E"}, {"alias": "application 1", "name": "shop"}, "..."]
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `facts` | list of objects | The facts, numbered. |
| `facts[].about` | text | What the fact is about. |
| `facts[].lines` | list of texts | The fact in sentences. |
| `facts[].number` | number | An answer points to its facts with this. |
| `names` | list of objects | Who is who. Only for the person who asks, never for a model. |
| `names[].alias` | text | For example `visitor 1`. |
| `names[].name` | text | Name. |

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now.

## Ask a question

`question` is `event`, `next`, or `ready`. The answer comes later: ask for it with the `id` once per second until `state` is no longer `thinking`.

```
POST /api/v1/advisor/ask
```

Permission: `events:read` and `advisor:ask`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `again` | true or false | optional | Ask a model, also when there is an answer about the same facts. |
| `app` | text | optional | An application where no rule blocks, for the question `ready` in place of `rule`. |
| `event` | text | optional | The ID of the event, for the question `event`. |
| `question` | text | required | `event`: was this a real visitor? `next`: what should I do first? `ready`: can this rule start to block?. |
| `rule` | text | optional | The ID of a rule that only records, for the question `ready`. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{"question": "event", "event": "RKT-6821-082E"}' \
  "$WAF/api/v1/advisor/ask"
```

Example answer, shortened:

```json
{
  "id": "8c1f0f5e2b7d",
  "time": 1798566600000,
  "person": "alex@example.com",
  "state": "thinking",
  "question": "event",
  "event": "RKT-6821-082E",
  "rule": null,
  "app": null,
  "provider": "OpenAI",
  "model": "MODEL_NAME",
  "tested": false,
  "looked": [],
  "facts": [
    {
      "number": 1,
      "about": "This event",
      "lines": ["[visitor 1] sent POST /upload to [application 1]. It was blocked with 10 points."]
    },
    "..."
  ],
  "names": [{"alias": "visitor 1", "name": "203.0.113.9"}, {"alias": "application 1", "name": "shop"}],
  "answer": null,
  "error": null,
  "helped": null
}
```

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now, `429` when the limit of the day is reached or your last question is not answered yet.

## Get an answer

```
GET /api/v1/advisor/answers/{id}
```

Permission: `events:read`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes | ID of the item. |

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/advisor/answers/ANSWER_ID"
```

Example answer, shortened:

```json
{
  "id": "8c1f0f5e2b7d",
  "time": 1798566600000,
  "person": "alex@example.com",
  "state": "done",
  "question": "event",
  "event": "RKT-6821-082E",
  "rule": null,
  "app": null,
  "provider": "OpenAI",
  "model": "MODEL_NAME",
  "tested": false,
  "looked": ["Events of this visitor"],
  "facts": [
    {
      "number": 1,
      "about": "This event",
      "lines": ["[visitor 1] sent POST /upload to [application 1]. It was blocked with 10 points."]
    },
    "..."
  ],
  "names": [{"alias": "visitor 1", "name": "203.0.113.9"}, {"alias": "application 1", "name": "shop"}],
  "answer": {
    "verdict": "attack",
    "summary": "This was an attack. The visitor uploaded a file that opens a webshell.",
    "reasons": [{"text": "Two rules matched the uploaded file.", "facts": [1]}],
    "steps": [
      {
        "step": "block_ip",
        "why": "The same visitor sent other attacks.",
        "warning": null,
        "task": null
      }
    ],
    "note": null
  },
  "error": null,
  "helped": null
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `answer` | object | The answer, once there is one. |
| `answer.note` | text | Written by Rakitra WAF, for example why a step is not offered. |
| `answer.reasons` | list of objects | What the answer is based on. |
| `answer.reasons[].facts` | list of numbers | The numbers of the facts it is based on. |
| `answer.reasons[].text` | text | The text. |
| `answer.steps` | list of objects | What to do, step by step. |
| `answer.steps[].step` | text | About an event: `let_through`, `mark_attack`, `block_ip`, `open_setting`, `ask_visitor` or `do_nothing`. What to do first: `open_finding`, `open_app`, `open_mistakes` or `open_readiness`. About a rule: `start_block`, `check_mistakes`, `try_replay` or `keep_recording`. |
| `answer.steps[].task` | object | What to do, for the question `next`. |
| `answer.steps[].warning` | text | Written by Rakitra WAF from its own data, not by the model. |
| `answer.steps[].why` | text | Why this step helps. |
| `answer.summary` | text | The answer in short. |
| `answer.verdict` | text | About an event: `attack`, `visitor` or `unsure`. About a rule: `ready`, `wait` or `unsure`. Empty for the question `next`. |
| `app` | text | Name of the application. |
| `error` | text | What went wrong and what to do, when it failed. |
| `event` | text | The ID of the event it is about, for the question `event`. |
| `facts` | list of objects | What was sent, masked. |
| `facts[].about` | text | What the fact is about. |
| `facts[].lines` | list of texts | The fact in sentences. |
| `facts[].number` | number | An answer points to its facts with this. |
| `helped` | true or false | Whether it helped, if someone said so. |
| `id` | text | ID of this item. |
| `looked` | list of texts | What the model looked at so far. |
| `model` | text | Name of the model. |
| `names` | list of objects | Who is who. Never sent. |
| `names[].alias` | text | For example `visitor 1`. |
| `names[].name` | text | Name. |
| `person` | text | Who asked. |
| `provider` | text | The name of the company. Empty when there was nothing to ask, so that nothing was sent. |
| `question` | text | `event`, `next` or `ready`. |
| `rule` | text | The rule or the application it is about, for the question `ready`. |
| `state` | text | `thinking`, `done`, `failed` or `stopped`. |
| `tested` | true or false | Whether this model passed the tests of the plan. |
| `time` | number | When it happened, in Unix milliseconds. |

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it.

## Stop a question

Nothing more is sent. What was already sent stays with the company.

```
POST /api/v1/advisor/answers/{id}/stop
```

Permission: `events:read`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes | ID of the item. |

```sh
curl -H "Authorization: Bearer $TOKEN" -X POST "$WAF/api/v1/advisor/answers/ANSWER_ID/stop"
```

Example answer, shortened:

```json
{
  "id": "8c1f0f5e2b7d",
  "time": 1798566600000,
  "person": "alex@example.com",
  "state": "stopped",
  "question": "event",
  "event": "RKT-6821-082E",
  "rule": null,
  "app": null,
  "provider": "OpenAI",
  "model": "MODEL_NAME",
  "tested": false,
  "looked": [],
  "facts": [
    {
      "number": 1,
      "about": "This event",
      "lines": ["[visitor 1] sent POST /upload to [application 1]. It was blocked with 10 points."]
    },
    "..."
  ],
  "names": [{"alias": "visitor 1", "name": "203.0.113.9"}, {"alias": "application 1", "name": "shop"}],
  "answer": null,
  "error": null,
  "helped": null
}
```

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `422` when a value is not valid or the action is not possible now.

## Say whether an answer helped

This stays on your server.

```
POST /api/v1/advisor/answers/{id}/feedback
```

Permission: `events:read`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes | ID of the item. |

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `helped` | true or false | required | `true` when the answer helped. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{"helped": true}' \
  "$WAF/api/v1/advisor/answers/ANSWER_ID/feedback"
```

Example answer:

```json
{"message": "thank you, noted"}
```

The answer has one field, `message`, with a sentence that says what happened.

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `422` when a value is not valid or the action is not possible now.

## Get the last answer about an event

The answer is `null` when nobody has asked yet.

```
GET /api/v1/advisor/events/{id}
```

Permission: `events:read`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes | ID of the item. |

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/advisor/events/RKT-6821-082E"
```

Example answer, shortened:

```json
{
  "id": "8c1f0f5e2b7d",
  "time": 1798566600000,
  "person": "alex@example.com",
  "state": "done",
  "question": "event",
  "event": "RKT-6821-082E",
  "rule": null,
  "app": null,
  "provider": "OpenAI",
  "model": "MODEL_NAME",
  "tested": false,
  "looked": ["Events of this visitor"],
  "facts": [
    {
      "number": 1,
      "about": "This event",
      "lines": ["[visitor 1] sent POST /upload to [application 1]. It was blocked with 10 points."]
    },
    "..."
  ],
  "names": [{"alias": "visitor 1", "name": "203.0.113.9"}, {"alias": "application 1", "name": "shop"}],
  "answer": {
    "verdict": "attack",
    "summary": "This was an attack. The visitor uploaded a file that opens a webshell.",
    "reasons": [{"text": "Two rules matched the uploaded file.", "facts": [1]}],
    "steps": [
      {
        "step": "block_ip",
        "why": "The same visitor sent other attacks.",
        "warning": null,
        "task": null
      }
    ],
    "note": null
  },
  "error": null,
  "helped": null
}
```

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it.

## Get the last answer to "What should I do first?"

`null` when nobody has asked yet. The fields are the same as in [Get an answer](#get-an-answer).

```
GET /api/v1/advisor/next
```

Permission: `events:read`.

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/advisor/next"
```

Example answer:

```
null
```

Errors: `401` without a valid token or session, `403` without the permission.

## Get the last answer to "Can this rule start to block?"

Give `rule`, or `app` for an application where no rule blocks.

```
GET /api/v1/advisor/ready
```

Permission: `events:read`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `rule` | query | text | no | ID of a rule that only records. |
| `app` | query | text | no | Only this application. |

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/advisor/ready?rule=body-001"
```

Example answer:

```
null
```

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now.

## Preview a chat message

Shows a message as the company would receive it. Nothing is sent.

```
POST /api/v1/advisor/chat-preview
```

Permission: `advisor:chat`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `chat` | text | optional | The conversation that the message would be a part of. |
| `text` | text | required | The text. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{"text": "What did 203.0.113.9 try? Mail me at alex@example.com"}' \
  "$WAF/api/v1/advisor/chat-preview"
```

Example answer, shortened:

```json
{
  "sent": "What did [visitor 1] try? Mail me at [name 1]",
  "names": [{"alias": "name 1", "name": "alex@example.com"}, {"alias": "name 2", "name": "alex"}, "..."]
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `names` | list of objects | Who is who. Never sent. |
| `names[].alias` | text | For example `visitor 1`. |
| `names[].name` | text | Name. |
| `sent` | text | What would be sent. |

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now.

## List your conversations

Nobody else can see them, not even an admin.

```
GET /api/v1/advisor/chats
```

Permission: `advisor:chat`.

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/advisor/chats"
```

Example answer:

```json
[
  {
    "id": "5d0a2c9b7e31",
    "title": "What did 203.0.113.9 try yesterday?",
    "state": "open",
    "started": 1798566700000,
    "last": 1798566700000,
    "messages": 1
  }
]
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `id` | text | ID of this item. |
| `last` | number | When it was last seen, in Unix milliseconds. |
| `messages` | number | How many messages. |
| `started` | number | When it started, in Unix milliseconds. |
| `state` | text | `open`; `full` after the last message that fits; `ended` after 24 hours; or `locked` when it used something that this person may no longer see. |
| `title` | text | The beginning of the first message. Empty when it is locked. |

Errors: `401` without a valid token or session, `403` without the permission.

## Start a conversation

The answer comes later. Ask for the conversation once per second until the last message is no longer `thinking`.

```
POST /api/v1/advisor/chats
```

Permission: `advisor:chat`.

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `text` | text | required | At most 2,000 characters. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{"text": "What did 203.0.113.9 try yesterday?"}' \
  "$WAF/api/v1/advisor/chats"
```

Example answer:

```json
{
  "id": "5d0a2c9b7e31",
  "title": "What did 203.0.113.9 try yesterday?",
  "state": "open",
  "started": 1798566700000,
  "ends": 1798653100000,
  "room": 19,
  "names": [{"alias": "visitor 1", "name": "203.0.113.9"}],
  "messages": [
    {
      "number": 1,
      "time": 1798566700000,
      "state": "thinking",
      "text": "What did 203.0.113.9 try yesterday?",
      "sent": "What did [visitor 1] try yesterday?",
      "looked": [],
      "facts": [],
      "answer": [],
      "provider": "OpenAI",
      "model": "MODEL_NAME",
      "tested": false,
      "error": null
    }
  ]
}
```

Errors: `401` without a valid token or session, `403` without the permission, `422` when a value is not valid or the action is not possible now, `429` when the limit of the day is reached or your last question is not answered yet.

## Get a conversation

```
GET /api/v1/advisor/chats/{id}
```

Permission: `advisor:chat`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes | ID of the item. |

```sh
curl -H "Authorization: Bearer $TOKEN" "$WAF/api/v1/advisor/chats/CHAT_ID"
```

Example answer:

```json
{
  "id": "5d0a2c9b7e31",
  "title": "What did 203.0.113.9 try yesterday?",
  "state": "open",
  "started": 1798566700000,
  "ends": 1798653100000,
  "room": 19,
  "names": [{"alias": "visitor 1", "name": "203.0.113.9"}],
  "messages": [
    {
      "number": 1,
      "time": 1798566700000,
      "state": "done",
      "text": "What did 203.0.113.9 try yesterday?",
      "sent": "What did [visitor 1] try yesterday?",
      "looked": ["Events of this visitor"],
      "facts": [
        {
          "number": 1,
          "about": "Events of this visitor",
          "lines": ["8 suspicious requests to [application 1], 7 blocked."]
        }
      ],
      "answer": [
        {
          "kind": "found",
          "text": "This visitor sent 8 suspicious requests to shop, and 7 were blocked.",
          "facts": [1],
          "unknown": []
        }
      ],
      "provider": "OpenAI",
      "model": "MODEL_NAME",
      "tested": false,
      "error": null
    }
  ]
}
```

| Field of the answer | Type | Meaning |
|---|---|---|
| `ends` | number | When it can no longer be continued. |
| `id` | text | ID of this item. |
| `messages` | list of objects | The oldest first. |
| `messages[].answer` | list of objects | The answer, once there is one. |
| `messages[].answer[].facts` | list of numbers | The numbers of the facts it is based on. |
| `messages[].answer[].kind` | text | `found`: facts show it. `guess`: the model suspects it. `general`: what is true everywhere, not only on this server. `advice`: what a person could do. |
| `messages[].answer[].text` | text | The text. |
| `messages[].answer[].unknown` | list of texts | Numbers in the text that are not in those facts. The model may have counted them itself. |
| `messages[].error` | text | What went wrong and what to do, when it failed. |
| `messages[].facts` | list of objects | What was sent for this message, masked. The numbers go on during a conversation. |
| `messages[].facts[].about` | text | What the fact is about. |
| `messages[].facts[].lines` | list of texts | The fact in sentences. |
| `messages[].facts[].number` | number | An answer points to its facts with this. |
| `messages[].looked` | list of texts | What the model looked at for this message. |
| `messages[].model` | text | Name of the model. |
| `messages[].number` | number | Counted from 1. |
| `messages[].provider` | text | The company that offers the model. |
| `messages[].sent` | text | The same as it was sent. For people who may only see some applications, it does not show which words are names of something else, but those were replaced too. |
| `messages[].state` | text | `thinking`, `done`, `failed` or `stopped`. |
| `messages[].tested` | true or false | Whether this model passed the tests of the plan. |
| `messages[].text` | text | What the person wrote. Passwords and the like were not stored. |
| `messages[].time` | number | When it happened, in Unix milliseconds. |
| `names` | list of objects | Who is who in the facts. Never sent. |
| `names[].alias` | text | For example `visitor 1`. |
| `names[].name` | text | Name. |
| `room` | number | Messages that still fit. |
| `started` | number | When it started, in Unix milliseconds. |
| `state` | text | `open`, `full` or `ended`. |
| `title` | text | Title. |

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it.

## Send the next message

A conversation can be continued for 24 hours. The earlier messages are sent again each time, masked.

```
POST /api/v1/advisor/chats/{id}
```

Permission: `advisor:chat`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes | ID of the item. |

The body is JSON:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `text` | text | required | At most 2,000 characters. |

```sh
curl -H "Authorization: Bearer $TOKEN" \
  --json '{"text": "Did any of it reach the application?"}' \
  "$WAF/api/v1/advisor/chats/CHAT_ID"
```

Example answer:

```json
{
  "id": "5d0a2c9b7e31",
  "title": "What did 203.0.113.9 try yesterday?",
  "state": "open",
  "started": 1798566700000,
  "ends": 1798653100000,
  "room": 19,
  "names": [{"alias": "visitor 1", "name": "203.0.113.9"}],
  "messages": [
    {
      "number": 1,
      "time": 1798566700000,
      "state": "thinking",
      "text": "What did 203.0.113.9 try yesterday?",
      "sent": "What did [visitor 1] try yesterday?",
      "looked": [],
      "facts": [],
      "answer": [],
      "provider": "OpenAI",
      "model": "MODEL_NAME",
      "tested": false,
      "error": null
    }
  ]
}
```

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `422` when a value is not valid or the action is not possible now, `429` when the limit of the day is reached or your last question is not answered yet.

## Stop an answer

```
POST /api/v1/advisor/chats/{id}/stop
```

Permission: `advisor:chat`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes | ID of the item. |

```sh
curl -H "Authorization: Bearer $TOKEN" -X POST "$WAF/api/v1/advisor/chats/CHAT_ID/stop"
```

Example answer:

```json
{
  "id": "5d0a2c9b7e31",
  "title": "What did 203.0.113.9 try yesterday?",
  "state": "open",
  "started": 1798566700000,
  "ends": 1798653100000,
  "room": 19,
  "names": [{"alias": "visitor 1", "name": "203.0.113.9"}],
  "messages": [
    {
      "number": 1,
      "time": 1798566700000,
      "state": "stopped",
      "text": "What did 203.0.113.9 try yesterday?",
      "sent": "What did [visitor 1] try yesterday?",
      "looked": [],
      "facts": [],
      "answer": [],
      "provider": "OpenAI",
      "model": "MODEL_NAME",
      "tested": false,
      "error": null
    }
  ]
}
```

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `422` when a value is not valid or the action is not possible now.

## Delete a conversation

It is deleted from your server. The company may keep what it received, as its own terms say.

```
POST /api/v1/advisor/chats/{id}/delete
```

Permission: `advisor:chat`.

| Parameter | Where | Type | Needed | Meaning |
|---|---|---|---|---|
| `id` | path | text | yes | ID of the item. |

```sh
curl -H "Authorization: Bearer $TOKEN" -X POST "$WAF/api/v1/advisor/chats/CHAT_ID/delete"
```

Example answer:

```json
{"message": "deleted from this server"}
```

The answer has one field, `message`, with a sentence that says what happened.

Errors: `401` without a valid token or session, `403` without the permission, `404` when there is no such item, or the caller may not see it, `422` when a value is not valid or the action is not possible now.

---

Previous: [API: API schemas](api-schema.md) · Next: [API: integrations](integrations.md)
