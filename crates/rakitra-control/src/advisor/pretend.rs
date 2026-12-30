// SPDX-License-Identifier: AGPL-3.0-only
//! A server that behaves like the providers, for tests. It keeps everything it receives.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use rakitra_rules::AdvisorProvider;
use serde_json::{Value, json};
use tokio::net::TcpListener;

pub(super) struct Received {
    pub path: String,
    pub headers: HeaderMap,
    pub text: String,
}

impl Received {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.text).unwrap()
    }
}

/// An answer, and how long it takes.
pub(super) struct Reply(pub Duration, pub Response);

impl From<Value> for Reply {
    fn from(body: Value) -> Self {
        Self(Duration::ZERO, axum::Json(body).into_response())
    }
}

impl From<(u16, Value)> for Reply {
    fn from((status, body): (u16, Value)) -> Self {
        let status = StatusCode::from_u16(status).unwrap();
        Self(Duration::ZERO, (status, axum::Json(body)).into_response())
    }
}

type Script = dyn Fn(usize, &Received) -> Reply + Send + Sync;

struct Shared {
    received: Mutex<Vec<Arc<Received>>>,
    script: Box<Script>,
}

pub(super) struct Pretend {
    pub address: String,
    shared: Arc<Shared>,
}

async fn handle(
    State(shared): State<Arc<Shared>>,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let received = Arc::new(Received {
        path: uri.to_string(),
        headers,
        text: String::from_utf8(body.to_vec()).unwrap(),
    });
    let number = {
        let mut all = shared.received.lock().unwrap();
        all.push(received.clone());
        all.len() - 1
    };
    let Reply(wait, response) = (shared.script)(number, &received);
    tokio::time::sleep(wait).await;
    response
}

impl Pretend {
    /// `script` gets the number of the request, counted from 0.
    pub async fn start(script: impl Fn(usize, &Received) -> Reply + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let shared = Arc::new(Shared {
            received: Mutex::default(),
            script: Box::new(script),
        });
        let router = Router::new().fallback(handle).with_state(shared.clone());
        tokio::spawn(async move { axum::serve(listener, router).await });
        Self { address, shared }
    }

    pub fn received(&self) -> Vec<Arc<Received>> {
        self.shared.received.lock().unwrap().clone()
    }

    /// Everything that was received, as one text.
    pub fn everything(&self) -> String {
        let all = self.received();
        let texts = all
            .iter()
            .map(|item| format!("{} {:?} {}", item.path, item.headers, item.text));
        texts.collect::<Vec<_>>().join("\n")
    }
}

/// What the provider sends when the model calls these functions.
pub(super) fn calls(provider: AdvisorProvider, calls: &[(&str, Value)]) -> Value {
    let calls = calls.iter().zip(1..);
    match provider {
        AdvisorProvider::Openai => {
            let mut output = vec![json!({
                "type": "reasoning", "id": "rs_1", "summary": [], "encrypted_content": "thought",
            })];
            output.extend(calls.map(|((name, input), number)| {
                json!({
                    "type": "function_call", "id": format!("fc_{number}"),
                    "call_id": format!("call_{number}"), "name": name,
                    "arguments": input.to_string(),
                })
            }));
            json!({ "status": "completed", "model": "pretend-1", "output": output })
        }
        AdvisorProvider::Anthropic => {
            let mut content = vec![json!({
                "type": "thinking", "thinking": "", "signature": "thought",
            })];
            content.extend(calls.map(|((name, input), number)| {
                json!({
                    "type": "tool_use", "id": format!("call_{number}"), "name": name,
                    "input": input,
                })
            }));
            json!({ "model": "pretend-1", "stop_reason": "tool_use", "content": content })
        }
        AdvisorProvider::GoogleVertex => {
            let parts = calls.map(|((name, input), number)| {
                json!({
                    "functionCall": {
                        "name": name, "args": input, "id": format!("call_{number}"),
                    },
                    "thoughtSignature": "thought",
                })
            });
            let parts: Vec<_> = parts.collect();
            json!({
                "modelVersion": "pretend-1",
                "candidates": [{
                    "finishReason": "STOP", "content": { "role": "model", "parts": parts },
                }],
            })
        }
        AdvisorProvider::Deepseek => {
            let calls = calls.map(|((name, input), number)| {
                json!({
                    "id": format!("call_{number}"), "type": "function", "index": number - 1,
                    "function": { "name": name, "arguments": input.to_string() },
                })
            });
            let calls: Vec<_> = calls.collect();
            json!({
                "model": "pretend-1",
                "choices": [{
                    "finish_reason": "tool_calls",
                    "message": {
                        "role": "assistant", "content": null, "reasoning_content": "thought",
                        "tool_calls": calls,
                    },
                }],
            })
        }
    }
}

/// An answer without a function, as OpenAI sends it.
pub(super) fn words(text: &str) -> Value {
    json!({
        "status": "completed", "model": "pretend-1",
        "output": [{
            "type": "message", "role": "assistant",
            "content": [{ "type": "output_text", "text": text }],
        }],
    })
}
