// SPDX-License-Identifier: AGPL-3.0-only
//! Inspects WebSocket and gRPC messages one by one (PX-08, PX-09), so that a stream is never
//! held until its end, and learns the schema of an API from answered requests (EZ-10).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use bytes::Bytes;
use pingora::prelude::{Error, ErrorType, RequestHeader, Result, Session};
use rakitra_api::{Frames, Learner, WebSocket};
use rakitra_engine::EngineError;

use crate::gateway::{Context, Decision, Gateway, Seen, header_list};

/// Larger bodies are not learned from.
pub(crate) const LEARN_BYTES: usize = 64 * 1024;

pub(crate) enum Messages {
    WebSocket(WebSocket),
    Grpc(Frames),
}

/// What was learned of each application, kept across reloads.
#[derive(Default)]
pub(crate) struct Learned(Mutex<HashMap<String, Arc<Learner>>>);

impl Learned {
    pub fn of(&self, app: &str) -> Arc<Learner> {
        let mut apps = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        apps.entry(app.to_owned()).or_default().clone()
    }

    pub fn document(&self, app: &str) -> Option<serde_json::Value> {
        let apps = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let learner = apps.get(app).filter(|learner| !learner.is_empty())?;
        Some(learner.openapi(app))
    }
}

pub(crate) fn is_grpc(header: &RequestHeader) -> bool {
    header
        .headers
        .get(http::header::CONTENT_TYPE)
        .is_some_and(|kind| kind.as_bytes().starts_with(b"application/grpc"))
}

/// A message with its content type and, when compressed, its encoding.
type Complete = (Vec<u8>, &'static str, Option<Vec<u8>>);

impl Gateway {
    /// Inspects the messages these bytes complete. Fails when one of them is refused, so that
    /// the bytes that complete it never reach the application.
    pub(crate) fn inspect_messages(
        &self,
        session: &Session,
        ctx: &mut Context,
        bytes: &[u8],
    ) -> Result<()> {
        let limit = ctx.app().map_or(0, |app| app.policy.limits.body_bytes);
        let refused = |reason: &'static str| Error::explain(ErrorType::HTTPStatus(403), reason);
        let messages: Vec<Complete> = match &mut ctx.messages {
            None => return Ok(()),
            Some(Messages::WebSocket(reader)) => reader
                .push(bytes)
                .map_err(|_| refused("websocket message is too long or malformed"))?
                .into_iter()
                .map(|message| {
                    let first = message.content.trim_ascii_start().first();
                    let kind = if matches!(first, Some(b'{' | b'[')) {
                        "application/json"
                    } else if message.binary && std::str::from_utf8(&message.content).is_err() {
                        "application/x-protobuf"
                    } else {
                        "text/plain"
                    };
                    (message.content, kind, None)
                })
                .collect(),
            Some(Messages::Grpc(frames)) => {
                let encoding = session
                    .req_header()
                    .headers
                    .get("grpc-encoding")
                    .map(|value| value.as_bytes().to_vec());
                frames
                    .push(bytes, limit)
                    .map_err(|_| refused("grpc message is too long"))?
                    .into_iter()
                    .map(|(compressed, content)| {
                        let encoding = compressed
                            .then(|| encoding.clone().unwrap_or_else(|| b"unknown".to_vec()));
                        (content, "application/grpc", encoding)
                    })
                    .collect()
            }
        };
        for (content, kind, encoding) in messages {
            self.inspect_message(session, ctx, &content, kind, encoding.as_deref())?;
        }
        Ok(())
    }

    fn inspect_message(
        &self,
        session: &Session,
        ctx: &mut Context,
        content: &[u8],
        kind: &str,
        encoding: Option<&[u8]>,
    ) -> Result<()> {
        let header = session.req_header();
        let mut headers = header_list(header);
        headers.retain(|(name, _)| {
            !["content-type", "content-length", "content-encoding"]
                .iter()
                .any(|own| name.eq_ignore_ascii_case(own))
        });
        headers.push(("content-type", kind.as_bytes()));
        if let Some(encoding) = encoding {
            headers.push(("content-encoding", encoding));
        }
        let result = match ctx.app() {
            Some(app) => app
                .policy
                .evaluate(&ctx.request(header, &headers, content, false)),
            None => Err(EngineError::Panicked),
        };
        let decision = self.decide(ctx, &result);
        let seen = Seen::Request {
            body: content,
            body_missing: false,
        };
        self.record(session, ctx, &seen, &result, &decision)?;
        match decision {
            Decision::Forward => Ok(()),
            Decision::Reject(status) => Err(Error::explain(
                ErrorType::HTTPStatus(status.as_u16()),
                "message refused",
            )),
        }
    }

    /// Adds an answered request to what is known about the API.
    pub(crate) fn learn(&self, session: &Session, ctx: &Context, status: u16) {
        let Some(app) = ctx.app() else { return };
        let learns = app
            .config
            .api
            .as_ref()
            .and_then(|api| api.schema.as_ref())
            .is_some_and(|schema| schema.learn);
        if !learns || !(200..300).contains(&status) || ctx.found {
            return;
        }
        let header = session.req_header();
        let raw = header.raw_path();
        let at = raw.iter().position(|byte| *byte == b'?');
        let (path, query) = raw.split_at(at.unwrap_or(raw.len()));
        let empty = Bytes::new();
        let body = ctx.sent_body().unwrap_or(&empty);
        let body = if body.len() > LEARN_BYTES {
            &[][..]
        } else {
            body
        };
        self.learned.of(&app.config.name).observe(
            header.method.as_str(),
            &String::from_utf8_lossy(path),
            query.strip_prefix(b"?").unwrap_or(query),
            body,
        );
    }
}
