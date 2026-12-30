// SPDX-License-Identifier: AGPL-3.0-only
//! Gemini in Vertex AI, with the key of a service account.
//! <https://docs.cloud.google.com/vertex-ai/generative-ai/docs/model-reference/inference>

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use openssl::hash::MessageDigest;
use openssl::pkey::PKey;
use openssl::sign::Signer;
use serde_json::{Value, json};

use super::{Account, BROKEN, CUT, Call, MAX_TOKENS, REFUSED, Reply, Safe, Talk, Tool, Wire, text};
use crate::store::now;

pub(super) struct Google;

/// Exchanges a signed note for a token. The key file names an address too, which is not used.
pub(super) const TOKENS: &str = "https://oauth2.googleapis.com/token";
const SCOPE: &str = "https://www.googleapis.com/auth/cloud-platform";
/// What is stored of the key file.
const FIELDS: [&str; 4] = [
    "client_email",
    "private_key",
    "private_key_id",
    "project_id",
];

pub(super) fn check_key(key: &str) -> Result<String, String> {
    let wrong = "must be the JSON file with the key of a service account";
    let mut key: Value = serde_json::from_str(key.trim()).map_err(|_| wrong)?;
    let fields = key.as_object_mut().ok_or(wrong)?;
    fields.retain(|name, value| FIELDS.contains(&name.as_str()) && value.is_string());
    if text(&key["client_email"]).is_empty()
        || PKey::private_key_from_pem(text(&key["private_key"]).as_bytes()).is_err()
    {
        return Err(wrong.into());
    }
    Ok(key.to_string())
}

pub(super) fn project_of(key: &str) -> Option<String> {
    let key: Value = serde_json::from_str(key).ok()?;
    key["project_id"].as_str().map(str::to_owned)
}

/// The request for a token.
pub(super) fn exchange(key: &str) -> Result<Vec<u8>, String> {
    let failed = |_| String::from("the key of the service account cannot be used");
    let key: Value = serde_json::from_str(key).unwrap_or_default();
    let time = now() / 1000;
    let mut header = json!({ "alg": "RS256", "typ": "JWT" });
    if let Some(id) = key["private_key_id"].as_str() {
        header["kid"] = json!(id);
    }
    let claims = json!({
        "iss": key["client_email"], "scope": SCOPE, "aud": TOKENS, "iat": time, "exp": time + 600,
    });
    let part = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
    let note = format!("{}.{}", part(&header), part(&claims));
    let private = PKey::private_key_from_pem(text(&key["private_key"]).as_bytes());
    let private = private.map_err(failed)?;
    let mut signer = Signer::new(MessageDigest::sha256(), &private).map_err(failed)?;
    let signed = signer
        .sign_oneshot_to_vec(note.as_bytes())
        .map_err(failed)?;
    // Nothing in the note has to be encoded.
    let form = format!(
        "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer&assertion={note}.{}",
        URL_SAFE_NO_PAD.encode(signed)
    );
    Ok(form.into_bytes())
}

/// JSON Schema as Vertex AI writes it: types in upper case, and only what it knows.
fn schema(value: &Value) -> Value {
    let mut output = value.clone();
    let Some(fields) = output.as_object_mut() else {
        return output;
    };
    fields.remove("additionalProperties");
    if let Some(Value::String(kind)) = fields.get_mut("type") {
        *kind = kind.to_ascii_uppercase();
    }
    if let Some(items) = fields.get_mut("items") {
        *items = schema(items);
    }
    if let Some(Value::Object(properties)) = fields.get_mut("properties") {
        for property in properties.values_mut() {
            *property = schema(property);
        }
    }
    output
}

impl Wire for Google {
    fn url(&self, account: &Account) -> String {
        let (project, region) = account.place.clone().unwrap_or_default();
        let host = match region.as_str() {
            "global" => "aiplatform.googleapis.com".into(),
            "us" | "eu" => format!("aiplatform.{region}.rep.googleapis.com"),
            region => format!("{region}-aiplatform.googleapis.com"),
        };
        format!(
            "https://{host}/v1/projects/{project}/locations/{region}/publishers/google/models/\
             {}:generateContent",
            account.model
        )
    }

    fn headers(&self, _: &Account, token: &str) -> Vec<(&'static str, String)> {
        vec![("authorization", format!("Bearer {token}"))]
    }

    fn body(&self, talk: &Talk) -> Value {
        let function = |tool: &Tool| {
            json!({
                "name": tool.name, "description": tool.about, "parameters": schema(&tool.schema),
            })
        };
        let functions: Vec<_> = talk.tools.iter().map(function).collect();
        let mut body = json!({
            "systemInstruction": { "parts": [{ "text": talk.system.as_str() }] },
            "contents": talk.history,
            "generationConfig": { "maxOutputTokens": MAX_TOKENS },
        });
        if !functions.is_empty() {
            body["tools"] = json!([{ "functionDeclarations": functions }]);
        }
        body
    }

    fn read(&self, mut answer: Value, history: &mut Vec<Value>) -> Result<Reply, String> {
        if answer["promptFeedback"]["blockReason"].is_string() {
            return Err(REFUSED.into());
        }
        let candidate = answer.pointer_mut("/candidates/0");
        let mut candidate = candidate.map(Value::take).unwrap_or_default();
        match text(&candidate["finishReason"]) {
            "STOP" => {}
            "MAX_TOKENS" => return Err(CUT.into()),
            "SAFETY" | "BLOCKLIST" | "PROHIBITED_CONTENT" | "SPII" | "MODEL_ARMOR"
            | "RECITATION" => return Err(REFUSED.into()),
            _ => return Err(BROKEN.into()),
        }
        let content = candidate["content"].take();
        if !content.is_object() {
            return Err(BROKEN.into());
        }
        let mut reply = Reply::default();
        for part in content["parts"].as_array().into_iter().flatten() {
            let call = &part["functionCall"];
            if call.is_object() {
                reply.calls.push(Call {
                    id: text(&call["id"]).into(),
                    name: text(&call["name"]).into(),
                    input: call["args"].clone(),
                });
            } else if part["thought"] != json!(true) {
                reply.text.push_str(text(&part["text"]));
            }
        }
        // Unchanged, because its parts are signed.
        history.push(content);
        Ok(reply)
    }

    fn say(&self, text: &Safe) -> Value {
        json!({ "role": "user", "parts": [{ "text": text.as_str() }] })
    }

    fn results(&self, results: &[(Call, Safe)]) -> Vec<Value> {
        let result = |(call, text): &(Call, Safe)| {
            let mut response = json!({
                "name": call.name, "response": { "result": text.as_str() },
            });
            if !call.id.is_empty() {
                response["id"] = json!(call.id);
            }
            json!({ "functionResponse": response })
        };
        let parts: Vec<_> = results.iter().map(result).collect();
        vec![json!({ "role": "user", "parts": parts })]
    }
}
