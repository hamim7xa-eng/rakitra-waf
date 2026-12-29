// SPDX-License-Identifier: AGPL-3.0-only

use std::pin::Pin;

use axum::http::header;
use axum::response::IntoResponse;
use openssl::asn1::Asn1Time;
use openssl::pkey::PKey;
use openssl::rsa::Rsa;
use openssl::ssl::{Ssl, SslAcceptor, SslMethod};
use openssl::x509::{X509, X509NameBuilder};
use tokio::net::TcpListener;

use super::super::pretend::{Pretend, Reply as Answer, calls};
use super::*;

const KEY: &str = "sk-test-0123456789abcdef";
const PATIENCE: Duration = Duration::from_secs(10);

fn service_account() -> String {
    let key = PKey::from_rsa(Rsa::generate(2048).unwrap()).unwrap();
    let pem = String::from_utf8(key.private_key_to_pem_pkcs8().unwrap()).unwrap();
    json!({
        "type": "service_account", "project_id": "my-project-1", "private_key_id": "abc",
        "private_key": pem, "client_email": "waf@my-project-1.iam.gserviceaccount.com",
        // Must not be used, because it could name any server.
        "token_uri": "https://attacker.example/token",
    })
    .to_string()
}

fn account(provider: AdvisorProvider, base: Option<&str>) -> Account {
    let google = provider == AdvisorProvider::GoogleVertex;
    let key = if google {
        service_account()
    } else {
        KEY.into()
    };
    let place = google.then(|| ("my-project-1".into(), "europe-west4".into()));
    let account = Account::new(provider, "model-1", &key, place).unwrap();
    account.pretend(base.map(str::to_owned))
}

fn talk(account: Account) -> Talk {
    let tools = super::super::prompt::ready();
    let mut talk = Talk::new(account, Safe::fixed("The system prompt"), tools, PATIENCE);
    talk.say(&Safe::fixed("The first facts"));
    talk
}

/// The error of one turn with this answer.
async fn failure(provider: AdvisorProvider, status: u16, body: Value) -> String {
    let server = Pretend::start(move |_, received| {
        if received.path == "/token" {
            return json!({ "access_token": "token-1" }).into();
        }
        (status, body.clone()).into()
    })
    .await;
    let mut talk = talk(account(provider, Some(&server.address)));
    talk.turn().await.unwrap_err().0
}

#[test]
fn data_only_goes_to_the_companies_themselves() {
    let mut addresses: Vec<_> = AdvisorProvider::ALL
        .map(|provider| wire(provider).url(&account(provider, None)))
        .into();
    for region in ["global", "eu"] {
        let mut account = account(AdvisorProvider::GoogleVertex, None);
        account.place = Some(("my-project-1".into(), region.into()));
        addresses.push(wire(account.provider).url(&account));
    }
    addresses.push(google::TOKENS.into());
    let google = |host: &str, region: &str| {
        format!(
            "https://{host}/v1/projects/my-project-1/locations/{region}/publishers/google/models/\
             model-1:generateContent"
        )
    };
    assert_eq!(
        addresses,
        [
            "https://api.openai.com/v1/responses".into(),
            "https://api.anthropic.com/v1/messages".into(),
            google("europe-west4-aiplatform.googleapis.com", "europe-west4"),
            "https://api.deepseek.com/chat/completions".into(),
            google("aiplatform.googleapis.com", "global"),
            google("aiplatform.eu.rep.googleapis.com", "eu"),
            "https://oauth2.googleapis.com/token".into(),
        ]
    );
    // What an administrator reads is about the same servers.
    for info in providers() {
        let url = wire(info.id).url(&account(info.id, None));
        let host = info.host.replace("REGION", "europe-west4");
        assert!(url.starts_with(&format!("https://{host}/")), "{url}");
        assert!(info.source.starts_with("https://") && !info.models.is_empty());
        assert_eq!(info.warning.is_some(), info.id == AdvisorProvider::Deepseek);
    }
}

#[tokio::test]
async fn talks_to_each_provider_in_its_own_way() {
    for provider in AdvisorProvider::ALL {
        let server = Pretend::start(move |_, received| {
            if received.path == "/token" {
                return json!({ "access_token": "token-1", "expires_in": 3600 }).into();
            }
            calls(
                provider,
                &[("ready", json!({ "ok": true })), ("ready", json!({}))],
            )
            .into()
        })
        .await;
        let mut talk = talk(account(provider, Some(&server.address)));
        let reply = talk.turn().await.unwrap();
        assert_eq!(talk.answered.as_deref(), Some("pretend-1"));
        assert_eq!(reply.calls.len(), 2, "{provider:?}");
        assert_eq!(reply.calls[0].name, "ready");
        assert_eq!(reply.calls[0].input, json!({ "ok": true }));
        assert_eq!(reply.calls[1].id, "call_2");
        let results = ["The first result", "The second result"].map(Safe::fixed);
        let results: Vec<_> = reply.calls.into_iter().zip(results).collect();
        talk.results(&results);
        talk.turn().await.unwrap();

        let mut received = server.received();
        let google = provider == AdvisorProvider::GoogleVertex;
        if google {
            // Once is enough for both turns.
            let token = received.remove(0);
            assert_eq!(token.path, "/token");
            let form = "application/x-www-form-urlencoded";
            assert_eq!(token.headers[header::CONTENT_TYPE], form);
            assert!(token.text.contains("&assertion=ey"), "{}", token.text);
            assert!(!token.text.contains("PRIVATE"));
        }
        assert_eq!(received.len(), 2);
        let secret = if google { "token-1" } else { KEY };
        for item in &received {
            let header = match provider {
                AdvisorProvider::Anthropic => item.headers["x-api-key"].to_str().unwrap(),
                _ => {
                    let value = item.headers[header::AUTHORIZATION].to_str().unwrap();
                    value.strip_prefix("Bearer ").unwrap()
                }
            };
            assert_eq!(header, secret);
            assert!(!item.text.contains(secret) && !item.path.contains(secret));
            assert!(item.text.contains("The system prompt"));
            assert!(item.text.contains("The first facts"));
        }
        // The second request has everything of the first, and what came after it.
        let list = match provider {
            AdvisorProvider::Openai => "input",
            AdvisorProvider::GoogleVertex => "contents",
            AdvisorProvider::Anthropic | AdvisorProvider::Deepseek => "messages",
        };
        let first = received[0].json()[list].as_array().unwrap().clone();
        let second = received[1].json()[list].as_array().unwrap().clone();
        assert_eq!(second[..first.len()], first[..]);
        let new = Value::from(&second[first.len()..]).to_string();
        for part in ["thought", "call_1", "The first result", "The second result"] {
            assert!(new.contains(part), "{provider:?}: {part} not in {new}");
        }
    }
}

#[tokio::test]
async fn asks_each_company_to_keep_as_little_as_possible() {
    let body = |provider| wire(provider).body(&talk(account(provider, None)));
    assert_eq!(body(AdvisorProvider::Openai)["store"], false);
    let google = body(AdvisorProvider::GoogleVertex).to_string();
    // Vertex AI does not know these.
    assert!(!google.contains("additionalProperties") && google.contains("\"OBJECT\""));
    // Another model may help only when Anthropic offers that, and it is one of its own.
    let mut account = account(AdvisorProvider::Anthropic, None);
    assert!(body(AdvisorProvider::Anthropic)["fallbacks"].is_null());
    account.model = "claude-opus-5-6".into();
    let headers = wire(account.provider).headers(&account, KEY);
    assert!(headers.iter().any(|(name, _)| *name == "anthropic-beta"));
    let body = wire(account.provider).body(&talk(account));
    assert_eq!(body["fallbacks"], "default");
}

#[tokio::test]
async fn does_not_follow_to_another_server() {
    let other = Pretend::start(|_, _| json!({}).into()).await;
    let address = other.address.clone();
    let server = Pretend::start(move |_, _| {
        let to = [(header::LOCATION, address.clone())];
        let status = axum::http::StatusCode::TEMPORARY_REDIRECT;
        Answer(Duration::ZERO, (status, to).into_response())
    })
    .await;
    let mut talk = talk(account(AdvisorProvider::Openai, Some(&server.address)));
    let error = talk.turn().await.unwrap_err().0;
    assert!(error.contains("not followed"), "{error}");
    assert!(other.received().is_empty());
}

#[tokio::test]
async fn sends_nothing_when_the_certificate_is_wrong() {
    let key = PKey::from_rsa(Rsa::generate(2048).unwrap()).unwrap();
    let mut name = X509NameBuilder::new().unwrap();
    name.append_entry_by_text("CN", "localhost").unwrap();
    let name = name.build();
    let mut certificate = X509::builder().unwrap();
    certificate.set_subject_name(&name).unwrap();
    certificate.set_issuer_name(&name).unwrap();
    certificate.set_pubkey(&key).unwrap();
    let (from, to) = (Asn1Time::days_from_now(0), Asn1Time::days_from_now(1));
    certificate.set_not_before(&from.unwrap()).unwrap();
    certificate.set_not_after(&to.unwrap()).unwrap();
    certificate
        .sign(&key, openssl::hash::MessageDigest::sha256())
        .unwrap();
    let mut acceptor = SslAcceptor::mozilla_intermediate_v5(SslMethod::tls()).unwrap();
    acceptor.set_private_key(&key).unwrap();
    acceptor.set_certificate(&certificate.build()).unwrap();
    let acceptor = acceptor.build();

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let accepted = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let ssl = Ssl::new(acceptor.context()).unwrap();
        let mut stream = tokio_openssl::SslStream::new(ssl, stream).unwrap();
        Pin::new(&mut stream).accept().await.is_ok()
    });
    let base = format!("https://localhost:{port}");
    let mut talk = talk(account(AdvisorProvider::Openai, Some(&base)));
    let error = talk.turn().await.unwrap_err().0;
    assert!(error.contains("certificate was rejected"), "{error}");
    assert!(!accepted.await.unwrap());
}

#[tokio::test]
async fn says_what_to_do_when_it_fails() {
    use AdvisorProvider::{Anthropic, Deepseek, GoogleVertex, Openai};
    let quoted = format!("Incorrect API key provided: {KEY}");
    for (provider, status, body, expected) in [
        (
            Openai,
            401,
            json!({ "error": { "message": quoted, "code": "invalid_api_key" } }),
            "refused the API key. Enter another one in the settings (HTTP 401, invalid_api_key)",
        ),
        (
            Openai,
            401,
            json!({ "error": { "message": quoted, "code": KEY } }),
            "refused the API key. Enter another one in the settings (HTTP 401)",
        ),
        (
            Openai,
            429,
            json!({ "error": { "code": "credit_balance_exhausted" } }),
            "balance or spending limit",
        ),
        (
            Openai,
            429,
            json!({ "error": { "code": "rate_limit_exceeded" } }),
            "too many requests",
        ),
        (
            Anthropic,
            404,
            json!({ "type": "error", "error": { "type": "not_found_error" } }),
            "does not know the model \"model-1\"",
        ),
        (Deepseek, 402, json!({}), "balance or spending limit"),
        (
            GoogleVertex,
            403,
            json!({ "error": { "status": "PERMISSION_DENIED", "code": 403 } }),
            "does not allow this. Check what the API key may do (HTTP 403, PERMISSION_DENIED)",
        ),
        (Anthropic, 400, json!("x"), "did not accept the request"),
    ] {
        let error = failure(provider, status, body).await;
        assert!(error.starts_with(provider.name()) || error.starts_with("the balance"));
        assert!(error.contains(expected), "{error}");
        assert!(!error.contains(KEY), "{error}");
    }
}

#[tokio::test]
async fn tries_once_more_when_the_provider_is_busy() {
    let server = Pretend::start(|number, _| match number {
        0 => (529, json!({})).into(),
        _ => calls(AdvisorProvider::Anthropic, &[("ready", json!({}))]).into(),
    })
    .await;
    let mut busy = talk(account(AdvisorProvider::Anthropic, Some(&server.address)));
    assert_eq!(busy.turn().await.unwrap().calls.len(), 1);

    let server = Pretend::start(|_, _| (503, json!({})).into()).await;
    let mut broken = talk(account(AdvisorProvider::Anthropic, Some(&server.address)));
    let error = broken.turn().await.unwrap_err().0;
    assert!(error.contains("has a problem at the moment"), "{error}");
    assert_eq!(server.received().len(), 2);
}

#[tokio::test]
async fn unfinished_answers_are_not_used() {
    use AdvisorProvider::{Anthropic, Deepseek, GoogleVertex, Openai};
    let choice = |reason: &str| json!({ "choices": [{ "finish_reason": reason }] });
    let candidate = |reason: &str| json!({ "candidates": [{ "finishReason": reason }] });
    let incomplete = |reason: &str| json!({ "status": "incomplete", "incomplete_details": { "reason": reason } });
    let refusal = json!({
        "status": "completed",
        "output": [{ "type": "message", "content": [{ "type": "refusal", "refusal": "no" }] }],
    });
    for (provider, body, expected) in [
        (Openai, incomplete("max_output_tokens"), CUT),
        (Openai, incomplete("content_filter"), REFUSED),
        (Openai, refusal, REFUSED),
        (Openai, json!({ "status": "failed" }), BROKEN),
        (Openai, json!([]), BROKEN),
        (Anthropic, json!({ "stop_reason": "refusal" }), REFUSED),
        (Anthropic, json!({ "stop_reason": "max_tokens" }), CUT),
        (
            Anthropic,
            json!({ "stop_reason": "schema_enforcement_failed" }),
            BROKEN,
        ),
        (GoogleVertex, candidate("SAFETY"), REFUSED),
        (GoogleVertex, candidate("MAX_TOKENS"), CUT),
        (GoogleVertex, candidate("MALFORMED_FUNCTION_CALL"), BROKEN),
        (GoogleVertex, candidate("STOP"), BROKEN),
        (
            GoogleVertex,
            json!({ "promptFeedback": { "blockReason": "SAFETY" } }),
            REFUSED,
        ),
        (Deepseek, choice("length"), CUT),
        (Deepseek, choice("content_filter"), REFUSED),
        (Deepseek, choice("insufficient_system_resource"), BROKEN),
        (Deepseek, json!({}), BROKEN),
    ] {
        let shown = body.to_string();
        assert_eq!(failure(provider, 200, body).await, expected, "{shown}");
    }
}

#[test]
fn keys_are_checked_without_showing_them() {
    for (provider, key) in [
        (AdvisorProvider::Openai, "two words"),
        (AdvisorProvider::Openai, ""),
        (AdvisorProvider::Anthropic, "secret\nx-header: 1"),
        (AdvisorProvider::GoogleVertex, KEY),
        (
            AdvisorProvider::GoogleVertex,
            r#"{"client_email": "a", "private_key": "secret"}"#,
        ),
    ] {
        let error = check_key(provider, key).unwrap_err();
        assert!(!error.contains("secret") && !error.contains(KEY), "{error}");
    }
    assert_eq!(
        check_key(AdvisorProvider::Openai, &format!(" {KEY}\n")),
        Ok(KEY.into())
    );
    // Only what is needed is stored.
    let stored = check_key(AdvisorProvider::GoogleVertex, &service_account()).unwrap();
    assert!(!stored.contains("attacker.example"));
    assert_eq!(project_of(&stored).as_deref(), Some("my-project-1"));
}
