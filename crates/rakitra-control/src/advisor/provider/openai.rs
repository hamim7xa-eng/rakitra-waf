// SPDX-License-Identifier: AGPL-3.0-only
//! OpenAI, through the Responses API.
//! <https://developers.openai.com/api/docs/guides/function-calling>

use serde_json::{Value, json};

use super::{
    Account, BROKEN, CUT, Call, MAX_TOKENS, REFUSED, Reply, Safe, Talk, Wire, arguments, functions,
    text,
};

pub(super) struct OpenAi;

impl Wire for OpenAi {
    fn url(&self, _: &Account) -> String {
        "https://api.openai.com/v1/responses".into()
    }

    fn headers(&self, _: &Account, token: &str) -> Vec<(&'static str, String)> {
        vec![("authorization", format!("Bearer {token}"))]
    }

    fn body(&self, talk: &Talk) -> Value {
        json!({
            "model": talk.account.model,
            "instructions": talk.system.as_str(),
            "input": talk.history,
            "tools": functions(&talk.tools, true),
            "max_output_tokens": MAX_TOKENS,
            // Nothing is kept for later, so the thoughts come back to us and are sent along.
            "store": false,
            "include": ["reasoning.encrypted_content"],
        })
    }

    fn read(&self, mut answer: Value, history: &mut Vec<Value>) -> Result<Reply, String> {
        match text(&answer["status"]) {
            "completed" => {}
            "incomplete" if text(&answer["incomplete_details"]["reason"]) == "content_filter" => {
                return Err(REFUSED.into());
            }
            "incomplete" => return Err(CUT.into()),
            _ => return Err(BROKEN.into()),
        }
        let Value::Array(items) = answer["output"].take() else {
            return Err(BROKEN.into());
        };
        let mut reply = Reply::default();
        for item in &items {
            match text(&item["type"]) {
                "function_call" => reply.calls.push(Call {
                    id: text(&item["call_id"]).into(),
                    name: text(&item["name"]).into(),
                    input: arguments(&item["arguments"]),
                }),
                "message" => {
                    for part in item["content"].as_array().into_iter().flatten() {
                        if text(&part["type"]) == "refusal" {
                            return Err(REFUSED.into());
                        }
                        reply.text.push_str(text(&part["text"]));
                    }
                }
                _ => {}
            }
        }
        history.extend(items);
        Ok(reply)
    }

    fn say(&self, text: &Safe) -> Value {
        json!({ "role": "user", "content": text.as_str() })
    }

    fn results(&self, results: &[(Call, Safe)]) -> Vec<Value> {
        let result = |(call, text): &(Call, Safe)| {
            json!({
                "type": "function_call_output", "call_id": call.id, "output": text.as_str(),
            })
        };
        results.iter().map(result).collect()
    }
}
