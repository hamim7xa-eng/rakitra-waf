// SPDX-License-Identifier: AGPL-3.0-only
//! Conversations with the AI chat (EZ-15). It answers questions, and only reads.

use rakitra_rules::ChatMode;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{Fact, KnownAs};

/// Letters of one message.
pub const LONGEST_MESSAGE: usize = 2000;

/// Whether someone can chat, and what the limits are.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ChatState {
    /// Whether it works: it is turned on, and so is the Advisor.
    pub on: bool,
    pub mode: ChatMode,
    /// Whether the person who asks this may chat.
    pub may_chat: bool,
    pub messages_per_day: u32,
    pub messages_per_person: u32,
    /// For the person who asks this, until midnight, UTC.
    pub messages_left: u32,
    pub keep_days: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ChatChange {
    pub mode: ChatMode,
    /// For everyone together.
    pub messages_per_day: u32,
    pub messages_per_person: u32,
    pub keep_days: u32,
}

impl ChatState {
    /// The change that changes nothing.
    pub fn unchanged(&self) -> ChatChange {
        ChatChange {
            mode: self.mode,
            messages_per_day: self.messages_per_day,
            messages_per_person: self.messages_per_person,
            keep_days: self.keep_days,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ChatRequest {
    /// At most 2,000 characters.
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ChatPreviewRequest {
    pub text: String,
    /// The conversation that the message would be a part of.
    #[serde(default)]
    pub chat: Option<String>,
}

/// What would be sent of a message. Nothing was sent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ChatPreview {
    pub sent: String,
    /// Who is who. Never sent.
    pub names: Vec<KnownAs>,
}

/// A conversation in a list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ChatSummary {
    pub id: String,
    /// The beginning of the first message. Empty when it is locked.
    pub title: String,
    /// `open`; `full` after the last message that fits; `ended` after 24 hours; or `locked` when it
    /// used something that this person may no longer see.
    pub state: String,
    pub started: i64,
    pub last: i64,
    pub messages: u32,
}

/// A conversation. It belongs to one person.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Chat {
    pub id: String,
    pub title: String,
    /// `open`, `full` or `ended`.
    pub state: String,
    pub started: i64,
    /// When it can no longer be continued.
    pub ends: i64,
    /// Messages that still fit.
    pub room: u32,
    /// The oldest first.
    pub messages: Vec<ChatMessage>,
    /// Who is who in the facts. Never sent.
    pub names: Vec<KnownAs>,
}

/// What a person wrote, and the answer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ChatMessage {
    /// Counted from 1.
    pub number: u32,
    pub time: i64,
    /// What the person wrote. Passwords and the like were not stored.
    pub text: String,
    /// The same as it was sent. For people who may only see some applications, it does not show which
    /// words are names of something else, but those were replaced too.
    pub sent: String,
    /// `thinking`, `done`, `failed` or `stopped`.
    pub state: String,
    /// What the model looked at for this message.
    pub looked: Vec<String>,
    /// What was sent for this message, masked. The numbers go on during a conversation.
    pub facts: Vec<Fact>,
    pub answer: Vec<ChatPart>,
    /// What went wrong and what to do, when it failed.
    pub error: Option<String>,
    pub provider: String,
    pub model: String,
    /// Whether this model passed the tests of the plan.
    pub tested: bool,
}

/// A part of an answer. Always plain text, without links.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ChatPart {
    /// `found`: facts show it. `guess`: the model suspects it. `general`: what is true everywhere,
    /// not only on this server. `advice`: what a person could do.
    pub kind: String,
    pub text: String,
    /// The numbers of the facts it is based on.
    pub facts: Vec<u32>,
    /// Numbers in the text that are not in those facts. The model may have counted them itself.
    #[serde(default)]
    pub unknown: Vec<String>,
}

impl ChatPart {
    /// What to say in front of it, the same as in the panel.
    pub fn label(&self) -> Option<&'static str> {
        match self.kind.as_str() {
            "guess" => Some("Suggestion of the AI"),
            "general" => Some("In general"),
            "advice" => Some("What you could do"),
            _ => None,
        }
    }

    /// Our own warning about numbers.
    pub fn warning(&self) -> Option<String> {
        (!self.unknown.is_empty()).then(|| {
            format!(
                "Not in these facts, so check it: {}",
                self.unknown.join(", ")
            )
        })
    }
}
