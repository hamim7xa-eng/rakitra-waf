// SPDX-License-Identifier: AGPL-3.0-only
//! Retention settings, and exports of everything that matches (OP-06, OP-07).

use std::sync::Arc;

use axum::body::{Body, Bytes};
use axum::extract::{Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use futures_util::stream;
use rakitra_client::{DataChange, DataOverview, EventQuery, Failure, Plan};
use tokio::sync::watch;

use crate::Status;
use crate::access::Caller;
use crate::api::{Answer, Problem, describe_plan};
use crate::manager::Refusal;
use crate::store::{AuditFilter, now};

type Shared = State<Arc<Status>>;

/// Exports at the same time.
pub(crate) const EXPORTS: usize = 4;

/// How long data is kept, and how much there is.
#[utoipa::path(get, path = "/api/v1/data", responses((status = 200, body = DataOverview), (status = "4XX", body = Failure)))]
pub(crate) async fn data(State(status): Shared) -> Answer<DataOverview> {
    status.manager.data().await.map(Json).map_err(Problem)
}

#[utoipa::path(post, path = "/api/v1/data", request_body = DataChange, responses((status = 200, body = Plan), (status = "4XX", body = Failure)))]
pub(crate) async fn set_data(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Json(request): Json<DataChange>,
) -> Answer<Plan> {
    let change = status.manager.set_data(&request, &caller.name);
    if request.dry_run {
        return change.await.map(Json).map_err(Problem);
    }
    status
        .audited_with(&caller, "data.change", "", change, describe_plan)
        .await
}

#[derive(Debug, serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct EventExport {
    #[param(required = false)]
    app: Option<String>,
    #[param(required = false)]
    rule: Option<String>,
    #[param(required = false)]
    category: Option<String>,
    #[param(required = false)]
    client: Option<String>,
    /// Two letters.
    #[param(required = false)]
    country: Option<String>,
    #[param(required = false)]
    action: Option<String>,
    #[param(required = false)]
    incident: Option<String>,
    #[param(required = false)]
    since_hours: Option<u32>,
}

#[derive(Debug, serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct AuditExport {
    #[param(required = false)]
    actor: Option<String>,
    #[param(required = false)]
    action: Option<String>,
    #[param(required = false)]
    since_hours: Option<u32>,
}

/// One JSON object per line.
fn lines<T: serde::Serialize>(items: &[T]) -> std::io::Result<Bytes> {
    let mut text = Vec::new();
    for item in items {
        serde_json::to_writer(&mut text, item)?;
        text.push(b'\n');
    }
    Ok(text.into())
}

/// A response that is a file, sent while it is made.
fn file<S>(name: &str, parts: S) -> Response
where
    S: futures_util::Stream<Item = std::io::Result<Bytes>> + Send + 'static,
{
    let headers = [
        (header::CONTENT_TYPE, "application/x-ndjson".to_owned()),
        (
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{name}\""),
        ),
        (header::CACHE_CONTROL, "no-store".to_owned()),
    ];
    (headers, Body::from_stream(parts)).into_response()
}

fn busy() -> Problem {
    Problem(Refusal::Throttled("too many exports are running".into()))
}

/// What was asked, for the audit log.
fn asked(parts: &[(&str, Option<&str>)]) -> String {
    let parts: Vec<_> = parts
        .iter()
        .filter_map(|(name, value)| Some(format!("{name}={}", (*value)?)))
        .collect();
    if parts.is_empty() {
        "all".into()
    } else {
        parts.join(", ")
    }
}

/// The service is stopping, which must not look like the end of the file.
fn stopping() -> std::io::Error {
    std::io::Error::other("the service stopped")
}

/// All events that match, the oldest first.
#[utoipa::path(get, path = "/api/v1/events/export", params(EventExport), responses((status = 200, body = String, content_type = "application/x-ndjson"), (status = "4XX", body = Failure)))]
pub(crate) async fn export_events(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Extension(shutdown): Extension<watch::Receiver<bool>>,
    Query(query): Query<EventExport>,
) -> Result<Response, Problem> {
    let given = |text: Option<String>| text.filter(|text| !text.is_empty());
    let app = given(query.app);
    let apps = caller.chosen_apps(app.as_ref()).map_err(Problem)?;
    let query = EventQuery {
        app,
        rule: given(query.rule),
        category: given(query.category),
        client: given(query.client),
        country: given(query.country),
        action: given(query.action),
        incident: given(query.incident),
        since_hours: query.since_hours,
        after: None,
        limit: None,
    };
    let place = status.exports.clone().try_acquire_owned();
    let place = place.map_err(|_| busy())?;
    let pages = status
        .manager
        .event_pages(&query, &apps)
        .await
        .map_err(Problem)?;
    let hours = query.since_hours.map(|hours| hours.to_string());
    let about = apps.join(" ");
    let detail = asked(&[
        ("app", (!apps.is_empty()).then_some(&*about)),
        ("rule", query.rule.as_deref()),
        ("category", query.category.as_deref()),
        ("client", query.client.as_deref()),
        ("country", query.country.as_deref()),
        ("action", query.action.as_deref()),
        ("incident", query.incident.as_deref()),
        ("since_hours", hours.as_deref()),
    ]);
    status
        .record(&caller, "event.export", &detail, "ok", "")
        .await;
    let start = (status, pages, shutdown, place);
    let parts = stream::unfold(Some(start), |state| async {
        let (status, mut pages, shutdown, place) = state?;
        if *shutdown.borrow() {
            return Some((Err(stopping()), None));
        }
        match status.manager.next_events(&mut pages).await {
            Ok(events) if events.is_empty() => None,
            Ok(events) => Some((lines(&events), Some((status, pages, shutdown, place)))),
            Err(error) => {
                tracing::error!(%error, "events were not exported");
                Some((Err(std::io::Error::other(error.to_string())), None))
            }
        }
    });
    Ok(file("rakitra-waf-event.jsonl", parts))
}

/// The audit log, the newest entries first.
#[utoipa::path(get, path = "/api/v1/audit/export", params(AuditExport), responses((status = 200, body = String, content_type = "application/x-ndjson"), (status = "4XX", body = Failure)))]
pub(crate) async fn export_audit(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Extension(shutdown): Extension<watch::Receiver<bool>>,
    Query(query): Query<AuditExport>,
) -> Result<Response, Problem> {
    let given = |text: Option<String>| text.filter(|text| !text.is_empty());
    let mut filter = AuditFilter {
        actor: given(query.actor),
        action: given(query.action),
        since: query
            .since_hours
            .map_or(0, |hours| now() - i64::from(hours) * 60 * 60 * 1000),
        before: None,
        limit: 1000,
    };
    let place = status.exports.clone().try_acquire_owned();
    let place = place.map_err(|_| busy())?;
    status.manager.store().map_err(Problem)?;
    let hours = query.since_hours.map(|hours| hours.to_string());
    let detail = asked(&[
        ("actor", filter.actor.as_deref()),
        ("action", filter.action.as_deref()),
        ("since_hours", hours.as_deref()),
    ]);
    // The export does not contain the entry about itself.
    let newest = AuditFilter {
        limit: 1,
        ..AuditFilter::default()
    };
    let newest = status
        .manager
        .audit_entries(&newest)
        .await
        .map_err(Problem)?;
    filter.before = Some(newest.first().map_or(0, |entry| entry.number + 1));
    status
        .record(&caller, "audit.export", &detail, "ok", "")
        .await;
    let start = (status, filter, shutdown, place);
    let parts = stream::unfold(Some(start), |state| async {
        let (status, mut filter, shutdown, place) = state?;
        if *shutdown.borrow() {
            return Some((Err(stopping()), None));
        }
        match status.manager.audit_entries(&filter).await {
            Ok(entries) if entries.is_empty() => None,
            Ok(entries) => {
                filter.before = entries.last().map(|entry| entry.number);
                Some((lines(&entries), Some((status, filter, shutdown, place))))
            }
            Err(error) => {
                tracing::error!(%error, "the audit log was not exported");
                Some((Err(std::io::Error::other(error.to_string())), None))
            }
        }
    });
    Ok(file("rakitra-waf-audit.jsonl", parts))
}
