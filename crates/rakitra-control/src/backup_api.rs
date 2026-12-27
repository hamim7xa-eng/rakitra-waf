// SPDX-License-Identifier: AGPL-3.0-only
//! Backups and restoring them (OP-23, W38).

use std::sync::Arc;

use axum::body::{Body, Bytes};
use axum::extract::{Path, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use futures_util::stream;
use rakitra_client::{
    BackupFile, BackupSettingsChange, Backups, Done, Failure, PendingRestore, Plan, RestoreRequest,
};
use tokio::io::AsyncReadExt;

use crate::Status;
use crate::access::Caller;
use crate::api::{Answer, Problem, describe_plan};
use crate::manager::Refusal;

type Shared = State<Arc<Status>>;

/// Runs to the end, also when the one who asked stops waiting.
async fn finish<T: Send + 'static>(
    work: impl Future<Output = Answer<T>> + Send + 'static,
) -> Answer<T> {
    tokio::spawn(work)
        .await
        .map_err(|error| Problem(Refusal::Unavailable(error.to_string())))?
}

/// The backups, when they are made, and a restore that waits.
#[utoipa::path(get, path = "/api/v1/backups", responses((status = 200, body = Backups), (status = "4XX", body = Failure)))]
pub(crate) async fn backups(State(status): Shared) -> Answer<Backups> {
    status.manager.backups().await.map(Json).map_err(Problem)
}

#[utoipa::path(post, path = "/api/v1/backups", responses((status = 200, body = BackupFile), (status = "4XX", body = Failure)))]
pub(crate) async fn create_backup(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
) -> Answer<BackupFile> {
    finish(async move {
        let made = status.manager.create_backup(false);
        status
            .audited_with(&caller, "backup.create", "", made, |file| file.name.clone())
            .await
    })
    .await
}

#[utoipa::path(post, path = "/api/v1/backups/settings", request_body = BackupSettingsChange, responses((status = 200, body = Plan), (status = "4XX", body = Failure)))]
pub(crate) async fn set_backup(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Json(request): Json<BackupSettingsChange>,
) -> Answer<Plan> {
    let change = status.manager.set_backup(&request, &caller.name);
    if request.dry_run {
        return change.await.map(Json).map_err(Problem);
    }
    status
        .audited_with(&caller, "backup.settings", "", change, describe_plan)
        .await
}

/// The encrypted file.
#[utoipa::path(get, path = "/api/v1/backups/{name}/download", params(("name" = String, Path)), responses((status = 200, body = Vec<u8>, content_type = "application/octet-stream"), (status = "4XX", body = Failure)))]
pub(crate) async fn download_backup(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(name): Path<String>,
) -> Result<Response, Problem> {
    let path = status.manager.backup_path(&name).await.map_err(Problem)?;
    let file = tokio::fs::File::open(&path)
        .await
        .map_err(|error| Problem(Refusal::Unavailable(error.to_string())))?;
    status
        .record(&caller, "backup.download", &name, "ok", "")
        .await;
    let parts = stream::unfold(Some(file), |file| async {
        let mut file = file?;
        let mut part = vec![0; 64 * 1024];
        match file.read(&mut part).await {
            Ok(0) => None,
            Ok(length) => {
                part.truncate(length);
                Some((Ok(Bytes::from(part)), Some(file)))
            }
            Err(error) => Some((Err(error), None)),
        }
    });
    let headers = [
        (header::CONTENT_TYPE, "application/octet-stream".to_owned()),
        (
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{name}\""),
        ),
        (header::CACHE_CONTROL, "no-store".to_owned()),
    ];
    Ok((headers, Body::from_stream(parts)).into_response())
}

#[utoipa::path(post, path = "/api/v1/backups/{name}/remove", params(("name" = String, Path)), responses((status = 200, body = Done), (status = "4XX", body = Failure)))]
pub(crate) async fn remove_backup(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(name): Path<String>,
) -> Answer<Done> {
    let removed = status.manager.remove_backup(&name);
    status
        .audited_with(&caller, "backup.remove", &name, removed, |_| String::new())
        .await
}

/// Prepares a restore, which the next start of the service applies.
#[utoipa::path(post, path = "/api/v1/backups/{name}/restore", params(("name" = String, Path)), request_body = RestoreRequest, responses((status = 200, body = PendingRestore), (status = "4XX", body = Failure)))]
pub(crate) async fn restore_backup(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(name): Path<String>,
    Json(request): Json<RestoreRequest>,
) -> Answer<PendingRestore> {
    finish(async move {
        let staged = status
            .manager
            .stage_restore(&name, &request.passphrase, &caller.name);
        status
            .audited_with(&caller, "backup.restore", &name, staged, |_| {
                "waiting for the service to restart".into()
            })
            .await
    })
    .await
}

#[utoipa::path(post, path = "/api/v1/backups/cancel-restore", responses((status = 200, body = Done), (status = "4XX", body = Failure)))]
pub(crate) async fn cancel_restore(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
) -> Answer<Done> {
    let cancelled = status.manager.cancel_restore();
    status
        .audited_with(&caller, "backup.cancel", "", cancelled, |_| String::new())
        .await
}
