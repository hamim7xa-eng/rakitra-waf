// SPDX-License-Identifier: AGPL-3.0-only
//! Attack chains and their reports (EZ-14).

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use jiff::fmt::temporal::DateTimeParser;
use rakitra_client::{Failure, Incident, IncidentDetail, IncidentQuery};

use crate::Status;
use crate::access::Caller;
use crate::api::{Answer, Problem};
use crate::manager::Refusal;
use crate::report::{Format, Language};

type Shared = State<Arc<Status>>;

/// Attack chains, the most serious first.
#[utoipa::path(post, path = "/api/v1/incidents/search", request_body = IncidentQuery, responses((status = 200, body = Vec<Incident>), (status = "4XX", body = Failure)))]
pub(crate) async fn incidents(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Json(request): Json<IncidentQuery>,
) -> Answer<Vec<Incident>> {
    let apps = caller.chosen_apps(request.app.as_ref()).map_err(Problem)?;
    let found = status.manager.incidents(&request, &apps).await;
    found.map(Json).map_err(Problem)
}

/// What happened in an attack chain, step by step.
#[utoipa::path(get, path = "/api/v1/incidents/{id}", params(("id" = String, Path)), responses((status = 200, body = IncidentDetail), (status = "4XX", body = Failure)))]
pub(crate) async fn incident(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
) -> Answer<IncidentDetail> {
    let found = status.manager.incident(&id, &caller.apps).await;
    found.map(Json).map_err(Problem)
}

#[derive(Debug, serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct ReportQuery {
    /// `pdf`, `html`, or `md`.
    #[param(required = false)]
    format: Option<String>,
    /// Times are written for this time zone, such as `Asia/Jakarta` or `+07:00`. UTC when absent.
    #[param(required = false)]
    time_zone: Option<String>,
    /// `en`, `id`, `zh`, `ru`, or `hi`. English when absent.
    #[param(required = false)]
    language: Option<String>,
}

/// A report for people who do not use Rakitra WAF.
#[utoipa::path(get, path = "/api/v1/incidents/{id}/report", params(("id" = String, Path), ReportQuery), responses((status = 200, body = String, content_type = "application/pdf"), (status = "4XX", body = Failure)))]
pub(crate) async fn report(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
    Query(query): Query<ReportQuery>,
) -> Result<Response, Problem> {
    let name = query.format.as_deref().unwrap_or("pdf");
    let format = Format::parse(name).ok_or_else(|| {
        let text = format!("format \"{name}\": use pdf, html, or md");
        Problem(Refusal::Invalid(text))
    })?;
    let zone = query.time_zone.as_deref().unwrap_or("UTC");
    let zone = DateTimeParser::new().parse_time_zone(zone).map_err(|_| {
        let text = format!("time_zone \"{zone}\": write it like Asia/Jakarta or +07:00");
        Problem(Refusal::Invalid(text))
    })?;
    let language = query.language.as_deref().unwrap_or("en");
    let language = Language::parse(language).ok_or_else(|| {
        let text = format!("language \"{language}\": use en, id, zh, ru, or hi");
        Problem(Refusal::Invalid(text))
    })?;
    let place = status.exports.clone().try_acquire_owned();
    let _place =
        place.map_err(|_| Problem(Refusal::Throttled("too many exports are running".into())))?;
    let made = status
        .manager
        .incident_report(&id, &caller, format, zone, language)
        .await
        .map_err(Problem)?;
    // It exists, so the id has no characters that a header cannot hold.
    let id = id.trim().to_ascii_uppercase();
    status
        .record(&caller, "incident.report", &id, "ok", format.extension())
        .await;
    let headers = [
        (header::CONTENT_TYPE, format.content_type().to_owned()),
        (
            header::CONTENT_DISPOSITION,
            format!(
                "attachment; filename=\"incident-report-{id}.{}\"",
                format.extension()
            ),
        ),
        (header::CACHE_CONTROL, "no-store".to_owned()),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
    ];
    Ok((headers, made).into_response())
}
