// SPDX-License-Identifier: AGPL-3.0-only
//! Signed updates (OP-23, SC-06, W38).

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::State;
use axum::{Extension, Json};
use rakitra_client::{Done, Failure, UpdateInfo, Updates};

use crate::Status;
use crate::access::Caller;
use crate::api::{Answer, Problem};

type Shared = State<Arc<Status>>;

/// The version that runs, what was found, and what waits for a start.
#[utoipa::path(get, path = "/api/v1/updates", responses((status = 200, body = Updates), (status = "4XX", body = Failure)))]
pub(crate) async fn updates(State(status): Shared) -> Answer<Updates> {
    status.manager.updates().await.map(Json).map_err(Problem)
}

#[utoipa::path(post, path = "/api/v1/updates/check", responses((status = 200, body = Updates), (status = "4XX", body = Failure)))]
pub(crate) async fn check_update(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
) -> Answer<Updates> {
    let checked = status.manager.check_update();
    status
        .audited_with(&caller, "update.check", "", checked, |found| {
            let found = found.available.as_ref();
            found.map_or_else(String::new, |found| found.version.clone())
        })
        .await
}

#[utoipa::path(post, path = "/api/v1/updates/download", responses((status = 200, body = UpdateInfo), (status = "4XX", body = Failure)))]
pub(crate) async fn download_update(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
) -> Answer<UpdateInfo> {
    let staged = status.manager.download_update();
    status
        .audited_with(&caller, "update.stage", "", staged, |found| {
            found.version.clone()
        })
        .await
}

/// A package that someone carried to this server.
#[utoipa::path(post, path = "/api/v1/updates/upload", request_body(content = Vec<u8>, content_type = "application/octet-stream"), responses((status = 200, body = UpdateInfo), (status = "4XX", body = Failure)))]
pub(crate) async fn upload_update(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    package: Bytes,
) -> Answer<UpdateInfo> {
    let staged = status.manager.stage_update(package.into());
    status
        .audited_with(&caller, "update.stage", "", staged, |found| {
            found.version.clone()
        })
        .await
}

#[utoipa::path(post, path = "/api/v1/updates/cancel", responses((status = 200, body = Done), (status = "4XX", body = Failure)))]
pub(crate) async fn cancel_update(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
) -> Answer<Done> {
    let cancelled = status.manager.cancel_update();
    status
        .audited_with(&caller, "update.cancel", "", cancelled, |_| String::new())
        .await
}
