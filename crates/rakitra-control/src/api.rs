// SPDX-License-Identifier: AGPL-3.0-only
//! Handlers for everything but accounts. [`crate::Api`] decides who may call them.

use std::sync::Arc;

use axum::body::Body;
use axum::extract::{Form, Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use rakitra_client::{
    AccessChange, AccessOverview, AccessPlan, AccessRemoval, App, AppChange, AppCheck, AppDetail,
    AppOptions, AppRemoval, BlockPagePreview, Change, ClusterStatus, Done, Event, EventDetail,
    EventQuery, Exception, ExceptionPlan, Extension as Until, Failure, FalsePositive, Feeds,
    Finding, Health, Judgement, Lock, ModeChange, NewException, PatchChoice, Plan, Readiness,
    Reloaded, Replay, ReplayProgress, ReplayRequest, Rollback, RuleChange, RuleDetail, RuleSetInfo,
    RuleSummary, RuleText, RuleTextRequest, RuleTrial, RuleTrialRequest, SchemaFile, Software,
    SuggestionRequest, Suggestions, UpstreamAnswer, UpstreamTest, Version, VersionDetail,
};

use crate::Status;
use crate::access::Caller;
use crate::manager::{Own, Refusal};
use crate::upload;

type Shared = State<Arc<Status>>;
pub(crate) type Answer<T> = Result<Json<T>, Problem>;

pub(crate) struct Problem(pub Refusal);

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        let status = match self.0 {
            Refusal::Invalid(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Refusal::NotFound(_) => StatusCode::NOT_FOUND,
            Refusal::NeedsConsent(_) => StatusCode::CONFLICT,
            Refusal::Unavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
            Refusal::Unauthenticated(_) => StatusCode::UNAUTHORIZED,
            Refusal::Forbidden(_) => StatusCode::FORBIDDEN,
            Refusal::Throttled(_) => StatusCode::TOO_MANY_REQUESTS,
        };
        let error = self.0.to_string();
        (status, Json(Failure { error })).into_response()
    }
}

/// Hides applications that the caller may not see.
fn visible(caller: &Caller, app: &str, what: &str) -> Result<(), Problem> {
    if caller.sees(app) {
        return Ok(());
    }
    Err(Problem(Refusal::NotFound(format!("there is no {what}"))))
}

async fn event_visible(status: &Status, caller: &Caller, id: &str) -> Result<(), Problem> {
    let app = status.manager.event_app(id).await.map_err(Problem)?;
    visible(caller, &app, &format!("event {id}"))
}

/// Description of an exception for the audit log, if the caller may see it.
async fn exception_visible(status: &Status, caller: &Caller, id: i64) -> Result<String, Problem> {
    let all = status.manager.exceptions().await.map_err(Problem)?;
    let what = format!("exception {id}");
    match all.iter().find(|item| item.id == id) {
        Some(item) => {
            visible(caller, &item.app, &what)?;
            Ok(format!("{what}: {} {}", item.app, item.path))
        }
        None => Ok(what),
    }
}

#[utoipa::path(get, path = "/api/v1/health", responses((status = 200, body = Health)))]
pub(crate) async fn health(State(status): Shared) -> Json<Health> {
    Json(Health {
        status: "ok".into(),
        version: status.version.into(),
        uptime_seconds: status.started.elapsed().as_secs(),
        apps: status.manager.apps().len(),
    })
}

#[utoipa::path(get, path = "/api/v1/version", responses((status = 200, body = Software)))]
pub(crate) async fn version(State(status): Shared) -> Json<Software> {
    Json(Software {
        name: "rakitra-waf".into(),
        version: status.version.into(),
    })
}

#[utoipa::path(get, path = "/api/v1/apps", responses((status = 200, body = Vec<App>)))]
pub(crate) async fn apps(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
) -> Json<Vec<App>> {
    let mut apps = status.manager.apps_with_pauses().await;
    apps.retain(|app| caller.sees(&app.name));
    Json(apps)
}

/// The settings of an application.
#[utoipa::path(get, path = "/api/v1/apps/{name}", params(("name" = String, Path)), responses((status = 200, body = AppDetail), (status = "4XX", body = Failure)))]
pub(crate) async fn app(State(status): Shared, Path(name): Path<String>) -> Answer<AppDetail> {
    status.manager.app(&name).await.map(Json).map_err(Problem)
}

/// Adds an application.
#[utoipa::path(post, path = "/api/v1/apps", request_body = AppChange, responses((status = 200, body = Plan), (status = "4XX", body = Failure)))]
pub(crate) async fn add_app(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Json(request): Json<AppChange>,
) -> Answer<Plan> {
    let change = status.manager.add_app(&request, &caller.name);
    if request.dry_run {
        return change.await.map(Json).map_err(Problem);
    }
    let name = request.settings["name"].as_str().unwrap_or_default();
    status
        .audited_with(&caller, "app.add", name, change, describe_plan)
        .await
}

/// Changes the settings of an application.
#[utoipa::path(post, path = "/api/v1/apps/{name}", request_body = AppChange, params(("name" = String, Path)), responses((status = 200, body = Plan), (status = "4XX", body = Failure)))]
pub(crate) async fn set_app(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(name): Path<String>,
    Json(request): Json<AppChange>,
) -> Answer<Plan> {
    let change = status.manager.set_app(&name, &request, &caller.name);
    if request.dry_run {
        return change.await.map(Json).map_err(Problem);
    }
    status
        .audited_with(&caller, "app.change", &name, change, describe_plan)
        .await
}

/// Removes an application. Its visitors are refused from then on.
#[utoipa::path(post, path = "/api/v1/apps/{name}/remove", request_body = AppRemoval, params(("name" = String, Path)), responses((status = 200, body = Plan), (status = "4XX", body = Failure)))]
pub(crate) async fn remove_app(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(name): Path<String>,
    Json(request): Json<AppRemoval>,
) -> Answer<Plan> {
    let change = status.manager.remove_app(&name, &request, &caller.name);
    if request.dry_run {
        return change.await.map(Json).map_err(Problem);
    }
    status
        .audited_with(&caller, "app.remove", &name, change, describe_plan)
        .await
}

/// Who is locked out of an application after failed logins.
#[utoipa::path(get, path = "/api/v1/apps/{name}/locks", params(("name" = String, Path)), responses((status = 200, body = Vec<Lock>), (status = "4XX", body = Failure)))]
pub(crate) async fn locks(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(name): Path<String>,
) -> Answer<Vec<Lock>> {
    visible(&caller, &name, &format!("application \"{name}\""))?;
    Ok(Json(status.manager.locks(&name)))
}

/// Lets someone who is locked out try again.
#[utoipa::path(post, path = "/api/v1/apps/{name}/locks/{id}/unlock", params(("name" = String, Path), ("id" = String, Path)), responses((status = 200, body = Done), (status = "4XX", body = Failure)))]
pub(crate) async fn unlock(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path((name, id)): Path<(String, String)>,
) -> Answer<Done> {
    visible(&caller, &name, &format!("application \"{name}\""))?;
    let change = async { status.manager.unlock(&name, &id) };
    let done = status.audited(&caller, "app.unlock", &name, change);
    done.await
}

/// What can be chosen for a new application.
#[utoipa::path(get, path = "/api/v1/app-options", responses((status = 200, body = AppOptions), (status = "4XX", body = Failure)))]
pub(crate) async fn app_options(State(status): Shared) -> Json<AppOptions> {
    Json(status.manager.app_options().await)
}

/// Sends one request to an upstream, which does not have to be in use yet.
#[utoipa::path(post, path = "/api/v1/upstream-test", request_body = UpstreamTest, responses((status = 200, body = UpstreamAnswer), (status = "4XX", body = Failure)))]
pub(crate) async fn test_upstream(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Json(request): Json<UpstreamTest>,
) -> Answer<UpstreamAnswer> {
    let test = status.manager.test_upstream(&request);
    // It reaches places in the network of the server, so it can be traced.
    status
        .audited(&caller, "app.test-upstream", &request.address, test)
        .await
}

/// Visits an application through the proxy, once with a harmless attack.
#[utoipa::path(post, path = "/api/v1/apps/{name}/check", params(("name" = String, Path)), responses((status = 200, body = AppCheck), (status = "4XX", body = Failure)))]
pub(crate) async fn check_app(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(name): Path<String>,
) -> Answer<AppCheck> {
    visible(&caller, &name, &format!("application \"{name}\""))?;
    let check = status.manager.check_app(&name);
    status.audited(&caller, "app.check", &name, check).await
}

/// Changes whether an application blocks, records or is not protected for a while.
#[utoipa::path(post, path = "/api/v1/apps/{name}/mode", request_body = ModeChange, params(("name" = String, Path)), responses((status = 200, body = Plan), (status = "4XX", body = Failure)))]
pub(crate) async fn set_mode(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(name): Path<String>,
    Json(request): Json<ModeChange>,
) -> Answer<Plan> {
    visible(&caller, &name, &format!("application \"{name}\""))?;
    let change = status.manager.set_mode(&name, &request, &caller.name);
    if request.dry_run {
        return change.await.map(Json).map_err(Problem);
    }
    let detail = |plan: &Plan| match request.reason.trim() {
        "" => describe_plan(plan),
        reason => format!("{}, reason: {reason}", describe_plan(plan)),
    };
    status
        .audited_with(&caller, "app.mode", &name, change, detail)
        .await
}

/// The rules, with how often they matched in the last 7 days.
#[utoipa::path(get, path = "/api/v1/rules", responses((status = 200, body = Vec<RuleSummary>), (status = "4XX", body = Failure)))]
pub(crate) async fn rules(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
) -> Answer<Vec<RuleSummary>> {
    let rules = status.manager.rules(&caller.apps).await;
    rules.map(Json).map_err(Problem)
}

/// The settings of a rule.
#[utoipa::path(get, path = "/api/v1/rules/{id}", params(("id" = String, Path)), responses((status = 200, body = RuleDetail), (status = "4XX", body = Failure)))]
pub(crate) async fn rule(State(status): Shared, Path(id): Path<String>) -> Answer<RuleDetail> {
    status.manager.rule(&id).await.map(Json).map_err(Problem)
}

/// Adds a rule, which starts by only recording.
#[utoipa::path(post, path = "/api/v1/rules", request_body = RuleChange, responses((status = 200, body = Plan), (status = "4XX", body = Failure)))]
pub(crate) async fn add_rule(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Json(request): Json<RuleChange>,
) -> Answer<Plan> {
    let change = status.manager.add_rule(&request, &caller.name);
    if request.dry_run {
        return change.await.map(Json).map_err(Problem);
    }
    let id = request.settings["id"].as_str().unwrap_or_default();
    status
        .audited_with(&caller, "rule.add", id, change, describe_plan)
        .await
}

/// Changes a rule.
#[utoipa::path(post, path = "/api/v1/rules/{id}", request_body = RuleChange, params(("id" = String, Path)), responses((status = 200, body = Plan), (status = "4XX", body = Failure)))]
pub(crate) async fn set_rule(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
    Json(request): Json<RuleChange>,
) -> Answer<Plan> {
    let change = status.manager.set_rule(&id, &request, &caller.name);
    if request.dry_run {
        return change.await.map(Json).map_err(Problem);
    }
    status
        .audited_with(&caller, "rule.change", &id, change, describe_plan)
        .await
}

/// Removes a rule.
#[utoipa::path(post, path = "/api/v1/rules/{id}/remove", request_body = AppRemoval, params(("id" = String, Path)), responses((status = 200, body = Plan), (status = "4XX", body = Failure)))]
pub(crate) async fn remove_rule(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
    Json(request): Json<AppRemoval>,
) -> Answer<Plan> {
    let change = status.manager.remove_rule(&id, &request, &caller.name);
    if request.dry_run {
        return change.await.map(Json).map_err(Problem);
    }
    status
        .audited_with(&caller, "rule.remove", &id, change, describe_plan)
        .await
}

/// Writes a rule as YAML, or reads one from it.
#[utoipa::path(post, path = "/api/v1/rule-text", request_body = RuleTextRequest, responses((status = 200, body = RuleText), (status = "4XX", body = Failure)))]
pub(crate) async fn rule_text(
    State(status): Shared,
    Json(request): Json<RuleTextRequest>,
) -> Answer<RuleText> {
    status
        .manager
        .rule_text(&request)
        .map(Json)
        .map_err(Problem)
}

/// Tries a rule on a request that is not sent anywhere.
#[utoipa::path(post, path = "/api/v1/rule-test", request_body = RuleTrialRequest, responses((status = 200, body = RuleTrial), (status = "4XX", body = Failure)))]
pub(crate) async fn try_rule(
    State(status): Shared,
    Json(request): Json<RuleTrialRequest>,
) -> Answer<RuleTrial> {
    let trial = status.manager.try_rule(&request).await;
    trial.map(Json).map_err(Problem)
}

/// Addresses, countries and networks that are refused or allowed.
#[utoipa::path(get, path = "/api/v1/access", responses((status = 200, body = AccessOverview), (status = "4XX", body = Failure)))]
pub(crate) async fn access(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
) -> Answer<AccessOverview> {
    let access = status.manager.access(&caller.apps).await;
    access.map(Json).map_err(Problem)
}

/// Refuses or allows clients.
#[utoipa::path(post, path = "/api/v1/access", request_body = AccessChange, responses((status = 200, body = AccessPlan), (status = "4XX", body = Failure)))]
pub(crate) async fn add_access(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Json(mut request): Json<AccessChange>,
) -> Answer<AccessPlan> {
    request.app = caller.choose_app(request.app).map_err(Problem)?;
    let own = own_address(&caller, request.own_address.as_deref());
    let change = status.manager.add_access(&request, &caller.name, own);
    if request.dry_run {
        return change.await.map(Json).map_err(Problem);
    }
    let app = request.app.as_deref().unwrap_or("all applications");
    let object = format!("{} {} in {app}", request.list, request.kind);
    status
        .audited_with(&caller, "access.add", &object, change, describe_access)
        .await
}

/// Removes entries that were added while the server was running.
#[utoipa::path(post, path = "/api/v1/access/remove", request_body = AccessRemoval, responses((status = 200, body = AccessPlan), (status = "4XX", body = Failure)))]
pub(crate) async fn remove_access(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Json(request): Json<AccessRemoval>,
) -> Answer<AccessPlan> {
    let own = own_address(&caller, request.own_address.as_deref());
    let manager = &status.manager;
    let change = manager.remove_access(&request, &caller.name, &caller.apps, own);
    if request.dry_run {
        return change.await.map(Json).map_err(Problem);
    }
    let object = format!("{} entries", request.ids.len());
    status
        .audited_with(&caller, "access.remove", &object, change, describe_access)
        .await
}

/// Uses another GeoIP database, for `country` or `asn`.
#[utoipa::path(post, path = "/api/v1/geoip/{kind}", request_body(content = Vec<u8>, content_type = "application/octet-stream"), params(("kind" = String, Path)), responses((status = 200, body = Done), (status = "4XX", body = Failure)))]
pub(crate) async fn install_database(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(kind): Path<String>,
    body: Body,
) -> Answer<Done> {
    let change = async {
        let path = status.manager.upload_path(&kind)?;
        let upload = upload::Upload::receive(path, body).await?;
        let manager = &status.manager;
        manager
            .install_database(&kind, upload.path(), &caller.name)
            .await
    };
    status
        .audited(&caller, "geoip.install", &kind, change)
        .await
}

/// Reads the configuration file again. The current one stays active when it is invalid.
#[utoipa::path(post, path = "/api/v1/config/reload", responses((status = 200, body = Reloaded), (status = "4XX", body = Failure)))]
pub(crate) async fn reload(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
) -> Answer<Reloaded> {
    let change = status.manager.reload(&caller.name);
    status
        .audited_with(&caller, "config.reload", "from file", change, |done| {
            done.warnings.join("; ")
        })
        .await
}

/// Checks a new configuration, writes it to the file and uses it.
#[utoipa::path(post, path = "/api/v1/config/apply", request_body = Change, responses((status = 200, body = Plan), (status = "4XX", body = Failure)))]
pub(crate) async fn apply(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Json(request): Json<Change>,
) -> Answer<Plan> {
    let change = status.manager.apply(&request, &caller.name);
    if request.dry_run {
        return change.await.map(Json).map_err(Problem);
    }
    let object = request.note.clone();
    status
        .audited_with(&caller, "config.apply", &object, change, describe_plan)
        .await
}

/// Goes back to an earlier version, as a new version.
#[utoipa::path(post, path = "/api/v1/config/rollback", request_body = Rollback, responses((status = 200, body = Plan), (status = "4XX", body = Failure)))]
pub(crate) async fn rollback(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Json(request): Json<Rollback>,
) -> Answer<Plan> {
    let change = status.manager.rollback(&request, &caller.name);
    if request.dry_run {
        return change.await.map(Json).map_err(Problem);
    }
    let object = format!("to version {}", request.version);
    status
        .audited_with(&caller, "config.rollback", &object, change, describe_plan)
        .await
}

/// The newest versions of the configuration first.
#[utoipa::path(get, path = "/api/v1/config/versions", responses((status = 200, body = Vec<Version>), (status = "4XX", body = Failure)))]
pub(crate) async fn versions(State(status): Shared) -> Answer<Vec<Version>> {
    status.manager.versions().await.map(Json).map_err(Problem)
}

/// One version of the configuration.
#[utoipa::path(get, path = "/api/v1/config/versions/{id}", params(("id" = i64, Path)), responses((status = 200, body = VersionDetail), (status = "4XX", body = Failure)))]
pub(crate) async fn stored_version(
    State(status): Shared,
    Path(id): Path<i64>,
) -> Answer<VersionDetail> {
    status.manager.version(id).await.map(Json).map_err(Problem)
}

/// Requests that matched a rule, the newest first.
#[utoipa::path(post, path = "/api/v1/events/search", request_body = EventQuery, responses((status = 200, body = Vec<Event>), (status = "4XX", body = Failure)))]
pub(crate) async fn events(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Json(mut request): Json<EventQuery>,
) -> Answer<Vec<Event>> {
    request.app = caller.choose_app(request.app).map_err(Problem)?;
    status
        .manager
        .events(&request)
        .await
        .map(Json)
        .map_err(Problem)
}

/// Why a request was blocked.
#[utoipa::path(get, path = "/api/v1/events/{id}", params(("id" = String, Path)), responses((status = 200, body = EventDetail), (status = "4XX", body = Failure)))]
pub(crate) async fn event(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
) -> Answer<EventDetail> {
    event_visible(&status, &caller, &id).await?;
    status.manager.event(&id).await.map(Json).map_err(Problem)
}

/// Records whether events like this one are attacks or mistakes.
#[utoipa::path(post, path = "/api/v1/events/{id}/judge", request_body = Judgement, params(("id" = String, Path)), responses((status = 200, body = Done), (status = "4XX", body = Failure)))]
pub(crate) async fn judge(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
    Json(request): Json<Judgement>,
) -> Answer<Done> {
    event_visible(&status, &caller, &id).await?;
    let object = format!("{id} as {}", request.verdict);
    let change = status.manager.judge(&id, &request, &caller.name);
    status
        .audited(&caller, "event.judge", &object, change)
        .await
}

/// Groups of events that may be mistakes.
#[utoipa::path(get, path = "/api/v1/false-positives", responses((status = 200, body = Vec<FalsePositive>), (status = "4XX", body = Failure)))]
pub(crate) async fn false_positives(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
) -> Answer<Vec<FalsePositive>> {
    let mut list = status.manager.false_positives().await.map_err(Problem)?;
    list.retain(|item| caller.sees(&item.app));
    Ok(Json(list))
}

/// All exceptions, also those that ended.
#[utoipa::path(get, path = "/api/v1/exceptions", responses((status = 200, body = Vec<Exception>), (status = "4XX", body = Failure)))]
pub(crate) async fn exceptions(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
) -> Answer<Vec<Exception>> {
    let mut list = status.manager.exceptions().await.map_err(Problem)?;
    list.retain(|item| caller.sees(&item.app));
    Ok(Json(list))
}

/// Adds a narrow exception that ends, or shows its effect.
#[utoipa::path(post, path = "/api/v1/exceptions", request_body = NewException, responses((status = 200, body = ExceptionPlan), (status = "4XX", body = Failure)))]
pub(crate) async fn add_exception(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Json(request): Json<NewException>,
) -> Answer<ExceptionPlan> {
    if let Some(app) = &request.app {
        visible(&caller, app, &format!("application \"{app}\""))?;
    }
    if let Some(event) = &request.event {
        event_visible(&status, &caller, event).await?;
    }
    let change = status.manager.add_exception(&request, &caller.name);
    if request.dry_run {
        return change.await.map(Json).map_err(Problem);
    }
    let object = request.reason.clone();
    status
        .audited_with(&caller, "exception.add", &object, change, |plan| {
            let new = &plan.exception;
            let rules = new.rules.join(", ");
            format!("number {}: {} {} rules {rules}", new.id, new.app, new.path)
        })
        .await
}

/// Changes when an exception ends.
#[utoipa::path(post, path = "/api/v1/exceptions/{id}/extend", request_body = Until, params(("id" = i64, Path)), responses((status = 200, body = Done), (status = "4XX", body = Failure)))]
pub(crate) async fn extend_exception(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(id): Path<i64>,
    Json(request): Json<Until>,
) -> Answer<Done> {
    let object = exception_visible(&status, &caller, id).await?;
    let change = status.manager.extend_exception(id, &request, &caller.name);
    status
        .audited(&caller, "exception.extend", &object, change)
        .await
}

/// Ends an exception now.
#[utoipa::path(post, path = "/api/v1/exceptions/{id}/revoke", params(("id" = i64, Path)), responses((status = 200, body = Done), (status = "4XX", body = Failure)))]
pub(crate) async fn revoke_exception(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(id): Path<i64>,
) -> Answer<Done> {
    let object = exception_visible(&status, &caller, id).await?;
    let change = status.manager.revoke_exception(id, &caller.name);
    status
        .audited(&caller, "exception.revoke", &object, change)
        .await
}

/// Tries a configuration on recorded requests, without sending them to an application.
#[utoipa::path(post, path = "/api/v1/replay", request_body = ReplayRequest, responses((status = 200, body = Replay), (status = "4XX", body = Failure)))]
pub(crate) async fn replay_recordings(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Json(mut request): Json<ReplayRequest>,
) -> Answer<Replay> {
    request.app = caller.choose_app(request.app).map_err(Problem)?;
    status
        .manager
        .replay(&request)
        .await
        .map(Json)
        .map_err(Problem)
}

/// How far the replay is that was asked for with this id.
#[utoipa::path(get, path = "/api/v1/replay/{id}", params(("id" = String, Path)), responses((status = 200, body = ReplayProgress), (status = "4XX", body = Failure)))]
pub(crate) async fn replay_progress(
    State(status): Shared,
    Path(id): Path<String>,
) -> Json<ReplayProgress> {
    Json(status.manager.replay_progress(&id))
}

/// A form, because its answer is shown in a frame.
#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(crate) struct PreviewForm {
    /// `BlockPagePreview` as JSON.
    preview: String,
}

/// The page that visitors would see. Scripts and images of other sites do not work in it.
#[utoipa::path(post, path = "/api/v1/block-page-preview", request_body(content = PreviewForm, content_type = "application/x-www-form-urlencoded"), responses((status = 200, body = String, content_type = "text/html"), (status = "4XX", body = String, content_type = "text/plain")))]
pub(crate) async fn preview_block_page(
    State(status): Shared,
    Form(form): Form<PreviewForm>,
) -> Response {
    let preview = serde_json::from_str::<BlockPagePreview>(&form.preview)
        .map_err(|error| Refusal::Invalid(format!("preview: {error}")));
    let (code, content_type, body) =
        match preview.and_then(|preview| status.manager.preview_block_page(&preview)) {
            Ok(page) => (StatusCode::OK, "text/html; charset=utf-8", page),
            Err(refusal) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "text/plain; charset=utf-8",
                refusal.to_string().into_bytes(),
            ),
        };
    // The page comes from an administrator, but it must not be able to use the panel.
    let policy = "sandbox; default-src 'none'; style-src 'unsafe-inline'; img-src data:; \
                  frame-ancestors 'self'; form-action 'none'; base-uri 'none'";
    let headers = [
        (header::CONTENT_TYPE, content_type),
        (header::CONTENT_SECURITY_POLICY, policy),
    ];
    (code, headers, body).into_response()
}

/// Which rules that only record could block.
#[utoipa::path(get, path = "/api/v1/readiness", responses((status = 200, body = Vec<Readiness>), (status = "4XX", body = Failure)))]
pub(crate) async fn readiness(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
) -> Answer<Vec<Readiness>> {
    let mut list = status.manager.readiness().await.map_err(Problem)?;
    list.retain(|item| caller.sees(&item.app));
    Ok(Json(list))
}

/// Looks for ways around the protection. Changes nothing.
#[utoipa::path(get, path = "/api/v1/doctor", responses((status = 200, body = Vec<Finding>)))]
pub(crate) async fn examine(State(status): Shared) -> Json<Vec<Finding>> {
    Json(status.manager.doctor().await)
}

/// Where the person is who sent a request.
fn own_address(caller: &Caller, told: Option<&str>) -> Own {
    let told = told.and_then(|address| address.parse::<std::net::IpAddr>().ok());
    if let Some(address) = told {
        return Own::Known(address);
    }
    match (caller.interface, caller.address.parse::<std::net::IpAddr>()) {
        ("web", Ok(address)) if !address.is_loopback() => Own::Known(address),
        ("web", _) => Own::Hidden,
        _ => Own::None,
    }
}

fn describe_access(plan: &AccessPlan) -> String {
    let entries = plan.entries.iter().take(20);
    let values: Vec<_> = entries.map(|entry| entry.value.as_str()).collect();
    let more = plan.entries.len() - values.len();
    let more = (more > 0).then(|| format!(" and {more} more"));
    format!("{}{}", values.join(", "), more.unwrap_or_default())
}

pub(crate) fn describe_plan(plan: &Plan) -> String {
    match plan.version {
        Some(version) if plan.loosened.is_empty() => format!("version {version}"),
        Some(version) => format!("version {version}, loosened: {}", plan.loosened.join("; ")),
        None => "no changes".into(),
    }
}

/// Threat feeds and virtual patch packages.
#[utoipa::path(get, path = "/api/v1/feeds", responses((status = 200, body = Feeds), (status = "4XX", body = Failure)))]
pub(crate) async fn feeds(State(status): Shared) -> Answer<Feeds> {
    status.manager.feeds().await.map(Json).map_err(Problem)
}

/// Downloads and verifies the patch package. Nothing is applied.
#[utoipa::path(post, path = "/api/v1/feeds/patches/check", responses((status = 200, body = Feeds), (status = "4XX", body = Failure)))]
pub(crate) async fn check_patches(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
) -> Answer<Feeds> {
    let change = status.manager.check_patches();
    status.audited(&caller, "patch.check", "feed", change).await
}

/// Applies a virtual patch in one mode, or removes it.
#[utoipa::path(post, path = "/api/v1/feeds/patches/{id}", params(("id" = String, Path)), request_body = PatchChoice, responses((status = 200, body = Feeds), (status = "4XX", body = Failure)))]
pub(crate) async fn set_patch(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
    Json(choice): Json<PatchChoice>,
) -> Answer<Feeds> {
    let action = match choice.mode {
        Some(_) => "patch.apply",
        None => "patch.remove",
    };
    let change = status.manager.set_patch(&id, choice.mode.as_deref());
    status.audited(&caller, action, &id, change).await
}

/// The rule sets, and which of their lines have no effect.
#[utoipa::path(get, path = "/api/v1/rule-sets", responses((status = 200, body = Vec<RuleSetInfo>), (status = "4XX", body = Failure)))]
pub(crate) async fn rule_sets(State(status): Shared) -> Json<Vec<RuleSetInfo>> {
    Json(status.manager.rule_sets().await)
}

/// The OpenAPI document learned from the traffic of an application.
#[utoipa::path(get, path = "/api/v1/apps/{name}/schema", params(("name" = String, Path)), responses((status = 200, body = Object), (status = "4XX", body = Failure)))]
pub(crate) async fn schema(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(name): Path<String>,
) -> Answer<serde_json::Value> {
    visible(&caller, &name, &format!("application \"{name}\""))?;
    status
        .manager
        .learned_schema(&name)
        .await
        .map(Json)
        .map_err(Problem)
}

/// Saves a checked OpenAPI document, for `api.schema.file`.
#[utoipa::path(post, path = "/api/v1/apps/{name}/schema/approve", params(("name" = String, Path)), request_body = Object, responses((status = 200, body = SchemaFile), (status = "4XX", body = Failure)))]
pub(crate) async fn save_schema(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(name): Path<String>,
    Json(document): Json<serde_json::Value>,
) -> Answer<SchemaFile> {
    visible(&caller, &name, &format!("application \"{name}\""))?;
    let change = status.manager.save_schema(&name, &document);
    status
        .audited(&caller, "schema.approve", &name, change)
        .await
}

#[utoipa::path(get, path = "/api/v1/cluster", responses((status = 200, body = ClusterStatus), (status = "4XX", body = Failure)))]
pub(crate) async fn cluster(State(status): Shared) -> Json<ClusterStatus> {
    Json(status.manager.cluster_status().await)
}

#[utoipa::path(get, path = "/api/v1/suggestions", responses((status = 200, body = Suggestions), (status = "4XX", body = Failure)))]
pub(crate) async fn suggestions(State(status): Shared) -> Json<Suggestions> {
    Json(status.manager.suggestions().await)
}

/// Asks the model for rules and tries them on recorded requests. Nothing is applied.
#[utoipa::path(post, path = "/api/v1/suggestions", request_body = SuggestionRequest, responses((status = 200, body = Suggestions), (status = "4XX", body = Failure)))]
pub(crate) async fn suggest(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Json(request): Json<SuggestionRequest>,
) -> Answer<Suggestions> {
    let change = status.manager.suggest(&request);
    let app = request.app.as_deref().unwrap_or("*");
    status.audited(&caller, "suggestion.ask", app, change).await
}

#[utoipa::path(post, path = "/api/v1/suggestions/{id}/approve", params(("id" = u64, Path)), responses((status = 200, body = Plan), (status = "4XX", body = Failure)))]
pub(crate) async fn approve_suggestion(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(id): Path<u64>,
) -> Answer<Plan> {
    let change = status.manager.approve_suggestion(id, &caller.name);
    status
        .audited(&caller, "suggestion.approve", &id.to_string(), change)
        .await
}

#[utoipa::path(post, path = "/api/v1/suggestions/{id}/remove", params(("id" = u64, Path)), responses((status = 200, body = Suggestions), (status = "4XX", body = Failure)))]
pub(crate) async fn remove_suggestion(
    State(status): Shared,
    Path(id): Path<u64>,
) -> Json<Suggestions> {
    status.manager.remove_suggestion(id);
    Json(status.manager.suggestions().await)
}
