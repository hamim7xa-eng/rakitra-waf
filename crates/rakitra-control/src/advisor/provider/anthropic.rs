// SPDX-License-Identifier: AGPL-3.0-only
//! Anthropic, through the Messages API. <https://platform.claude.com/docs/en/api/messages>

use serde_json::{Value, json};

use super::{Account, BROKEN, CUT, Call, MAX_TOKENS, REFUSED, Reply, Safe, Talk, Tool, Wire, text};

pub(super) struct Anthropic;

/// These can refuse a question about an attack. Anthropic then lets another model of its own answer
/// it. The name of the model that answered is what we show.
const WITH_FALLBACK: [&str; 7] = [
    "claude-fable-5-2",
    "claude-fable-5-1",
    "claude-opus-5-6",
    "claude-opus-5-5",
    "claude-opus-5",
    "claude-sonnet-5-6",
    "claude-sonnet-5-5",
];

impl Wire for Anthropic {
    fn url(&self, _: &Account) -> String {
        "https://api.anthropic.com/v1/messages".into()
    }

    fn headers(&self, account: &Account, token: &str) -> Vec<(&'static str, String)> {
        let mut headers = vec![
            ("x-api-key", token.into()),
            ("anthropic-version", "2026-10-21".into()),
        ];
        if WITH_FALLBACK.contains(&account.model.as_str()) {
            headers.push(("anthropic-beta", "server-side-fallback-2026-07-01".into()));
        }
        headers
    }

    fn body(&self, talk: &Talk) -> Value {
        let tool = |tool: &Tool| {
            json!({
                "name": tool.name, "description": tool.about, "strict": true,
                "input_schema": tool.schema,
            })
        };
        let model = talk.account.model.as_str();
        let mut body = json!({
            "model": model,
            "max_tokens": MAX_TOKENS,
            "system": talk.system.as_str(),
            "messages": talk.history,
            "tools": talk.tools.iter().map(tool).collect::<Vec<_>>(),
            // Each turn repeats the ones before it, which costs less this way.
            "cache_control": { "type": "ephemeral" },
        });
        if WITH_FALLBACK.contains(&model) {
            body["fallbacks"] = json!("default");
        }
        // The oldest model that is still offered does not know this.
        if !model.starts_with("claude-haiku-4") {
            body["output_config"] = json!({ "effort": "medium" });
        }
        body
    }

    fn read(&self, mut answer: Value, history: &mut Vec<Value>) -> Result<Reply, String> {
        match text(&answer["stop_reason"]) {
            "end_turn" | "tool_use" | "stop_sequence" => {}
            "refusal" => return Err(REFUSED.into()),
            "max_tokens" | "model_context_window_exceeded" => return Err(CUT.into()),
            _ => return Err(BROKEN.into()),
        }
        let content = answer["content"].take();
        let mut reply = Reply::default();
        for part in content.as_array().into_iter().flatten() {
            match text(&part["type"]) {
                "tool_use" => reply.calls.push(Call {
                    id: text(&part["id"]).into(),
                    name: text(&part["name"]).into(),
                    input: part["input"].clone(),
                }),
                "text" => reply.text.push_str(text(&part["text"])),
                _ => {}
            }
        }
        // Unchanged, because the thoughts in it are signed.
        history.push(json!({ "role": "assistant", "content": content }));
        Ok(reply)
    }

    fn say(&self, text: &Safe) -> Value {
        json!({ "role": "user", "content": text.as_str() })
    }

    fn results(&self, results: &[(Call, Safe)]) -> Vec<Value> {
        let result = |(call, text): &(Call, Safe)| json!({ "type": "tool_result", "tool_use_id": call.id, "content": text.as_str() });
        let content: Vec<_> = results.iter().map(result).collect();
        vec![json!({ "role": "user", "content": content })]
    }
}
