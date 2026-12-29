// SPDX-License-Identifier: AGPL-3.0-only

use rakitra_rules::AdvisorProvider;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{ChatChange, ChatState};

/// What the AI Advisor is asked.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct FactsRequest {
    /// `event`: was this a real visitor? `next`: what should I do first? `ready`: can this rule
    /// start to block?
    pub question: String,
    /// The ID of the event, for the question `event`.
    #[serde(default)]
    pub event: Option<String>,
    /// The ID of a rule that only records, for the question `ready`.
    #[serde(default)]
    pub rule: Option<String>,
    /// An application where no rule blocks, for the question `ready` in place of `rule`.
    #[serde(default)]
    pub app: Option<String>,
}

/// What a language model would get to see about a question. Everything sensitive is masked.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Facts {
    pub facts: Vec<Fact>,
    /// Who is who. Only for the person who asks, never for a model.
    pub names: Vec<KnownAs>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Fact {
    /// An answer points to its facts with this.
    pub number: u32,
    pub about: String,
    pub lines: Vec<String>,
}

/// The real name of something that is masked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct KnownAs {
    /// For example `visitor 1`.
    pub alias: String,
    pub name: String,
}

/// Whether the Advisor can be asked, and how it is set up. Never contains the API key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AdvisorState {
    pub enabled: bool,
    /// Whether the person who asks this may ask the Advisor.
    pub may_ask: bool,
    pub provider: Option<AdvisorProvider>,
    pub model: String,
    /// Only for Google Cloud, and only shown to people who may read the configuration.
    pub project: Option<String>,
    pub region: Option<String>,
    /// Whether there is an API key that can be read.
    pub key: bool,
    pub questions_per_day: u32,
    /// Until midnight, UTC.
    pub questions_left: u32,
    pub viewers_may_ask: bool,
    pub send_marked_values: bool,
    pub chat: ChatState,
    /// Everyone who can be chosen.
    pub providers: Vec<ProviderInfo>,
}

impl AdvisorState {
    /// The company that is asked now.
    pub fn company(&self) -> Option<&ProviderInfo> {
        self.providers
            .iter()
            .find(|info| Some(info.id) == self.provider)
    }

    /// The change that changes nothing, for this company.
    pub fn unchanged(&self, provider: AdvisorProvider) -> AdvisorChange {
        let same = self.provider == Some(provider);
        AdvisorChange {
            enabled: self.enabled,
            provider,
            model: if same {
                self.model.clone()
            } else {
                String::new()
            },
            key: None,
            project: self.project.clone().filter(|_| same),
            region: self.region.clone().filter(|_| same),
            questions_per_day: self.questions_per_day,
            viewers_may_ask: self.viewers_may_ask,
            send_marked_values: self.send_marked_values,
            chat: Some(self.chat.unchanged()),
            dry_run: true,
            accept_loosening: false,
        }
    }
}

/// What an administrator should know before data goes to a company.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ProviderInfo {
    pub id: AdvisorProvider,
    pub name: String,
    /// Where the data goes. `REGION` stands for the region that was chosen at Google Cloud.
    pub host: String,
    pub models: Vec<ModelInfo>,
    /// Whether it uses what it receives to train models, by its own terms.
    pub training: String,
    pub kept: String,
    /// Where it is stored.
    pub place: String,
    /// Something that is worse than elsewhere.
    pub warning: Option<String>,
    /// The page of the provider that says so.
    pub source: String,
    /// When that was read.
    pub read_on: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ModelInfo {
    pub id: String,
    /// Whether it passed the tests of the plan.
    pub tested: bool,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AdvisorChange {
    pub enabled: bool,
    pub provider: AdvisorProvider,
    pub model: String,
    /// The API key, or the JSON file of a service account. The present one stays when it is
    /// absent, but not for another provider.
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub project: Option<String>,
    #[serde(default)]
    pub region: Option<String>,
    pub questions_per_day: u32,
    pub viewers_may_ask: bool,
    pub send_marked_values: bool,
    /// The AI chat. It stays as it is when this is absent.
    #[serde(default)]
    pub chat: Option<ChatChange>,
    /// Only show what would change.
    #[serde(default)]
    pub dry_run: bool,
    /// Agrees that data goes to this company.
    #[serde(default)]
    pub accept_loosening: bool,
}

/// Never shows the key.
impl std::fmt::Debug for AdvisorChange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AdvisorChange({}, {})", self.provider.id(), self.model)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AskRequest {
    /// `event`: was this a real visitor? `next`: what should I do first? `ready`: can this rule
    /// start to block?
    pub question: String,
    /// The ID of the event, for the question `event`.
    #[serde(default)]
    pub event: Option<String>,
    /// The ID of a rule that only records, for the question `ready`.
    #[serde(default)]
    pub rule: Option<String>,
    /// An application where no rule blocks, for the question `ready` in place of `rule`.
    #[serde(default)]
    pub app: Option<String>,
    /// Ask a model, also when there is an answer about the same facts.
    #[serde(default)]
    pub again: bool,
}

/// A question to the Advisor, and the answer when there is one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Advice {
    pub id: String,
    /// `thinking`, `done`, `failed` or `stopped`.
    pub state: String,
    /// `event`, `next` or `ready`.
    pub question: String,
    /// The ID of the event it is about, for the question `event`.
    pub event: Option<String>,
    /// The rule or the application it is about, for the question `ready`.
    #[serde(default)]
    pub rule: Option<String>,
    #[serde(default)]
    pub app: Option<String>,
    pub time: i64,
    /// Who asked.
    pub person: String,
    /// The name of the company. Empty when there was nothing to ask, so that nothing was sent.
    pub provider: String,
    pub model: String,
    /// Whether this model passed the tests of the plan.
    pub tested: bool,
    /// What the model looked at so far.
    pub looked: Vec<String>,
    /// What went wrong and what to do, when it failed.
    pub error: Option<String>,
    pub answer: Option<AdviceAnswer>,
    /// What was sent, masked.
    pub facts: Vec<Fact>,
    /// Who is who. Never sent.
    pub names: Vec<KnownAs>,
    /// Whether it helped, if someone said so.
    pub helped: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AdviceAnswer {
    /// About an event: `attack`, `visitor` or `unsure`. About a rule: `ready`, `wait` or `unsure`.
    /// Empty for the question `next`.
    pub verdict: String,
    pub summary: String,
    pub reasons: Vec<AdviceReason>,
    pub steps: Vec<AdviceStep>,
    /// Written by Rakitra WAF, for example why a step is not offered.
    pub note: Option<String>,
}

impl AdviceAnswer {
    /// The verdict in words, the same as in the panel.
    pub fn title(&self) -> &'static str {
        match self.verdict.as_str() {
            "attack" => "Probably an attack",
            "visitor" => "Probably a real visitor",
            "ready" => "It can start to block",
            "wait" => "Better wait",
            _ => "Not sure",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AdviceReason {
    pub text: String,
    /// The numbers of the facts it is based on.
    pub facts: Vec<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AdviceStep {
    /// About an event: `let_through`, `mark_attack`, `block_ip`, `open_setting`, `ask_visitor` or
    /// `do_nothing`. What to do first: `open_finding`, `open_app`, `open_mistakes` or
    /// `open_readiness`. About a rule: `start_block`, `check_mistakes`, `try_replay` or
    /// `keep_recording`.
    pub step: String,
    pub why: String,
    /// Written by Rakitra WAF from its own data, not by the model.
    pub warning: Option<String>,
    /// What to do, for the question `next`.
    #[serde(default)]
    pub task: Option<AdviceTask>,
}

/// Something that can be done. Rakitra WAF makes it from its own data, and a model only chooses.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AdviceTask {
    /// For example `Turn on HTTPS for shop`.
    pub title: String,
    /// The applications it is about. None when it is about the whole server.
    pub apps: Vec<String>,
    /// The title in the security check, for `open_finding`.
    pub finding: Option<String>,
    /// The numbers of the facts that `why` is based on.
    pub facts: Vec<u32>,
    /// Whether it was done since the answer was given.
    pub done: bool,
}

impl AdviceStep {
    /// The step in words, the same as in the panel. `None` for one that this version does not know.
    pub fn title(&self) -> Option<&str> {
        if let Some(task) = &self.task {
            return Some(&task.title);
        }
        Some(match self.step.as_str() {
            "let_through" => "Let this value through on this page",
            "mark_attack" => "Mark it as an attack",
            "block_ip" => "Block this visitor",
            "open_setting" => "Look at the setting that stopped it",
            "ask_visitor" => "Ask the visitor for the ID on the block page",
            "do_nothing" => "Leave it as it is",
            "start_block" => "Let it start to block",
            "check_mistakes" => "Look at the possible mistakes",
            "try_replay" => "Try it with recorded requests",
            "keep_recording" => "Let it record longer",
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AdviceFeedback {
    pub helped: bool,
}
