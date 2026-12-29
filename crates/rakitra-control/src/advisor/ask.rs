// SPDX-License-Identifier: AGPL-3.0-only
//! A question from start to end (EZ-13): the first facts, the conversation, the check, and the
//! stored answer. It runs on its own, so that the panel can show how far it is.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rakitra_client::{Advice, AdviceAnswer, AdviceStep, AskRequest, Fact, FactsRequest, KnownAs};
use rakitra_rules::AdvisorConfig;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::task::AbortHandle;

use super::chat::Chats;
use super::check::{self, Ground, check, check_next, check_ready, is_setting, named};
use super::look::{Desk, Look};
use super::mask::{Masked, Safe};
use super::prompt::Form;
use super::provider::{Account, Failure, Talk, is_tested, read_key};
use super::ready::{Subject, Trial};
use super::tasks::Tasks;
use super::{FIRST, collect, may_ask, prompt};
use crate::Status;
use crate::access::{Caller, Who};
use crate::manager::{RECENT, Refusal, next_day};
use crate::store::{DAY, Event, GroupKey, StoredAdvice, now};

type Outcome<T> = Result<T, Refusal>;

/// For the whole conversation.
const PATIENCE: Duration = Duration::from_secs(60);
/// Letters of data that one conversation may send.
const MOST_TEXT: usize = 60_000;
/// Turns that can be used for something else than looking: a wrong form, or text without a form.
const MISTAKES: usize = 2;

/// How long an answer that is not about an event is used again, when nothing new came up.
const FRESH: i64 = DAY;
/// How long it is shown.
const SHOWN: i64 = 7 * DAY;

/// What a question is about, and what our own checks need for it.
enum About {
    Event(Box<Event>, Ground),
    Next(Tasks),
    Ready(Trial),
}

impl About {
    fn event(&self) -> Option<&Event> {
        match self {
            Self::Event(event, _) => Some(event),
            Self::Next(_) | Self::Ready(_) => None,
        }
    }

    /// What an answer that is not about an event is stored under.
    fn key(&self) -> Option<String> {
        match self {
            Self::Ready(trial) => Some(trial.key()),
            Self::Event(..) | Self::Next(_) => None,
        }
    }

    fn check(
        &self,
        input: &serde_json::Value,
        facts: &[Fact],
    ) -> Result<AdviceAnswer, &'static str> {
        match self {
            Self::Event(_, ground) => check(input, facts, ground),
            Self::Next(tasks) => check_next(input, facts, tasks),
            Self::Ready(trial) => check_ready(input, facts, trial),
        }
    }
}

/// Questions that are being answered, one for each person, and the last one that went wrong.
#[derive(Default)]
pub(crate) struct Advisor {
    pub(super) chats: Chats,
    running: Mutex<HashMap<String, Running>>,
    /// A server that pretends to be every provider.
    #[cfg(test)]
    pub(super) pretend: Mutex<Option<String>>,
    #[cfg(test)]
    pub(super) patience: Mutex<Option<Duration>>,
    /// What a made-up server has to do.
    #[cfg(test)]
    pub(super) planted: Mutex<Option<super::tasks::Seen>>,
}

struct Running {
    advice: Advice,
    task: Option<AbortHandle>,
}

/// What is stored of an answer.
#[derive(Debug, Serialize, Deserialize)]
struct Content {
    looked: Vec<String>,
    facts: Vec<Fact>,
    names: Vec<KnownAs>,
    answer: AdviceAnswer,
}

/// What the conversation brought.
struct Done {
    answer: AdviceAnswer,
    facts: Vec<Fact>,
    /// The model that really answered.
    model: Option<String>,
}

pub(super) fn key_of(caller: &Caller) -> String {
    match &caller.who {
        Who::User { id, .. } => format!("user {id}"),
        Who::Token { hash } => format!("token {hash:?}"),
        Who::Local | Who::Nobody => format!("local {}", caller.name),
    }
}

fn no_answer() -> Refusal {
    Refusal::NotFound("there is no such answer".into())
}

impl Advisor {
    fn running(&self) -> MutexGuard<'_, HashMap<String, Running>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[cfg(not(test))]
    fn patience(&self) -> Duration {
        PATIENCE
    }

    #[cfg(test)]
    fn patience(&self) -> Duration {
        self.patience.lock().unwrap().unwrap_or(PATIENCE)
    }

    #[cfg(test)]
    pub(super) fn planted(&self) -> Option<super::tasks::Seen> {
        self.planted.lock().unwrap().clone()
    }

    pub(super) fn account(&self, account: Account) -> Account {
        #[cfg(test)]
        let account = {
            // A test that forgets this does not reach anyone.
            let base = self.pretend.lock().unwrap().clone();
            let base = base.unwrap_or_else(|| "http://127.0.0.1:1".into());
            account.pretend((base != super::measure::REAL).then_some(base))
        };
        account
    }

    /// Changes a question that is still being answered.
    fn update(&self, id: &str, change: impl FnOnce(&mut Advice)) {
        let mut running = self.running();
        let found = running.values_mut().find(|item| item.advice.id == id);
        if let Some(item) = found.filter(|item| item.advice.state == "thinking") {
            change(&mut item.advice);
        }
    }

    /// Takes the place of this person, unless they are waiting for an answer already.
    fn reserve(&self, person: &str, advice: &Advice) -> Outcome<()> {
        let mut running = self.running();
        if running
            .get(person)
            .is_some_and(|item| item.advice.state == "thinking")
        {
            return Err(Refusal::Throttled(
                "you already asked something. Wait for the answer, or stop it".into(),
            ));
        }
        let advice = advice.clone();
        running.insert(person.into(), Running { advice, task: None });
        Ok(())
    }

    fn release(&self, person: &str) {
        self.running().remove(person);
    }

    /// The question of this person, unless it was answered.
    fn of(&self, person: &str) -> Option<Advice> {
        let running = self.running();
        let item = running.get(person)?;
        (item.advice.state != "done").then(|| item.advice.clone())
    }
}

/// The settings, when the Advisor is on.
pub(super) async fn active(status: &Status) -> Outcome<AdvisorConfig> {
    let config = status.manager.config().await.advisor;
    if !config.enabled {
        return Err(Refusal::Invalid(
            "the AI Advisor is off. An admin can turn it on under Settings".into(),
        ));
    }
    Ok(config)
}

pub(super) async fn account(status: &Status, config: &AdvisorConfig) -> Outcome<Account> {
    let missing = || Refusal::Unavailable("the AI Advisor is not set up completely".into());
    let provider = config.provider.ok_or_else(missing)?;
    let file = config.api_key_file.as_ref().ok_or_else(missing)?;
    let key = read_key(provider, file)
        .await
        .map_err(|error| Refusal::Unavailable(format!("the API key: {error}")))?;
    let place = config.project.clone().zip(config.region.clone());
    let account =
        Account::new(provider, &config.model, &key, place).map_err(Refusal::Unavailable)?;
    Ok(status.advisor.account(account))
}

/// Starts a question. An earlier answer about the same facts is shown again.
pub(super) async fn start(
    status: &Arc<Status>,
    caller: Caller,
    request: &AskRequest,
) -> Outcome<Advice> {
    let config = active(status).await?;
    may_ask(&caller, &config)?;
    let mut desk = Desk::open(status, caller.clone()).await?;
    let wanted = FactsRequest {
        question: request.question.clone(),
        event: request.event.clone(),
        rule: request.rule.clone(),
        app: request.app.clone(),
    };
    let sheets = collect(&mut desk, &wanted).await?;
    let own = |answer, desk: &Desk| Advice {
        question: request.question.clone(),
        rule: request.rule.clone().filter(|_| request.question == "ready"),
        app: request.app.clone().filter(|_| request.question == "ready"),
        ..unsent(answer, &caller, &sheets, desk)
    };
    let about = if request.question == "next" {
        let tasks = desk.tasks();
        if tasks.list.is_empty() {
            return Ok(own(check::nothing(&tasks), &desk));
        }
        About::Next(tasks)
    } else if let Some(trial) = desk.trial() {
        if let Some(mut answer) = trial.own_answer() {
            let whole = trial.subject.app().is_some();
            answer.steps.retain(|step| check::may(step, whole, &caller));
            return Ok(own(answer, &desk));
        }
        About::Ready(trial)
    } else {
        let code = request.event.as_deref().unwrap_or_default();
        let event = status.manager.stored_event(code).await?;
        if !caller.sees(&event.app) {
            return Err(no_answer());
        }
        let ground = ground(status, &event, &caller).await?;
        About::Event(Box::new(event), ground)
    };
    let account = account(status, &config).await?;
    let question = match &about {
        About::Event(..) => {
            let sheets = sheets.iter().zip(1..);
            let sheets = sheets.map(|(sheet, number)| sheet.numbered(number).as_str().to_owned());
            fingerprint(&account, &sheets.collect::<String>())
        }
        About::Next(tasks) => fingerprint(&account, &tasks.fingerprint()),
        About::Ready(trial) => fingerprint(&account, &trial.fingerprint()),
    };
    if !request.again {
        let store = status.manager.store()?;
        let earlier = match about.event() {
            Some(event) => store.advice_about(event.id).await?,
            None => {
                store
                    .advice_on(about.key().as_deref(), now() - FRESH)
                    .await?
            }
        };
        let earlier = earlier.into_iter().find(|item| {
            item.question == question
                && match about.event() {
                    Some(event) => may_read(item, Some(&event.app), &caller),
                    None => is_for(item, needed(&about), &caller),
                }
        });
        if let Some(earlier) = earlier {
            return present(
                earlier,
                about.event().map(|event| event.code.clone()),
                &caller,
            );
        }
    }
    let id = crate::accounts::new_id()?;
    let advice = Advice {
        id: id.clone(),
        state: "thinking".into(),
        question: request.question.clone(),
        event: about.event().map(|event| event.code.clone()),
        rule: request.rule.clone().filter(|_| about.key().is_some()),
        app: request.app.clone().filter(|_| about.key().is_some()),
        time: now(),
        person: caller.name.clone(),
        provider: account.provider.name().into(),
        model: account.model.clone(),
        tested: is_tested(account.provider.id(), &account.model),
        looked: looked(&sheets, &desk.names()),
        ..Advice::default()
    };
    let person = key_of(&caller);
    status.advisor.reserve(&person, &advice)?;
    let counted = status.manager.store()?;
    match counted.count_question(config.questions_per_day).await {
        Ok(true) => {}
        other => {
            status.advisor.release(&person);
            other?;
            return Err(Refusal::Throttled(format!(
                "all {} questions of today were asked. More can be asked from {}, or an admin \
                 can raise the limit",
                config.questions_per_day,
                next_day()
            )));
        }
    }
    let work = answer(
        status.clone(),
        caller,
        advice.clone(),
        about,
        account,
        desk,
        sheets,
        question,
    );
    let work = tokio::spawn(work);
    let task = work.abort_handle();
    let (watching, asked) = (status.clone(), id.clone());
    tokio::spawn(async move {
        // Otherwise it would look as if it was still thinking.
        if work.await.is_err_and(|error| error.is_panic()) {
            watching.advisor.update(&asked, |advice| {
                advice.state = "failed".into();
                advice.error = Some("something went wrong in Rakitra WAF. Ask again".into());
            });
        }
    });
    if let Some(item) = status.advisor.running().get_mut(&person)
        && item.advice.id == advice.id
    {
        // It can have been stopped before this line.
        if item.advice.state == "stopped" {
            task.abort();
        }
        item.task = Some(task);
    }
    Ok(advice)
}

/// The same question about the same things, asked to the same model.
fn fingerprint(account: &Account, about: &str) -> String {
    let mut hash = Sha256::new();
    hash.update(account.provider.id());
    hash.update([0]);
    hash.update(&account.model);
    hash.update([0]);
    hash.update(about);
    hash.finalize()
        .iter()
        .fold(String::new(), |mut text, byte| {
            let _ = write!(text, "{byte:02x}");
            text
        })
}

/// Nothing is sent and nothing is stored, so there is no company and no ID.
fn unsent(answer: AdviceAnswer, caller: &Caller, sheets: &[Masked], desk: &Desk) -> Advice {
    let facts = sheets.iter().zip(1..);
    let names = desk.names();
    Advice {
        state: "done".into(),
        time: now(),
        person: caller.name.clone(),
        looked: looked(sheets, &names),
        answer: Some(answer),
        facts: facts.map(|(sheet, number)| sheet.fact(number)).collect(),
        names,
        ..Advice::default()
    }
}

fn looked(sheets: &[Masked], names: &[KnownAs]) -> Vec<String> {
    let sheets = sheets.iter().map(|sheet| named(sheet.about(), names));
    sheets.collect()
}

/// Looks up what our own checks need. Only in applications that this person may see.
async fn ground(status: &Status, event: &Event, caller: &Caller) -> Outcome<Ground> {
    let store = status.manager.store()?;
    let since = event.time.min(now()) - RECENT;
    let mut ground = Ground {
        setting: event.hits.iter().any(|(rule, _)| is_setting(rule)),
        client: event.client.is_some(),
        app: event.app.clone(),
        path: event.path.clone(),
        place: event
            .hits
            .first()
            .map_or_else(String::new, |(_, location)| check::place(location)),
        ..Ground::default()
    };
    for (rule, location) in &event.hits {
        let key = GroupKey {
            app: event.app.clone(),
            method: event.method.clone(),
            place: event.place.clone(),
            rule: rule.clone(),
            location: location.clone(),
        };
        let found = store.similar(&key, since).await?;
        ground.visitors = ground.visitors.max(found.visitors);
        ground.known_attack |= found.verdict.as_deref() == Some("attack");
    }
    if let Some(client) = &event.client {
        let visits = store.visitor(client, &caller.apps, since).await?;
        let own = |rule: &String| event.hits.iter().any(|(known, _)| known == rule);
        let others = visits.rules.iter().filter(|(rule, _)| !own(rule)).count();
        ground.other_rules = u64::try_from(others).unwrap_or(u64::MAX);
    }
    Ok(ground)
}

#[allow(clippy::too_many_arguments)]
async fn answer(
    status: Arc<Status>,
    caller: Caller,
    advice: Advice,
    about: About,
    account: Account,
    mut desk: Desk,
    sheets: Vec<Masked>,
    question: String,
) {
    let mut log = Vec::new();
    let patience = status.advisor.patience();
    let id = advice.id.clone();
    let tell = |looked: Vec<String>| {
        status
            .advisor
            .update(&id, |advice| advice.looked.extend(looked));
    };
    let talk = converse(
        account, &mut desk, sheets, &about, patience, &mut log, &tell,
    );
    let outcome = tokio::time::timeout(patience, talk)
        .await
        .unwrap_or_else(|_| {
            let seconds = patience.as_secs();
            Err(Failure(format!(
                "there was no answer within {seconds} seconds. Ask again, or choose a faster model"
            )))
        });
    let outcome = match outcome {
        Ok(done) => save(&status, &advice, &about, &desk, done, question).await,
        Err(failure) => Err(failure),
    };
    let who = format!("{}, {}", advice.provider, advice.model);
    let detail = format!("{who}, looked at: {}", log.join(", "));
    let (result, detail) = match &outcome {
        Ok(()) => ("ok", detail),
        Err(Failure(problem)) => ("refused", format!("{detail}. {problem}")),
    };
    status
        .record(&caller, "advisor.ask", &object(&advice), result, &detail)
        .await;
    status.advisor.update(&id, |advice| match outcome {
        Ok(()) => advice.state = "done".into(),
        Err(Failure(problem)) => {
            advice.state = "failed".into();
            advice.error = Some(problem);
        }
    });
}

/// What the audit log says that it was about.
fn object(advice: &Advice) -> String {
    let subject = advice.rule.as_ref().or(advice.app.as_ref());
    match (&advice.event, subject) {
        (Some(event), _) => event.clone(),
        (None, Some(name)) => format!("Can it start to block? {name}"),
        (None, None) => "What should I do first?".into(),
    }
}

async fn save(
    status: &Status,
    advice: &Advice,
    about: &About,
    desk: &Desk,
    done: Done,
    question: String,
) -> Result<(), Failure> {
    let names = desk.names();
    let facts = &done.facts;
    let content = Content {
        looked: facts
            .iter()
            .map(|fact| named(&fact.about, &names))
            .collect(),
        facts: done.facts,
        names,
        answer: done.answer,
    };
    let failed = |error: &dyn std::fmt::Display| {
        tracing::error!(%error, "an answer of the AI Advisor was not stored");
        Failure("the answer could not be stored. The event may have been deleted".into())
    };
    let stored = StoredAdvice {
        id: advice.id.clone(),
        event: about.event().map(|event| event.id),
        about: about.key(),
        time: advice.time,
        person: advice.person.clone(),
        provider: advice.provider.clone(),
        model: done.model.unwrap_or_else(|| advice.model.clone()),
        question,
        scopes: desk.scopes(),
        apps: desk.apps(),
        content: serde_json::to_string(&content).map_err(|error| failed(&error))?,
        helped: None,
    };
    let store = status.manager.store().map_err(|error| failed(&error))?;
    store
        .add_advice(&stored)
        .await
        .map_err(|error| failed(&error))
}

/// Notes what is sent, for the check and for the person who asked.
fn add(facts: &mut Vec<Fact>, sheet: &Masked) -> Safe {
    let number = u32::try_from(facts.len() + 1).unwrap_or(u32::MAX);
    facts.push(sheet.fact(number));
    sheet.numbered(number)
}

/// Lets the model read and look until it fills in the form.
async fn converse(
    account: Account,
    desk: &mut Desk,
    sheets: Vec<Masked>,
    about: &About,
    patience: Duration,
    log: &mut Vec<String>,
    tell: &(dyn Fn(Vec<String>) + Sync),
) -> Result<Done, Failure> {
    let mut facts = Vec::new();
    let first: Vec<_> = sheets.iter().map(|sheet| add(&mut facts, sheet)).collect();
    let mut size: usize = first.iter().map(|text| text.as_str().len()).sum();
    let (name, system, form) = match about {
        About::Event(..) => ("the event", prompt::EVENT, Form::Event),
        About::Next(_) => ("what can be done", prompt::NEXT, Form::Next),
        About::Ready(_) => ("what only records", prompt::READY, Form::Ready),
    };
    log.push(name.into());
    let system = Safe::fixed(system);
    let tools = prompt::tools(&desk.caller().scopes, form);
    let mut talk = Talk::new(account, system, tools, patience);
    talk.say(&Safe::join(first, "\n"));
    let mut looks = 0;
    let mut mistakes = 0;
    // Each turn looks at something or is a mistake, and both have a limit.
    for _ in 0..=prompt::LOOKS + MISTAKES {
        let reply = talk.turn().await?;
        let form = reply.calls.iter().find(|call| call.name == prompt::ANSWER);
        let problem = match form {
            Some(form) => match about.check(&form.input, &facts) {
                Ok(answer) => {
                    return Ok(Done {
                        answer,
                        facts,
                        model: talk.answered,
                    });
                }
                Err(problem) => Some(problem),
            },
            None => None,
        };
        if reply.calls.is_empty() {
            mistakes += 1;
            talk.say(&Safe::fixed(prompt::USE_ANSWER));
        }
        let mut wrong = problem.is_some();
        let mut results = Vec::new();
        for call in reply.calls {
            let text = if call.name == prompt::ANSWER {
                Safe::fixed(problem.unwrap_or(prompt::USE_ANSWER))
            } else if looks >= prompt::LOOKS || size >= MOST_TEXT {
                wrong = true;
                Safe::fixed(prompt::NO_LOOKS_LEFT)
            } else {
                looks += 1;
                let question = prompt::question(&call.input);
                match question.filter(|_| call.name == prompt::LOOK) {
                    None => Safe::fixed(prompt::NOT_A_QUESTION),
                    Some((name, look)) => {
                        // Ends the conversation when this person may no longer ask.
                        desk.still_allowed().await.map_err(ended)?;
                        log.push(name.into());
                        match desk.look(&look).await {
                            Ok(sheet) => {
                                tell(looked(std::slice::from_ref(&sheet), &desk.names()));
                                add(&mut facts, &sheet)
                            }
                            Err(Refusal::NotFound(_) | Refusal::Forbidden(_)) => {
                                Safe::fixed(prompt::NOTHING)
                            }
                            // The text of an error is not masked.
                            Err(_) => Safe::fixed("This cannot be read at the moment."),
                        }
                    }
                }
            };
            size += text.as_str().len();
            results.push((call, text));
        }
        if !results.is_empty() {
            talk.results(&results);
        }
        mistakes += usize::from(wrong);
        if mistakes > MISTAKES {
            break;
        }
    }
    Err(Failure(
        "the model did not fill in the answer as asked. Ask again, or choose another model".into(),
    ))
}

fn ended(_: Refusal) -> Failure {
    Failure("your access changed while the question was answered, so it was stopped".into())
}

/// Whether someone may see everything that an answer is based on.
fn may_read(advice: &StoredAdvice, app: Option<&str>, caller: &Caller) -> bool {
    let scopes = advice
        .scopes
        .iter()
        .all(|name| caller.scopes.iter().any(|scope| scope.name() == name));
    let apps = caller.apps.is_empty()
        || (!advice.apps.is_empty() && advice.apps.iter().all(|app| caller.sees(app)));
    scopes && apps && app.is_none_or(|app| caller.sees(app))
}

/// What is looked at when an answer needs it all. About a rule, nobody can ask with less.
fn needed(about: &About) -> &'static [Look] {
    match about {
        About::Next(_) => &FIRST,
        About::Event(..) | About::Ready(_) => &[],
    }
}

/// Whether an answer that is not about an event fits someone. They have to see the same: an
/// answer for someone who sees less would leave out what matters to them.
fn is_for(advice: &StoredAdvice, needed: &[Look], caller: &Caller) -> bool {
    let same = advice.apps.len() == caller.apps.len();
    let first = needed.iter().filter(|look| {
        let mut scopes = look.scopes().iter();
        scopes.all(|scope| caller.permit(*scope).is_ok())
    });
    let complete = first.flat_map(|look| look.scopes()).all(|scope| {
        let mut known = advice.scopes.iter();
        known.any(|name| name == scope.name())
    });
    same && complete && may_read(advice, None, caller)
}

/// An answer for one person: with real names, and only the steps that they can take.
fn present(stored: StoredAdvice, event: Option<String>, caller: &Caller) -> Outcome<Advice> {
    let content: Content = serde_json::from_str(&stored.content)
        .map_err(|error| Refusal::Unavailable(error.to_string()))?;
    let mut answer = content.answer;
    let names = &content.names;
    answer.summary = named(&answer.summary, names);
    for reason in &mut answer.reasons {
        reason.text = named(&reason.text, names);
    }
    let subject = stored.about.as_deref().and_then(Subject::read);
    let whole = matches!(subject, Some(Subject::App(_)));
    answer.steps.retain(|step| check::may(step, whole, caller));
    for step in &mut answer.steps {
        step.why = named(&step.why, names);
    }
    let provider = rakitra_rules::AdvisorProvider::ALL
        .into_iter()
        .find(|provider| provider.name() == stored.provider);
    let tested = provider.is_some_and(|provider| is_tested(provider.id(), &stored.model));
    Ok(Advice {
        id: stored.id,
        state: "done".into(),
        question: match (&event, &subject) {
            (Some(_), _) => "event",
            (None, Some(_)) => "ready",
            (None, None) => "next",
        }
        .into(),
        event,
        rule: subject.as_ref().and_then(Subject::rule),
        app: subject.as_ref().and_then(Subject::app),
        time: stored.time,
        person: stored.person,
        provider: stored.provider,
        model: stored.model,
        tested,
        looked: content.looked,
        error: None,
        answer: Some(answer),
        facts: content.facts,
        names: content.names,
        helped: stored.helped,
    })
}

/// The last answer about an event, or the question that this person is waiting for.
pub(super) async fn about(status: &Status, caller: &Caller, code: &str) -> Outcome<Option<Advice>> {
    let event = status.manager.stored_event(code).await;
    let event = event.ok().filter(|event| caller.sees(&event.app));
    let event = event.ok_or_else(|| {
        let code = code.trim().to_ascii_uppercase();
        Refusal::NotFound(format!("there is no event {code}"))
    })?;
    let own = status.advisor.of(&key_of(caller));
    if let Some(own) =
        own.filter(|own| own.event.as_ref() == Some(&event.code) && own.state == "thinking")
    {
        return Ok(Some(own));
    }
    let stored = status.manager.store()?.advice_about(event.id).await?;
    let stored = stored
        .into_iter()
        .find(|item| may_read(item, Some(&event.app), caller));
    stored
        .map(|stored| present(stored, Some(event.code.clone()), caller))
        .transpose()
}

/// The last answer to "What should I do first?" that fits this person, or the question that they
/// are waiting for.
pub(super) async fn next(status: &Arc<Status>, caller: &Caller) -> Outcome<Option<Advice>> {
    let own = status.advisor.of(&key_of(caller));
    if let Some(own) = own.filter(|own| own.question == "next" && own.state == "thinking") {
        return Ok(Some(own));
    }
    let store = status.manager.store()?;
    let stored = store.advice_on(None, now() - SHOWN).await?;
    let mut stored = stored.into_iter();
    let Some(stored) = stored.find(|item| is_for(item, &FIRST, caller)) else {
        return Ok(None);
    };
    let mut advice = present(stored, None, caller)?;
    // Something can have been done in the meantime.
    let mut desk = Desk::reading(status, caller.clone()).await?;
    let wanted = FactsRequest {
        question: "next".into(),
        ..FactsRequest::default()
    };
    collect(&mut desk, &wanted).await?;
    let open = desk.tasks();
    let steps = advice
        .answer
        .iter_mut()
        .flat_map(|answer| &mut answer.steps);
    for step in steps {
        let AdviceStep { step, task, .. } = step;
        if let Some(task) = task {
            task.done = !open.has(step, task);
        }
    }
    Ok(Some(advice))
}

/// The last answer about a rule that only records, or the question that this person is waiting for.
/// An answer from when there was less data, or fewer possible mistakes, no longer counts.
pub(super) async fn ready(
    status: &Arc<Status>,
    caller: &Caller,
    request: &FactsRequest,
) -> Outcome<Option<Advice>> {
    let subject = Subject::of(request)?;
    let own = status.advisor.of(&key_of(caller));
    let about =
        |own: &Advice| (own.rule.clone(), own.app.clone()) == (subject.rule(), subject.app());
    if let Some(own) =
        own.filter(|own| own.question == "ready" && own.state == "thinking" && about(own))
    {
        return Ok(Some(own));
    }
    let mut desk = Desk::reading(status, caller.clone()).await?;
    let (trial, _) = desk.records(&subject).await?;
    let store = status.manager.store()?;
    let stored = store.advice_on(Some(&trial.key()), now() - SHOWN).await?;
    let stored = stored.into_iter().find(|item| is_for(item, &[], caller));
    stored
        .map(|stored| present(stored, None, caller))
        .transpose()
}

async fn stored(
    status: &Status,
    caller: &Caller,
    id: &str,
) -> Outcome<(StoredAdvice, Option<String>)> {
    let store = status.manager.store()?;
    let stored = store.advice(id).await?.ok_or_else(no_answer)?;
    let event = match stored.event {
        Some(event) => Some(store.event_by_id(event).await?.ok_or_else(no_answer)?),
        None => None,
    };
    if !may_read(
        &stored,
        event.as_ref().map(|event| event.app.as_str()),
        caller,
    ) {
        return Err(no_answer());
    }
    Ok((stored, event.map(|event| event.code)))
}

pub(super) async fn get(status: &Status, caller: &Caller, id: &str) -> Outcome<Advice> {
    let own = status.advisor.of(&key_of(caller));
    if let Some(own) = own.filter(|own| own.id == id) {
        return Ok(own);
    }
    let (stored, event) = stored(status, caller, id).await?;
    present(stored, event, caller)
}

/// Ends a question of this person right away.
pub(super) async fn stop(status: &Status, caller: &Caller, id: &str) -> Outcome<Advice> {
    let stopped = {
        let mut running = status.advisor.running();
        let item = running.get_mut(&key_of(caller));
        item.filter(|item| item.advice.id == id && item.advice.state == "thinking")
            .map(|item| {
                if let Some(task) = &item.task {
                    task.abort();
                }
                item.advice.state = "stopped".into();
                item.advice.clone()
            })
    };
    let Some(advice) = stopped else {
        // It was faster.
        return get(status, caller, id).await;
    };
    let detail = format!("{}, {}, stopped", advice.provider, advice.model);
    status
        .record(caller, "advisor.ask", &object(&advice), "refused", &detail)
        .await;
    Ok(advice)
}

pub(super) async fn rate(status: &Status, caller: &Caller, id: &str, helped: bool) -> Outcome<()> {
    stored(status, caller, id).await?;
    status.manager.store()?.rate_advice(id, helped).await?;
    Ok(())
}

/// Whether these settings work. Sends a fixed sentence, and no data.
pub(super) async fn test(status: &Status, account: Account) -> Outcome<String> {
    let account = status.advisor.account(account);
    let name = account.provider.name();
    let model = account.model.clone();
    let system = Safe::fixed(prompt::TEST);
    let mut talk = Talk::new(account, system, prompt::ready(), Duration::from_secs(30));
    talk.say(&Safe::fixed(prompt::TEST));
    let reply = talk
        .turn()
        .await
        .map_err(|Failure(problem)| Refusal::Invalid(problem))?;
    if reply.calls.is_empty() {
        return Err(Refusal::Invalid(format!(
            "{name} answered, but {model} did not use the form. Choose another model"
        )));
    }
    Ok(format!(
        "{name} answered with {model}. No data of yours was sent."
    ))
}
