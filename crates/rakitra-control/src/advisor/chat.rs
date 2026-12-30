// SPDX-License-Identifier: AGPL-3.0-only
//! The AI chat (EZ-15): questions in someone's own words. It looks and explains, and has no way to
//! change anything.
//!
//! A conversation belongs to one person. All of it is sent again with the next message, so that
//! person has to be allowed to see everything in it, each time. Only masked text is stored, and
//! real names are put back when the person reads it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rakitra_client::{
    Chat, ChatMessage, ChatPart, ChatPreview, ChatPreviewRequest, ChatState, ChatSummary, Fact,
    KnownAs, LONGEST_MESSAGE,
};
use rakitra_rules::{AdvisorConfig, AdvisorProvider};
use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;
use tokio::task::AbortHandle;

use super::ask::{account, key_of};
use super::chat_check::check;
use super::check::named;
use super::look::Desk;
use super::mask::{Given, Kind, Masked, Safe};
use super::may_chat;
use super::prompt::{self, Form};
use super::provider::{Account, Failure, Talk, is_tested};
use crate::Status;
use crate::access::Caller;
use crate::manager::{Refusal, next_day};
use crate::store::{Counted, DAY, StoredChat, StoredMessage, now};

type Outcome<T> = Result<T, Refusal>;

/// How long a conversation can be continued.
const OPEN: i64 = DAY;
/// Messages of one conversation.
const MESSAGES: usize = 30;
/// For one message, with everything that is looked at for it.
const PATIENCE: Duration = Duration::from_secs(120);
/// Letters of data that are looked at for one message.
const MOST_TEXT: usize = 60_000;
/// Letters of older facts that are sent again.
const MOST_OLD: usize = 30_000;
/// Turns that can be used for something else than looking.
const MISTAKES: usize = 2;
const TITLE: usize = 80;

/// Messages that are being answered, one for each person.
#[derive(Default)]
pub(crate) struct Chats {
    running: Mutex<HashMap<String, Running>>,
    #[cfg(test)]
    pub(super) patience: Mutex<Option<Duration>>,
}

struct Running {
    chat: String,
    number: i64,
    /// What was sent so far. It is stored when the person stops it.
    progress: Progress,
    task: Option<AbortHandle>,
}

/// What a message brought so far, and what someone has to be allowed to see to read it.
#[derive(Debug, Clone)]
struct Progress {
    chat: StoredChat,
    content: Content,
}

/// What is stored of a message. All texts are masked.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Content {
    text: String,
    facts: Vec<Fact>,
    answer: Vec<ChatPart>,
    error: Option<String>,
    provider: String,
    model: String,
}

impl Content {
    fn read(message: &StoredMessage) -> Outcome<Self> {
        serde_json::from_str(&message.content)
            .map_err(|error| Refusal::Unavailable(error.to_string()))
    }
}

impl Chats {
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

    /// What is being answered in this conversation.
    fn of(&self, person: &str, chat: &str) -> Option<Progress> {
        let running = self.running();
        let item = running.get(person).filter(|item| item.chat == chat)?;
        Some(item.progress.clone())
    }

    fn end(&self, person: &str, chat: &str, number: i64) -> Option<Running> {
        let mut running = self.running();
        let same = running
            .get(person)
            .is_some_and(|item| item.chat == chat && item.number == number);
        same.then(|| running.remove(person)).flatten()
    }
}

/// Keeps the place of a person. It is free again when this is dropped before the work begins.
struct Place<'a> {
    chats: &'a Chats,
    person: &'a str,
    chat: &'a str,
    number: i64,
    kept: bool,
}

impl Drop for Place<'_> {
    fn drop(&mut self) {
        if !self.kept {
            self.chats.end(self.person, self.chat, self.number);
        }
    }
}

fn no_chat() -> Refusal {
    Refusal::NotFound("there is no such conversation".into())
}

/// Whether someone may see everything that a conversation used.
fn may_read(chat: &StoredChat, caller: &Caller) -> bool {
    let scopes = chat
        .scopes
        .iter()
        .all(|name| caller.scopes.iter().any(|scope| scope.name() == name));
    let apps = caller.apps.is_empty()
        || (!chat.apps.is_empty() && chat.apps.iter().all(|app| caller.sees(app)));
    scopes && apps
}

fn is_over(chat: &StoredChat) -> bool {
    now() >= chat.started + OPEN
}

fn given(chat: &StoredChat) -> Outcome<Vec<Given>> {
    serde_json::from_str(&chat.names).map_err(|error| Refusal::Unavailable(error.to_string()))
}

/// Someone who may only see some applications is not told which words are names here, because one
/// of them could be another application.
fn sees_names(caller: &Caller) -> bool {
    caller.apps.is_empty()
}

/// The names that are put back. `own` are those that this person wrote.
fn names(given: &[Given], own: bool) -> Vec<KnownAs> {
    let given = given.iter().filter(|item| own || item.kind != Kind::Name);
    let given = given.map(|item| KnownAs {
        alias: item.alias.clone(),
        name: item.name.clone(),
    });
    given.collect()
}

/// What was sent, as this person may read it.
fn sent(text: &str, given: &[Given], caller: &Caller) -> String {
    if sees_names(caller) {
        return text.into();
    }
    let own = given.iter().filter(|item| item.kind == Kind::Name);
    let own = own.map(|item| KnownAs {
        alias: item.alias.clone(),
        name: item.name.clone(),
    });
    named(text, &own.collect::<Vec<_>>())
}

fn title(text: &str) -> String {
    let short: String = text.chars().take(TITLE).collect();
    match short.len() < text.len() {
        // Not in the middle of a name that is put back.
        true => {
            let whole = short.rsplit_once(' ').map_or(&*short, |(start, _)| start);
            let open = whole.rfind('[').filter(|at| !whole[*at..].contains(']'));
            format!("{}…", whole[..open.unwrap_or(whole.len())].trim_end())
        }
        false => short,
    }
}

/// The settings, when the chat is on.
fn active(config: AdvisorConfig) -> Outcome<AdvisorConfig> {
    if config.chats() {
        return Ok(config);
    }
    Err(Refusal::Invalid(
        "the AI chat is off. An admin can turn it on under Settings, AI Advisor".into(),
    ))
}

fn message(text: &str) -> Outcome<&str> {
    let text = text.trim();
    if text.is_empty() {
        return Err(Refusal::Invalid("write a message first".into()));
    }
    if text.chars().count() > LONGEST_MESSAGE {
        return Err(Refusal::Invalid(format!(
            "a message can have {LONGEST_MESSAGE} characters"
        )));
    }
    Ok(text)
}

pub(super) async fn state(
    status: &Status,
    caller: &Caller,
    config: &AdvisorConfig,
) -> Outcome<ChatState> {
    let (own, all) = status
        .manager
        .store()?
        .chat_messages_today(&key_of(caller))
        .await?;
    let chat = &config.chat;
    let left = |most: u32, used: u64| most.saturating_sub(u32::try_from(used).unwrap_or(u32::MAX));
    Ok(ChatState {
        on: config.chats(),
        mode: chat.mode,
        may_chat: may_chat(caller, config).is_ok(),
        messages_per_day: chat.messages_per_day,
        messages_per_person: chat.messages_per_person,
        messages_left: left(chat.messages_per_person, own).min(left(chat.messages_per_day, all)),
        keep_days: chat.keep_days,
    })
}

/// A conversation of this person that they may still read, with its messages.
async fn find(
    status: &Status,
    caller: &Caller,
    id: &str,
) -> Outcome<(StoredChat, Vec<StoredMessage>)> {
    let store = status.manager.store()?;
    // The messages first. An answer that ends in between would otherwise have names and rights that
    // the older conversation does not know.
    let messages = store.chat_messages(id).await?;
    let chat = store.chat(&key_of(caller), id).await?.ok_or_else(no_chat)?;
    if !may_read(&chat, caller) {
        return Err(Refusal::Forbidden(
            "this conversation used something that you may no longer see. You can only delete it"
                .into(),
        ));
    }
    Ok((chat, messages))
}

/// Sends a message, in a new conversation when there is no `id`.
pub(super) async fn say(
    status: &Arc<Status>,
    caller: Caller,
    id: Option<&str>,
    text: &str,
) -> Outcome<Chat> {
    let config = active(status.manager.config().await.advisor)?;
    may_chat(&caller, &config)?;
    let text = message(text)?;
    let person = key_of(&caller);
    let store = status.manager.store()?;
    let (mut chat, old) = match id {
        Some(id) => find(status, &caller, id).await?,
        None => {
            let time = now();
            let chat = StoredChat {
                id: crate::accounts::new_id()?,
                person: person.clone(),
                started: time,
                last: time,
                title: String::new(),
                scopes: Vec::new(),
                apps: Vec::new(),
                names: "[]".into(),
            };
            (chat, Vec::new())
        }
    };
    if is_over(&chat) {
        return Err(Refusal::Invalid(
            "a conversation ends after 24 hours. Start a new one".into(),
        ));
    }
    if old.len() >= MESSAGES {
        return Err(Refusal::Invalid(format!(
            "a conversation has at most {MESSAGES} messages. Start a new one"
        )));
    }
    // Another server can be answering it.
    if old.last().is_some_and(is_thinking) {
        return Err(busy());
    }
    let mut desk = Desk::chat(
        status,
        caller.clone(),
        given(&chat)?,
        &chat.scopes,
        chat.apps.clone(),
    )
    .await?;
    let safe = desk.message(text).await?;
    let account = account(status, &config).await?;
    let first = opening(&mut desk, &old, &safe)?;
    if chat.title.is_empty() {
        chat.title = title(safe.as_str());
    }
    let number = i64::try_from(old.len()).unwrap_or(i64::MAX) + 1;
    chat.last = now();
    note(&mut chat, &desk)?;
    let content = Content {
        text: safe.as_str().into(),
        provider: account.provider.name().into(),
        model: account.model.clone(),
        ..Content::default()
    };
    let progress = Progress {
        chat: chat.clone(),
        content: content.clone(),
    };
    {
        let mut running = status.advisor.chats.running();
        if running.contains_key(&person) {
            return Err(busy());
        }
        let item = Running {
            chat: chat.id.clone(),
            number,
            progress: progress.clone(),
            task: None,
        };
        running.insert(person.clone(), item);
    }
    let mut place = Place {
        chats: &status.advisor.chats,
        person: &person,
        chat: &chat.id,
        number,
        kept: false,
    };
    let settings = &config.chat;
    let counted = store
        .count_chat(
            &person,
            settings.messages_per_person,
            settings.messages_per_day,
        )
        .await?;
    let full = match counted {
        Counted::Yes => None,
        Counted::PersonFull => Some(format!(
            "you sent all {} messages of today",
            settings.messages_per_person
        )),
        Counted::ServerFull => Some(format!(
            "all {} messages of today were sent",
            settings.messages_per_day
        )),
    };
    if let Some(full) = full {
        return Err(Refusal::Throttled(format!(
            "{full}. You can go on from {}, or an admin can raise the limit",
            next_day()
        )));
    }
    let stored = StoredMessage {
        number,
        time: chat.last,
        state: "thinking".into(),
        content: written(&content)?,
    };
    store.add_chat_message(&chat, &stored).await?;
    place.kept = true;
    let (go, gone) = oneshot::channel::<()>();
    let work = Work {
        status: status.clone(),
        caller: caller.clone(),
        person: person.clone(),
        number,
        account,
        asked: safe.as_str().into(),
        first,
    };
    let (watching, whose, which) = (status.clone(), person.clone(), chat.id.clone());
    let begun = progress.clone();
    let work = tokio::spawn(async move {
        // It begins when it can be stopped.
        if gone.await.is_ok() {
            work.run(desk, progress).await;
        }
    });
    let task = work.abort_handle();
    tokio::spawn(async move {
        // Otherwise it would look as if it was still thinking.
        if work.await.is_err_and(|error| error.is_panic())
            && let Some(item) = watching.advisor.chats.end(&whose, &which, number)
        {
            let problem = "something went wrong in Rakitra WAF. Ask again".to_owned();
            let _ = store_end(&watching, number, item.progress, "failed", Some(problem)).await;
        }
    });
    let waiting = match status.advisor.chats.running().get_mut(&person) {
        Some(item) if item.chat == chat.id && item.number == number => {
            item.task = Some(task);
            true
        }
        _ => false,
    };
    if waiting {
        let _ = go.send(());
    } else {
        // It was stopped before it began.
        store_end(status, number, begun, "stopped", None).await?;
    }
    get(status, &caller, &chat.id).await
}

fn busy() -> Refusal {
    Refusal::Throttled("wait for the answer to your last message, or stop it".into())
}

fn written(content: &Content) -> Outcome<String> {
    serde_json::to_string(content).map_err(|error| Refusal::Unavailable(error.to_string()))
}

/// What someone needs from now on to read this conversation, and who is who in it.
fn note(chat: &mut StoredChat, desk: &Desk) -> Outcome<()> {
    chat.scopes = desk.scopes();
    chat.apps = desk.apps();
    chat.names = serde_json::to_string(&desk.given())
        .map_err(|error| Refusal::Unavailable(error.to_string()))?;
    Ok(())
}

/// The conversation so far as one text, and what the model can point to in it.
struct Opening {
    text: Safe,
    /// Those that are sent again.
    facts: Vec<Fact>,
    /// The number of the last fact of the conversation.
    last: u32,
}

fn opening(desk: &mut Desk, old: &[StoredMessage], asked: &Safe) -> Outcome<Opening> {
    let messages: Vec<_> = old.iter().map(Content::read).collect::<Outcome<_>>()?;
    let all = messages.iter().flat_map(|message| &message.facts);
    let last = all.clone().map(|fact| fact.number).max().unwrap_or(0);
    let total = all.clone().count();
    let mut room = MOST_OLD;
    // The newest ones matter most.
    let mut kept: Vec<(Fact, Safe)> = Vec::new();
    for fact in all.rev() {
        let text = desk.cloak().fact_again(fact);
        let Some(left) = room.checked_sub(text.as_str().len()) else {
            break;
        };
        room = left;
        kept.push((fact.clone(), text));
    }
    let mut parts = Vec::new();
    if !messages.is_empty() {
        parts.push(Safe::fixed(prompt::BEFORE));
        if kept.len() < total {
            parts.push(Safe::fixed(prompt::LEFT_OUT));
        }
    }
    for message in &messages {
        let text = desk.cloak().again(&message.text);
        parts.push(text.before("| The person asked: ").after("\n"));
        for (fact, text) in &kept {
            if message.facts.iter().any(|own| own.number == fact.number) {
                parts.push(text.clone());
            }
        }
        for part in &message.answer {
            let text = desk.cloak().again(&part.text);
            parts.push(text.before("| You answered: ").after("\n"));
        }
        if message.answer.is_empty() {
            parts.push(Safe::fixed("| There was no answer.\n"));
        }
    }
    parts.push(asked.clone().before(prompt::ASKS));
    Ok(Opening {
        text: Safe::join(parts, ""),
        facts: kept.into_iter().map(|(fact, _)| fact).collect(),
        last,
    })
}

/// One message that is being answered.
struct Work {
    status: Arc<Status>,
    caller: Caller,
    person: String,
    number: i64,
    account: Account,
    /// The masked message.
    asked: String,
    first: Opening,
}

impl Work {
    async fn run(self, mut desk: Desk, mut progress: Progress) {
        let patience = self.status.advisor.chats.patience();
        let mut log = Vec::new();
        let talk = self.converse(&mut desk, &mut progress, patience, &mut log);
        let outcome = tokio::time::timeout(patience, talk)
            .await
            .unwrap_or_else(|_| {
                Err(Failure(format!(
                    "there was no answer within {} seconds. Ask something smaller, or choose a \
                     faster model",
                    patience.as_secs()
                )))
            });
        let (state, problem) = match outcome {
            Ok(()) => ("done", None),
            Err(Failure(problem)) => ("failed", Some(problem)),
        };
        let content = &progress.content;
        let who = format!("{}, {}", content.provider, content.model);
        let detail = format!("{who}, looked at: {}", log.join(", "));
        let (result, detail) = match &problem {
            None => ("ok", detail),
            Some(problem) => ("refused", format!("{detail}. {problem}")),
        };
        let chat = progress.chat.id.clone();
        let stored = store_end(&self.status, self.number, progress, state, problem).await;
        if let Err(error) = stored {
            tracing::error!(%error, "an answer of the AI chat was not stored");
        }
        // Until here it can still be stopped, which is recorded there.
        self.status
            .advisor
            .chats
            .end(&self.person, &chat, self.number);
        self.status
            .record(&self.caller, "advisor.chat", &chat, result, &detail)
            .await;
    }

    /// Lets the model look until it answers.
    async fn converse(
        &self,
        desk: &mut Desk,
        progress: &mut Progress,
        patience: Duration,
        log: &mut Vec<&'static str>,
    ) -> Result<(), Failure> {
        let system = Safe::fixed(prompt::CHAT);
        let tools = prompt::tools(&desk.caller().scopes, Form::Chat);
        let mut talk = Talk::new(self.account.clone(), system, tools, patience);
        talk.say(&self.first.text);
        // What the model can point to.
        let mut facts = self.first.facts.clone();
        let mut last = self.first.last;
        let mut size = 0;
        let mut looks = 0;
        let mut mistakes = 0;
        // Each turn looks at something or is a mistake, and both have a limit.
        for _ in 0..=prompt::LOOKS + MISTAKES {
            // Ends the conversation when this person may no longer see all of it.
            desk.still_allowed().await.map_err(ended)?;
            let reply = talk.turn().await?;
            let form = reply.calls.iter().find(|call| call.name == prompt::ANSWER);
            let mut problem = None;
            if let Some(form) = form {
                match check(&form.input, &facts, &desk.given(), &self.asked) {
                    Ok(answer) => {
                        progress.content.answer = answer;
                        if let Some(model) = talk.answered {
                            progress.content.model = model;
                        }
                        return Ok(());
                    }
                    Err(wrong) => problem = Some(wrong),
                }
            }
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
                            desk.still_allowed().await.map_err(ended)?;
                            log.push(name);
                            match desk.look(&look).await {
                                Ok(sheet) => {
                                    last = last.saturating_add(1);
                                    self.add(progress, desk, &mut facts, &sheet, last)?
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
            "the model did not answer in the form that was asked for. Ask again, or choose \
             another model"
                .into(),
        ))
    }

    /// Notes a fact before it is sent, so that it is also shown when the person stops.
    fn add(
        &self,
        progress: &mut Progress,
        desk: &Desk,
        facts: &mut Vec<Fact>,
        sheet: &Masked,
        number: u32,
    ) -> Result<Safe, Failure> {
        let fact = sheet.fact(number);
        facts.push(fact.clone());
        progress.content.facts.push(fact);
        note(&mut progress.chat, desk).map_err(|error| Failure(error.to_string()))?;
        if let Some(item) = self.status.advisor.chats.running().get_mut(&self.person)
            && item.chat == progress.chat.id
            && item.number == self.number
        {
            item.progress = progress.clone();
        }
        Ok(sheet.numbered(number))
    }
}

fn ended(_: Refusal) -> Failure {
    Failure("your access changed while the message was answered, so it was stopped".into())
}

/// Stores how a message ended, unless it had ended already.
async fn store_end(
    status: &Status,
    number: i64,
    progress: Progress,
    state: &str,
    error: Option<String>,
) -> Outcome<()> {
    let Progress { chat, mut content } = progress;
    content.error = error;
    let message = StoredMessage {
        number,
        time: chat.last,
        state: state.into(),
        content: written(&content)?,
    };
    status
        .manager
        .store()?
        .end_chat_message(&chat, &message)
        .await?;
    Ok(())
}

/// Whether it can still be on its way, here or on another server.
fn is_thinking(message: &StoredMessage) -> bool {
    let patience = i64::try_from(2 * PATIENCE.as_millis()).unwrap_or(i64::MAX);
    message.state == "thinking" && now() < message.time + patience
}

/// A conversation with real names, for the person it belongs to.
pub(super) async fn get(status: &Status, caller: &Caller, id: &str) -> Outcome<Chat> {
    let (mut chat, stored) = find(status, caller, id).await?;
    // Also what is looked at now has to be allowed.
    let progress = status.advisor.chats.of(&chat.person, id);
    if let Some(progress) = &progress {
        if !may_read(&progress.chat, caller) {
            return Err(Refusal::Forbidden(
                "this conversation used something that you may no longer see".into(),
            ));
        }
        chat = progress.chat.clone();
    }
    let given = given(&chat)?;
    let all = names(&given, true);
    let mut messages = Vec::new();
    for message in &stored {
        let thinking = is_thinking(message);
        let mut content = Content::read(message)?;
        if thinking && let Some(progress) = &progress {
            content = progress.content.clone();
        }
        let state = match message.state.as_str() {
            "thinking" if !thinking => {
                content.error = Some("Rakitra WAF was restarted. Ask again".into());
                "failed"
            }
            other => other,
        };
        let provider = AdvisorProvider::ALL
            .into_iter()
            .find(|provider| provider.name() == content.provider);
        let mut answer = content.answer;
        for part in &mut answer {
            part.text = named(&part.text, &all);
        }
        messages.push(ChatMessage {
            number: u32::try_from(message.number).unwrap_or(u32::MAX),
            time: message.time,
            text: named(&content.text, &all),
            sent: sent(&content.text, &given, caller),
            state: state.into(),
            looked: content
                .facts
                .iter()
                .map(|fact| named(&fact.about, &all))
                .collect(),
            facts: content.facts,
            answer,
            error: content.error,
            tested: provider.is_some_and(|provider| is_tested(provider.id(), &content.model)),
            provider: content.provider,
            model: content.model,
        });
    }
    let room = MESSAGES.saturating_sub(messages.len());
    Ok(Chat {
        title: named(&chat.title, &all),
        state: stage(&chat, messages.len()).into(),
        started: chat.started,
        ends: chat.started + OPEN,
        room: u32::try_from(room).unwrap_or(0),
        messages,
        names: names(&given, sees_names(caller)),
        id: chat.id,
    })
}

fn stage(chat: &StoredChat, messages: usize) -> &'static str {
    if is_over(chat) {
        "ended"
    } else if messages >= MESSAGES {
        "full"
    } else {
        "open"
    }
}

/// The conversations of this person, the newest first.
pub(super) async fn list(status: &Status, caller: &Caller) -> Outcome<Vec<ChatSummary>> {
    let found = status.manager.store()?.chats(&key_of(caller)).await?;
    let summary = |(chat, messages): (StoredChat, u64)| {
        let messages = usize::try_from(messages).unwrap_or(usize::MAX);
        let (title, state) = if may_read(&chat, caller) {
            let given = given(&chat)?;
            let title = named(&chat.title, &names(&given, true));
            (title, stage(&chat, messages))
        } else {
            (String::new(), "locked")
        };
        Ok(ChatSummary {
            title,
            state: state.into(),
            started: chat.started,
            last: chat.last,
            messages: u32::try_from(messages).unwrap_or(u32::MAX),
            id: chat.id,
        })
    };
    found.into_iter().map(summary).collect()
}

/// What would be sent of a message. Sends and stores nothing.
pub(super) async fn preview(
    status: &Arc<Status>,
    caller: Caller,
    request: &ChatPreviewRequest,
) -> Outcome<ChatPreview> {
    let config = active(status.manager.config().await.advisor)?;
    may_chat(&caller, &config)?;
    let text = message(&request.text)?;
    let mut desk = match &request.chat {
        Some(id) => {
            let (chat, _) = find(status, &caller, id).await?;
            Desk::chat(
                status,
                caller.clone(),
                given(&chat)?,
                &chat.scopes,
                chat.apps,
            )
            .await?
        }
        None => Desk::chat(status, caller.clone(), Vec::new(), &[], Vec::new()).await?,
    };
    let safe = desk.message(text).await?;
    let given = desk.given();
    Ok(ChatPreview {
        sent: sent(safe.as_str(), &given, &caller),
        names: names(&given, sees_names(&caller)),
    })
}

/// Ends the answer to the last message right away. Nothing more is sent.
pub(super) async fn stop(status: &Status, caller: &Caller, id: &str) -> Outcome<Chat> {
    halt(status, caller, id).await?;
    get(status, caller, id).await
}

async fn halt(status: &Status, caller: &Caller, id: &str) -> Outcome<()> {
    let person = key_of(caller);
    let item = {
        let mut running = status.advisor.chats.running();
        match running.get(&person) {
            Some(item) if item.chat == id => running.remove(&person),
            _ => None,
        }
    };
    let Some(item) = item else {
        return halt_elsewhere(status, &person, id).await;
    };
    // Without a task it did not begin yet, and now it never does.
    if let Some(task) = &item.task {
        task.abort();
    }
    let content = &item.progress.content;
    let detail = format!("{}, {}, stopped", content.provider, content.model);
    store_end(status, item.number, item.progress, "stopped", None).await?;
    status
        .record(caller, "advisor.chat", id, "refused", &detail)
        .await;
    Ok(())
}

/// After a restart, nobody works on the message any more.
async fn halt_elsewhere(status: &Status, person: &str, id: &str) -> Outcome<()> {
    let store = status.manager.store()?;
    let chat = store.chat(person, id).await?.ok_or_else(no_chat)?;
    let last = store.chat_messages(id).await?.pop();
    if let Some(last) = last.filter(is_thinking) {
        let content = Content::read(&last)?;
        let progress = Progress { chat, content };
        store_end(status, last.number, progress, "stopped", None).await?;
    }
    Ok(())
}

/// Also when this person may no longer read it.
pub(super) async fn delete(status: &Status, caller: &Caller, id: &str) -> Outcome<()> {
    halt(status, caller, id).await?;
    match status
        .manager
        .store()?
        .delete_chat(&key_of(caller), id)
        .await?
    {
        true => Ok(()),
        false => Err(no_chat()),
    }
}
