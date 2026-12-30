// SPDX-License-Identifier: AGPL-3.0-only
//! T14: conversations with the AI chat (EZ-15). It only reads, and each belongs to one person.

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::text::{localize, next_day};
use rakitra_client::{
    AdvisorState, Chat, ChatMessage, ChatPart, ChatPreview, ChatPreviewRequest, ChatSummary,
    LONGEST_MESSAGE,
};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};

use super::advice::facts;
use super::moment;
use crate::form::Input;
use crate::review::Review;
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, List, Reader, Screen, Slot, Text, above, clean, span, verdict};

#[derive(Default)]
pub struct Chats {
    state: Slot<AdvisorState>,
    found: Slot<Vec<ChatSummary>>,
    list: List,
}

fn may_chat(state: Option<&AdvisorState>) -> bool {
    state.is_some_and(|state| state.chat.on && state.chat.may_chat)
}

/// Why nobody can write here, or how much is left.
fn overview(theme: Theme, state: &AdvisorState) -> Vec<Line<'static>> {
    let chat = &state.chat;
    if !chat.on {
        let text = "An admin can turn it on under Settings, AI Advisor.";
        return verdict(theme, Tone::Muted, "The AI chat is off", text);
    }
    if !chat.may_chat {
        let text = "Your account lacks the right for it. Ask an admin.";
        return verdict(theme, Tone::Muted, "You cannot use the AI chat", text);
    }
    if chat.messages_left == 0 {
        let text = &format!("You can go on after {}.", next_day());
        return verdict(
            theme,
            Tone::Attention,
            "All messages of today were sent",
            text,
        );
    }
    let text = format!(
        "{} messages are left today. Conversations are kept for {} days, and only you can read \
         yours.",
        chat.messages_left, chat.keep_days
    );
    verdict(theme, Tone::Good, "Press n to ask something", text)
}

impl Screen for Chats {
    fn title(&self) -> String {
        "AI chat".into()
    }

    fn about(&self) -> &'static str {
        "Ask in your own words what happened. It looks things up and explains them. It cannot \
         change anything."
    }

    fn keys(&self) -> Keys {
        vec![
            ("n", "new"),
            ("Enter", "open"),
            ("d", "delete"),
            ("/", "search"),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.state.load(cx, async |client| client.advisor().await);
        self.found.load(cx, async |client| client.chats().await);
    }

    fn poll(&mut self, _: &mut Cx) {
        self.state.poll();
        self.found.poll();
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        let found = self.found.value.as_deref().unwrap_or_default();
        match (key.code, self.list.of(found)) {
            (KeyCode::Char('n'), _) if may_chat(self.state.value.as_ref()) => {
                cx.push(ChatView::new(""));
            }
            (KeyCode::Enter, Some(chat)) if chat.state == "locked" => cx.say(
                Tone::Muted,
                "It used something that you may no longer see. You can only delete it.",
            ),
            (KeyCode::Enter, Some(chat)) => cx.push(ChatView::open(&chat.id)),
            (KeyCode::Char('d'), Some(chat)) => {
                let id = chat.id.clone();
                let about =
                    "It is deleted from this server. The company may keep what it received.";
                cx.push(Review::act(
                    "Delete this conversation",
                    "",
                    about,
                    async move |client| client.delete_chat(&id).await,
                ));
            }
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let Some(state) = &self.state.value else {
            frame.render_widget(self.state.missing(theme).unwrap_or_default(), area);
            return;
        };
        let area = above(frame, area, theme, overview(theme, state));
        let Some(found) = &self.found.value else {
            // Someone without the right gets an error here, which is explained above.
            if state.chat.may_chat {
                frame.render_widget(self.found.missing(theme).unwrap_or_default(), area);
            }
            return;
        };
        let columns = [
            ("LAST", Constraint::Length(11)),
            ("ABOUT", Constraint::Fill(1)),
            ("MESSAGES", Constraint::Length(8)),
            ("STATE", Constraint::Length(8)),
        ];
        let rows = found.iter().map(|chat| {
            let title = match chat.state.as_str() {
                "locked" => theme.span("Uses something that you may no longer see", Tone::Muted),
                _ => span(chat.title.clone()),
            };
            vec![
                span(moment(chat.last)),
                title,
                span(chat.messages.to_string()),
                theme.span(chat.state.clone(), Tone::Muted),
            ]
        });
        let empty = "You have no conversations.";
        self.list
            .draw(frame, area, theme, &columns, rows.collect(), empty);
    }
}

pub struct ChatView {
    /// Absent before the first message.
    id: Option<String>,
    chat: Slot<Chat>,
    preview: Slot<ChatPreview>,
    input: Input,
    /// Whether the keys go to the text.
    writing: bool,
    /// What was sent and has no answer of the server yet. It comes back when it is refused.
    sending: Option<String>,
    text: Text,
}

impl ChatView {
    /// A new conversation, with a text that the person can change before it is sent.
    pub fn new(text: &str) -> Self {
        Self {
            id: None,
            chat: Slot::default(),
            preview: Slot::default(),
            input: Input::new(text),
            writing: true,
            sending: None,
            text: Text::default(),
        }
    }

    fn open(id: &str) -> Self {
        Self {
            id: Some(id.into()),
            writing: false,
            ..Self::new("")
        }
    }

    fn last(&self) -> Option<&ChatMessage> {
        self.chat.value.as_ref()?.messages.last()
    }

    fn thinking(&self) -> bool {
        self.last().is_some_and(|last| last.state == "thinking")
    }

    fn may_write(&self) -> bool {
        let state = self.chat.value.as_ref().map(|chat| chat.state.as_str());
        !self.thinking()
            && self.sending.is_none()
            && match &self.id {
                None => true,
                Some(_) => state == Some("open"),
            }
    }

    fn send(&mut self, cx: &mut Cx) {
        let text = self.input.text.trim().to_owned();
        if text.is_empty() || !self.may_write() {
            return;
        }
        if text.chars().count() > LONGEST_MESSAGE {
            let problem = format!("A message can have {LONGEST_MESSAGE} characters.");
            cx.say(Tone::Attention, problem);
            return;
        }
        self.input = Input::default();
        self.sending = Some(text.clone());
        let id = self.id.clone();
        self.chat.load(cx, async move |client| {
            client.say(id.as_deref(), &text).await
        });
    }

    /// What was sent, or what would be sent of the text.
    fn show_sent(&mut self, cx: &mut Cx) {
        let text = self.input.text.trim().to_owned();
        if !text.is_empty() {
            let request = ChatPreviewRequest {
                text,
                chat: self.id.clone(),
            };
            self.preview
                .load(cx, async move |client| client.preview_chat(&request).await);
            cx.say(Tone::Muted, "Masking the text. Nothing is sent.");
            return;
        }
        let Some(chat) = &self.chat.value else { return };
        let mut lines = Vec::new();
        for message in &chat.messages {
            lines.push(
                vec![
                    theme_label(cx.theme, message.number),
                    span(clean(&message.sent)),
                ]
                .into(),
            );
        }
        lines.push(Line::default());
        let company = self.last().map_or("The company", |last| &last.provider);
        let about = format!(
            "This is everything that {company} received. Sensitive data was replaced first. Names \
             of colleagues and of other applications were replaced too, also where this does not \
             show it."
        );
        let all: Vec<_> = chat
            .messages
            .iter()
            .flat_map(|message| message.facts.clone())
            .collect();
        lines.extend(facts(cx.theme, &about, &all, &chat.names));
        cx.push(Reader::new("What was sent", lines).window());
    }

    fn lines(&self, theme: Theme) -> Vec<Line<'static>> {
        let mut lines = Vec::new();
        if let Some(chat) = &self.chat.value {
            for message in &chat.messages {
                lines.extend(message_lines(theme, message));
                lines.push(Line::default());
            }
            match chat.state.as_str() {
                "ended" => lines.push(muted(
                    theme,
                    "This conversation ended after 24 hours. Start a new one.",
                )),
                "full" => lines.push(muted(theme, "This conversation is full. Start a new one.")),
                _ => {}
            }
        } else if self.id.is_some() {
            lines.extend(self.chat.missing(theme));
            return lines;
        } else if self.sending.is_none() {
            let text = "For example: What did 203.0.113.9 try? Which attacks were not blocked this \
                        week? Is there something I should fix first?";
            lines.push(muted(theme, text));
        }
        if let Some(text) = &self.sending {
            lines.push(asked(theme, text));
            lines.push(muted(theme, "Sending…"));
        }
        if let Some(error) = &self.chat.error {
            lines.push(theme.span(format!("✕ {}", clean(error)), Tone::Bad).into());
        }
        lines
    }

    fn describe(&mut self, theme: Theme) {
        let lines = self.lines(theme);
        self.text.replace(lines);
    }
}

fn theme_label(theme: Theme, number: u32) -> Span<'static> {
    theme.span(format!("Message {number}  "), Tone::Muted)
}

fn muted(theme: Theme, text: &'static str) -> Line<'static> {
    theme.span(text, Tone::Muted).into()
}

fn asked(theme: Theme, text: &str) -> Line<'static> {
    let text = Span::styled(clean(text), theme.heading());
    vec![theme.span("> ", Tone::Brand), text].into()
}

fn part_line(theme: Theme, part: &ChatPart) -> Vec<Line<'static>> {
    let mut spans = Vec::new();
    if let Some(label) = part.label() {
        spans.push(theme.span(format!("{label}: "), Tone::Note));
    }
    spans.push(span(localize(&clean(&part.text))));
    if !part.facts.is_empty() {
        let numbers: Vec<_> = part.facts.iter().map(ToString::to_string).collect();
        let word = if numbers.len() == 1 { "fact" } else { "facts" };
        let text = format!("  {word} {}", numbers.join(", "));
        spans.push(theme.span(text, Tone::Muted));
    }
    let mut lines = vec![spans.into()];
    if let Some(warning) = part.warning() {
        let text = format!("⚠ {}", clean(&warning));
        lines.push(theme.span(text, Tone::Attention).into());
    }
    lines
}

fn message_lines(theme: Theme, message: &ChatMessage) -> Vec<Line<'static>> {
    let mut lines = vec![asked(theme, &message.text)];
    if !message.looked.is_empty() {
        let text = format!("Looked at: {}", clean(&message.looked.join(" · ")));
        lines.push(theme.span(text, Tone::Muted).into());
    }
    match message.state.as_str() {
        "thinking" => {
            let text = format!("{} is thinking…", clean(&message.provider));
            lines.push(theme.span(text, Tone::Brand).into());
        }
        "stopped" => lines.push(muted(theme, "Stopped. Nothing more is sent.")),
        "done" => {
            lines.extend(
                message
                    .answer
                    .iter()
                    .flat_map(|part| part_line(theme, part)),
            );
            let tested = if message.tested { "" } else { " (not tested)" };
            let about = format!(
                "Written by a language model. It can be wrong, and it changed nothing. {}, \
                 {}{tested}.",
                clean(&message.provider),
                clean(&message.model)
            );
            lines.push(theme.span(about, Tone::Muted).into());
        }
        _ => {
            let why = message.error.as_deref().unwrap_or_default();
            lines.extend(verdict(theme, Tone::Bad, "There is no answer", why));
        }
    }
    lines
}

impl Screen for ChatView {
    fn title(&self) -> String {
        let title = self.chat.value.as_ref().map(|chat| chat.title.as_str());
        title.map_or_else(|| "New conversation".into(), clean)
    }

    fn keys(&self) -> Keys {
        if self.typing() {
            return vec![
                ("Enter", "send"),
                ("Tab", "see what is sent"),
                ("Esc", "stop writing"),
            ];
        }
        let mut keys = Vec::new();
        if self.thinking() {
            keys.push(("x", "stop"));
        } else if self.may_write() {
            keys.push(("i", "write"));
        }
        keys.extend([("s", "what was sent"), ("↑↓", "scroll")]);
        keys
    }

    fn typing(&self) -> bool {
        self.writing && self.may_write()
    }

    fn load(&mut self, cx: &mut Cx) {
        if let Some(id) = self.id.clone().filter(|_| self.sending.is_none()) {
            self.chat
                .load(cx, async move |client| client.chat(&id).await);
        }
        self.describe(cx.theme);
    }

    fn tick(&mut self, cx: &mut Cx) {
        if self.thinking() && !self.chat.is_running() {
            self.load(cx);
        }
    }

    fn poll(&mut self, cx: &mut Cx) {
        if self.chat.poll() {
            let sent = self.sending.take();
            if self.chat.error.is_some() {
                // Nothing that was typed is lost.
                if let Some(text) = sent.filter(|_| self.input.text.is_empty()) {
                    self.input = Input::new(text);
                }
            } else if let Some(chat) = &self.chat.value {
                self.id = Some(chat.id.clone());
            }
            self.describe(cx.theme);
        }
        if self.preview.poll()
            && let Some(preview) = &self.preview.value
        {
            let mut lines = vec![span(clean(&preview.sent)).into(), Line::default()];
            let about = "This would be sent, with what it looks at. Nothing was sent now. Names of \
                         colleagues and of other applications are replaced too, also where this \
                         does not show it.";
            lines.extend(facts(cx.theme, about, &[], &preview.names));
            cx.push(Reader::new("What would be sent", lines).window());
        } else if let Some(error) = self.preview.error.take() {
            cx.say(Tone::Bad, error);
        }
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.typing() {
            match key.code {
                KeyCode::Esc => self.writing = false,
                KeyCode::Enter => self.send(cx),
                KeyCode::Tab => self.show_sent(cx),
                KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown => {
                    self.text.key(key);
                }
                _ => self.input.key(key),
            }
            self.describe(cx.theme);
            return true;
        }
        match key.code {
            KeyCode::Char('x') if self.thinking() => {
                if let Some(id) = self.id.clone() {
                    self.chat
                        .load(cx, async move |client| client.stop_chat(&id).await);
                }
            }
            KeyCode::Char('i') if self.may_write() => self.writing = true,
            KeyCode::Char('s') => self.show_sent(cx),
            _ => return self.text.key(key),
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        self.describe(theme);
        let [top, _, line] = Layout::vertical([
            Constraint::Fill(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(area);
        self.text.draw(frame, top, theme);
        if self.may_write() {
            let label = theme.span("Ask: ", Tone::Brand);
            self.input.draw(frame, line, label, self.typing(), theme);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat(state: &str, message: &str) -> Chat {
        Chat {
            id: "c1".into(),
            title: "What happened?".into(),
            state: state.into(),
            messages: vec![ChatMessage {
                number: 1,
                text: "What happened?".into(),
                state: message.into(),
                looked: vec!["Incidents".into()],
                answer: vec![ChatPart {
                    kind: "guess".into(),
                    text: "It looks \u{1b}[31mlike a scan".into(),
                    facts: vec![1],
                    unknown: vec!["48".into()],
                }],
                provider: "DeepSeek".into(),
                ..ChatMessage::default()
            }],
            ..Chat::default()
        }
    }

    fn shown(view: &ChatView) -> String {
        let lines = view.lines(Theme::without_colors());
        let lines = lines.iter().map(ToString::to_string);
        lines.collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn shows_an_answer_with_its_doubts() {
        let mut view = ChatView::open("c1");
        view.chat.value = Some(chat("open", "done"));
        let text = shown(&view);
        for part in [
            "> What happened?",
            "Looked at: Incidents",
            "Suggestion of the AI: It looks",
            "fact 1",
            "Not in these facts, so check it: 48",
            "it changed nothing",
        ] {
            assert!(text.contains(part), "{part} not in\n{text}");
        }
        assert!(!text.contains('\u{1b}'));
    }

    #[test]
    fn writes_only_when_there_is_room_for_it() {
        let mut view = ChatView::new("");
        assert!(view.typing());
        for (state, message, may) in [
            ("open", "done", true),
            ("open", "thinking", false),
            ("ended", "done", false),
            ("full", "done", false),
        ] {
            view.id = Some("c1".into());
            view.chat.value = Some(chat(state, message));
            assert_eq!(view.may_write(), may, "{state} {message}");
        }
        view.chat.value = Some(chat("open", "thinking"));
        assert!(view.keys().contains(&("x", "stop")));
    }

    #[test]
    fn an_empty_text_is_not_sent() {
        let mut cx = Cx::nowhere();
        let mut view = ChatView::new("   ");
        view.key(KeyCode::Enter.into(), &mut cx);
        assert!(view.sending.is_none() && !view.chat.is_running());
        let long = "a".repeat(LONGEST_MESSAGE + 1);
        let mut view = ChatView::new(&long);
        view.key(KeyCode::Enter.into(), &mut cx);
        assert_eq!(view.input.text, long);
    }
}
