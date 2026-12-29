// SPDX-License-Identifier: AGPL-3.0-only
//! AI Advisor (EZ-13). It explains and suggests. It never changes anything.
//!
//! `look` collects data with the rights of the person who asks, `mask` hides what is sensitive,
//! `provider` talks to the company that an administrator chose, and `check` decides what of the
//! answer is shown. `ask` puts them together.

mod ask;
mod chat;
mod chat_check;
mod check;
mod look;
mod mask;
mod prompt;
mod provider;
mod ready;
mod tasks;

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::{Extension, Json};
use rakitra_client::{
    Advice, AdviceFeedback, AdvisorChange, AdvisorState, AskRequest, Chat, ChatPreview,
    ChatPreviewRequest, ChatRequest, ChatSummary, Done, Facts, FactsRequest, Failure, Plan,
};
use rakitra_rules::AdvisorConfig;

use crate::Status;
use crate::access::{Caller, Role, Scope, Who};
use crate::api::{Answer, Problem, describe_plan};
use crate::manager::Refusal;
pub(crate) use ask::Advisor;
use look::{Desk, Look};
use mask::Masked;
pub(crate) use provider::{check_key, project_of, read_key};
use ready::Subject;

type Shared = State<Arc<Status>>;

/// Rules of one event that similar events are looked up for.
const RULES: usize = 3;

/// What is looked at first for "What should I do first?".
const FIRST: [Look; 5] = [
    Look::SecurityCheck {},
    Look::Mistakes {},
    Look::Readiness {},
    Look::Applications { app: None },
    Look::Exceptions {},
];

/// Whether someone may ask. Tokens always need the permission.
fn may_ask(caller: &Caller, config: &AdvisorConfig) -> Result<(), Refusal> {
    let viewer = matches!(
        caller.who,
        Who::User {
            role: Role::Viewer,
            ..
        }
    );
    if viewer && config.viewers_may_ask {
        return caller.permit(Scope::EventsRead);
    }
    caller.permit(Scope::AdvisorAsk)
}

/// Whether someone may use the AI chat. It is a permission of its own, that viewers never have.
fn may_chat(caller: &Caller, config: &AdvisorConfig) -> Result<(), Refusal> {
    if !config.chats() {
        return Err(Refusal::Forbidden("the AI chat is off".into()));
    }
    caller.permit(Scope::AdvisorChat)
}

/// Whether the AI Advisor can be asked, how it is set up, and which companies there are.
#[utoipa::path(get, path = "/api/v1/advisor", responses((status = 200, body = AdvisorState), (status = "4XX", body = Failure)))]
pub(crate) async fn state(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
) -> Answer<AdvisorState> {
    let config = status.manager.config().await.advisor;
    let store = status.manager.store().map_err(Problem)?;
    let asked = store
        .questions()
        .await
        .map_err(|error| Problem(error.into()))?;
    let asked = u32::try_from(asked).unwrap_or(u32::MAX);
    let key = match (config.provider, &config.api_key_file) {
        (Some(provider), Some(file)) => read_key(provider, file).await.is_ok(),
        _ => false,
    };
    let chat = chat::state(&status, &caller, &config)
        .await
        .map_err(Problem)?;
    let details = caller.permit(Scope::ConfigRead).is_ok();
    Ok(Json(AdvisorState {
        enabled: config.enabled,
        may_ask: may_ask(&caller, &config).is_ok(),
        provider: config.provider,
        project: config.project.filter(|_| details),
        region: config.region.filter(|_| details),
        key,
        questions_per_day: config.questions_per_day,
        questions_left: config.questions_per_day.saturating_sub(asked),
        viewers_may_ask: config.viewers_may_ask,
        send_marked_values: config.send_marked_values,
        chat,
        model: config.model,
        providers: provider::providers(),
    }))
}

#[utoipa::path(post, path = "/api/v1/advisor", request_body = AdvisorChange, responses((status = 200, body = Plan), (status = "4XX", body = Failure)))]
pub(crate) async fn set_state(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Json(request): Json<AdvisorChange>,
) -> Answer<Plan> {
    let change = status.manager.set_advisor(&request, &caller.name);
    if request.dry_run {
        return change.await.map(Json).map_err(Problem);
    }
    let name = request.provider.name();
    status
        .audited_with(&caller, "advisor.change", name, change, describe_plan)
        .await
}

/// Sends a fixed sentence with these settings, and no data. Saves nothing.
#[utoipa::path(post, path = "/api/v1/advisor/test", request_body = AdvisorChange, responses((status = 200, body = Done), (status = "4XX", body = Failure)))]
pub(crate) async fn test(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Json(request): Json<AdvisorChange>,
) -> Answer<Done> {
    let test = async {
        let (config, key) = status.manager.advisor_to_test(&request).await?;
        let place = config.project.zip(config.region);
        let account = provider::Account::new(request.provider, &config.model, &key, place)
            .map_err(Refusal::Invalid)?;
        let message = ask::test(&status, account).await?;
        Ok(Done { message })
    };
    let name = request.provider.name();
    status.audited(&caller, "advisor.test", name, test).await
}

/// What the AI Advisor would send about a question, masked. Sends nothing.
#[utoipa::path(post, path = "/api/v1/advisor/facts", request_body = FactsRequest, responses((status = 200, body = Facts), (status = "4XX", body = Failure)))]
pub(crate) async fn facts(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Json(request): Json<FactsRequest>,
) -> Answer<Facts> {
    first_facts(&status, caller, &request)
        .await
        .map(Json)
        .map_err(Problem)
}

/// Asks the AI Advisor. The answer comes later, see `/api/v1/advisor/answers/{id}`.
#[utoipa::path(post, path = "/api/v1/advisor/ask", request_body = AskRequest, responses((status = 200, body = Advice), (status = "4XX", body = Failure)))]
pub(crate) async fn ask(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Json(request): Json<AskRequest>,
) -> Answer<Advice> {
    ask::start(&status, caller, &request)
        .await
        .map(Json)
        .map_err(Problem)
}

/// The last answer about an event that the caller may read.
#[utoipa::path(get, path = "/api/v1/advisor/events/{id}", params(("id" = String, Path)), responses((status = 200, body = Option<Advice>), (status = "4XX", body = Failure)))]
pub(crate) async fn about(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
) -> Answer<Option<Advice>> {
    ask::about(&status, &caller, &id)
        .await
        .map(Json)
        .map_err(Problem)
}

/// The last answer to "What should I do first?", for someone with the rights of the caller.
#[utoipa::path(get, path = "/api/v1/advisor/next", responses((status = 200, body = Option<Advice>), (status = "4XX", body = Failure)))]
pub(crate) async fn next(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
) -> Answer<Option<Advice>> {
    ask::next(&status, &caller).await.map(Json).map_err(Problem)
}

/// A rule, or an application where no rule blocks.
#[derive(Debug, serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct ReadyQuery {
    #[param(required = false)]
    rule: Option<String>,
    #[param(required = false)]
    app: Option<String>,
}

/// The last answer to "Can this rule start to block?", for someone with the rights of the caller.
#[utoipa::path(get, path = "/api/v1/advisor/ready", params(ReadyQuery), responses((status = 200, body = Option<Advice>), (status = "4XX", body = Failure)))]
pub(crate) async fn ready(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Query(query): Query<ReadyQuery>,
) -> Answer<Option<Advice>> {
    let request = FactsRequest {
        question: "ready".into(),
        rule: query.rule,
        app: query.app,
        ..FactsRequest::default()
    };
    ask::ready(&status, &caller, &request)
        .await
        .map(Json)
        .map_err(Problem)
}

#[utoipa::path(get, path = "/api/v1/advisor/answers/{id}", params(("id" = String, Path)), responses((status = 200, body = Advice), (status = "4XX", body = Failure)))]
pub(crate) async fn answer(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
) -> Answer<Advice> {
    ask::get(&status, &caller, &id)
        .await
        .map(Json)
        .map_err(Problem)
}

/// Ends a question that the caller asked. Nothing more is sent.
#[utoipa::path(post, path = "/api/v1/advisor/answers/{id}/stop", params(("id" = String, Path)), responses((status = 200, body = Advice), (status = "4XX", body = Failure)))]
pub(crate) async fn stop(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
) -> Answer<Advice> {
    ask::stop(&status, &caller, &id)
        .await
        .map(Json)
        .map_err(Problem)
}

/// Whether an answer helped. This stays on the server.
#[utoipa::path(post, path = "/api/v1/advisor/answers/{id}/feedback", params(("id" = String, Path)), request_body = AdviceFeedback, responses((status = 200, body = Done), (status = "4XX", body = Failure)))]
pub(crate) async fn rate(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
    Json(request): Json<AdviceFeedback>,
) -> Answer<Done> {
    ask::rate(&status, &caller, &id, request.helped)
        .await
        .map_err(Problem)?;
    Ok(Json(Done {
        message: "thank you, noted".into(),
    }))
}

/// Conversations of the caller with the AI chat, the newest first. Nobody can see those of others.
#[utoipa::path(get, path = "/api/v1/advisor/chats", responses((status = 200, body = [ChatSummary]), (status = "4XX", body = Failure)))]
pub(crate) async fn chats(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
) -> Answer<Vec<ChatSummary>> {
    chat::list(&status, &caller)
        .await
        .map(Json)
        .map_err(Problem)
}

/// Starts a conversation. The answer comes later, see `/api/v1/advisor/chats/{id}`.
#[utoipa::path(post, path = "/api/v1/advisor/chats", request_body = ChatRequest, responses((status = 200, body = Chat), (status = "4XX", body = Failure)))]
pub(crate) async fn start_chat(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Json(request): Json<ChatRequest>,
) -> Answer<Chat> {
    chat::say(&status, caller, None, &request.text)
        .await
        .map(Json)
        .map_err(Problem)
}

/// What would be sent of a message to the AI chat, masked. Sends nothing.
#[utoipa::path(post, path = "/api/v1/advisor/chat-preview", request_body = ChatPreviewRequest, responses((status = 200, body = ChatPreview), (status = "4XX", body = Failure)))]
pub(crate) async fn preview_chat(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Json(request): Json<ChatPreviewRequest>,
) -> Answer<ChatPreview> {
    chat::preview(&status, caller, &request)
        .await
        .map(Json)
        .map_err(Problem)
}

#[utoipa::path(get, path = "/api/v1/advisor/chats/{id}", params(("id" = String, Path)), responses((status = 200, body = Chat), (status = "4XX", body = Failure)))]
pub(crate) async fn read_chat(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
) -> Answer<Chat> {
    chat::get(&status, &caller, &id)
        .await
        .map(Json)
        .map_err(Problem)
}

/// Sends the next message of a conversation. All of it is sent again, masked.
#[utoipa::path(post, path = "/api/v1/advisor/chats/{id}", params(("id" = String, Path)), request_body = ChatRequest, responses((status = 200, body = Chat), (status = "4XX", body = Failure)))]
pub(crate) async fn continue_chat(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
    Json(request): Json<ChatRequest>,
) -> Answer<Chat> {
    chat::say(&status, caller, Some(&id), &request.text)
        .await
        .map(Json)
        .map_err(Problem)
}

/// Ends the answer to the last message. Nothing more is sent.
#[utoipa::path(post, path = "/api/v1/advisor/chats/{id}/stop", params(("id" = String, Path)), responses((status = 200, body = Chat), (status = "4XX", body = Failure)))]
pub(crate) async fn stop_chat(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
) -> Answer<Chat> {
    chat::stop(&status, &caller, &id)
        .await
        .map(Json)
        .map_err(Problem)
}

/// Deletes a conversation of the caller from this server. The company may keep what it received.
#[utoipa::path(post, path = "/api/v1/advisor/chats/{id}/delete", params(("id" = String, Path)), responses((status = 200, body = Done), (status = "4XX", body = Failure)))]
pub(crate) async fn delete_chat(
    State(status): Shared,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
) -> Answer<Done> {
    let delete = async {
        chat::delete(&status, &caller, &id).await?;
        Ok(Done {
            message: "deleted from this server".into(),
        })
    };
    status
        .audited(&caller, "advisor.chat-delete", &id, delete)
        .await
}

async fn first_facts(
    status: &Arc<Status>,
    caller: Caller,
    request: &FactsRequest,
) -> Result<Facts, Refusal> {
    let mut desk = Desk::open(status, caller).await?;
    let sheets = collect(&mut desk, request).await?;
    let facts = sheets.iter().zip(1..);
    Ok(Facts {
        facts: facts.map(|(sheet, number)| sheet.fact(number)).collect(),
        names: desk.names(),
    })
}

/// What a model gets to see before it looks at anything itself.
async fn collect(desk: &mut Desk, request: &FactsRequest) -> Result<Vec<Masked>, Refusal> {
    let mut sheets = Vec::new();
    match (request.question.as_str(), &request.event) {
        ("event", Some(code)) => about_event(desk, code, &mut sheets).await?,
        ("event", None) => return Err(Refusal::Invalid("give the ID of an event".into())),
        ("next", _) => {
            for look in FIRST {
                sheets.extend(allowed(desk.look(&look).await)?);
            }
            // The model is told that this is fact 1.
            let tasks = desk.tasks();
            sheets.insert(0, desk.list(&tasks));
        }
        ("ready", _) => sheets = desk.ready(&Subject::of(request)?).await?,
        (other, _) => {
            return Err(Refusal::Invalid(format!(
                "unknown question \"{other}\", use event, next, or ready"
            )));
        }
    }
    Ok(sheets)
}

/// Whether it was a real visitor.
async fn about_event(desk: &mut Desk, code: &str, sheets: &mut Vec<Masked>) -> Result<(), Refusal> {
    let known = desk.introduce(code).await?;
    let event = known.event.as_str().to_owned();
    sheets.push(
        desk.look(&Look::Event {
            event: event.clone(),
        })
        .await?,
    );
    for number in 0..known.rules.min(RULES) {
        let look = Look::Similar {
            event: event.clone(),
            rule: number + 1,
        };
        sheets.push(desk.look(&look).await?);
    }
    if let Some(visitor) = known.visitor {
        let visitor = visitor.as_str().into();
        sheets.push(desk.look(&Look::Visitor { visitor }).await?);
    }
    let app = Some(known.app.as_str().to_owned());
    sheets.extend(allowed(desk.look(&Look::Applications { app }).await)?);
    Ok(())
}

/// What the person may not see is left out of the first facts.
fn allowed(sheet: Result<Masked, Refusal>) -> Result<Option<Masked>, Refusal> {
    match sheet {
        Ok(sheet) => Ok(Some(sheet)),
        Err(Refusal::Forbidden(_)) => Ok(None),
        Err(other) => Err(other),
    }
}

#[cfg(test)]
mod ask_tests;
#[cfg(test)]
mod chat_tests;
#[cfg(test)]
mod measure;
#[cfg(test)]
mod pretend;
#[cfg(test)]
mod servers;
#[cfg(test)]
mod talks;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod trials;
