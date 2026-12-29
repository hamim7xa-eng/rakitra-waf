// SPDX-License-Identifier: AGPL-3.0-only
//! DeepSeek, through its own API. <https://api-docs.deepseek.com/api/create-chat-completion>

use serde_json::{Value, json};

use super::{
    Account, BROKEN, CUT, Call, MAX_TOKENS, REFUSED, Reply, Safe, Talk, Wire, arguments, functions,
    text,
};

pub(super) struct DeepSeek;

/// Parts of an answer that have to be sent back. Without the thoughts, the next request is refused.
const KEPT: [&str; 4] = ["role", "content", "reasoning_content", "tool_calls"];

impl Wire for DeepSeek {
    fn url(&self, _: &Account) -> String {
        "https://api.deepseek.com/chat/completions".into()
    }

    fn headers(&self, _: &Account, token: &str) -> Vec<(&'static str, String)> {
        vec![("authorization", format!("Bearer {token}"))]
    }

    fn body(&self, talk: &Talk) -> Value {
        let mut messages = vec![json!({ "role": "system", "content": talk.system.as_str() })];
        messages.extend(talk.history.iter().cloned());
        json!({
            "model": talk.account.model,
            "messages": messages,
            "tools": functions(&talk.tools, false),
            "max_tokens": MAX_TOKENS,
            // Someone waits for the answer, and there can be several turns.
            "reasoning_effort": "low",
        })
    }

    fn read(&self, mut answer: Value, history: &mut Vec<Value>) -> Result<Reply, String> {
        let choice = answer.pointer_mut("/choices/0");
        let mut choice = choice.map(Value::take).unwrap_or_default();
        match text(&choice["finish_reason"]) {
            "stop" | "tool_calls" => {}
            "length" => return Err(CUT.into()),
            "content_filter" => return Err(REFUSED.into()),
            _ => return Err(BROKEN.into()),
        }
        let Value::Object(mut message) = choice["message"].take() else {
            return Err(BROKEN.into());
        };
        message.retain(|key, value| KEPT.contains(&key.as_str()) && !value.is_null());
        message.entry("content").or_insert_with(|| json!(""));
        let calls = message.get("tool_calls").and_then(Value::as_array);
        let calls = calls.into_iter().flatten().map(|call| Call {
            id: text(&call["id"]).into(),
            name: text(&call["function"]["name"]).into(),
            input: arguments(&call["function"]["arguments"]),
        });
        let reply = Reply {
            calls: calls.collect(),
            text: text(&message["content"]).into(),
        };
        history.push(Value::Object(message));
        Ok(reply)
    }

    fn say(&self, text: &Safe) -> Value {
        json!({ "role": "user", "content": text.as_str() })
    }

    fn results(&self, results: &[(Call, Safe)]) -> Vec<Value> {
        let result = |(call, text): &(Call, Safe)| json!({ "role": "tool", "tool_call_id": call.id, "content": text.as_str() });
        results.iter().map(result).collect()
    }
}
