// SPDX-License-Identifier: AGPL-3.0-only
//! T10: which company the AI Advisor asks, and what may be sent (EZ-13).

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::{AdvisorChange, AdvisorState, ChatChange, ProviderInfo};
use rakitra_rules::{AdvisorProvider, ChatMode};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;

use super::read;
use crate::form::{Form, FormWindow};
use crate::review::{Review, Step};
use crate::theme::{Theme, Tone};
use crate::ui::{
    Cx, Keys, List, Reader, Screen, Slot, Text, above, clean, number, pair, span, verdict,
};

/// The option for a model that is not in the list.
const OTHER: &str = "";

#[derive(Default)]
pub struct Advisor {
    state: Slot<AdvisorState>,
    list: List,
}

fn change(company: &str, change: AdvisorChange) -> Review {
    Review::new("AI Advisor", company, async move |client, step: Step| {
        let change = AdvisorChange {
            dry_run: step.dry_run,
            accept_loosening: step.accept_loosening,
            ..change.clone()
        };
        client.set_advisor(&change).await
    })
    .consent()
}

/// What a person should know before data goes there.
fn terms(company: &ProviderInfo) -> String {
    let warning = company.warning.as_ref().map(|text| format!(" ⚠ {text}"));
    format!(
        "Training: {}. Kept: {}. Stored in: {}.{}",
        company.training,
        company.kept,
        company.place,
        warning.unwrap_or_default()
    )
}

fn settings_form(now: &AdvisorState, company: &ProviderInfo) -> FormWindow {
    let start = now.unchanged(company.id);
    let has_key = now.key && now.provider == Some(company.id);
    let google = company.id == AdvisorProvider::GoogleVertex;
    let mut models: Vec<_> = company
        .models
        .iter()
        .map(|model| {
            let note = if model.tested { "" } else { " (not tested)" };
            (model.id.clone(), format!("{}{note}", model.id))
        })
        .collect();
    let listed = start.model.is_empty() || models.iter().any(|(id, _)| *id == start.model);
    let model = if start.model.is_empty() {
        models.first().map_or(OTHER, |(id, _)| id).to_owned()
    } else if listed {
        start.model.clone()
    } else {
        OTHER.into()
    };
    models.push((OTHER.into(), "Another one, see below".into()));
    let other = if listed { "" } else { &start.model };
    let mut form = Form::default();
    form = if google {
        form.text(
            "Key file",
            "Path of the JSON file of a service account with the role Vertex AI User. Empty keeps \
             the present key.",
            "",
        )
    } else {
        form.secret(
            "API key",
            "Make a separate one with a spending limit. It is never shown again. Empty keeps the \
             present key.",
        )
    };
    form = form
        .choice(
            "Model",
            "\"Not tested\" means that we did not measure how good its answers are.",
            models,
            &model,
        )
        .text("Another model", "Its name at the company.", other);
    if google {
        let region = start.region.as_deref().unwrap_or_default();
        let project = start.project.as_deref().unwrap_or_default();
        form = form
            .text(
                "Region",
                "For example europe-west4. Your data is processed there.",
                region,
            )
            .text("Project", "Empty means the project of the key.", project);
    }
    form = form
        .text(
            "Questions per day",
            "For everyone together, so that the costs stay under control.",
            &start.questions_per_day.to_string(),
        )
        .yes_no(
            "Viewers may ask",
            "Otherwise only Operators and Admins. Everyone only gets answers about what they may \
             see.",
            start.viewers_may_ask,
        )
        .yes_no(
            "Send matched value",
            "What a rule found, without passwords, email addresses, card numbers, and the like. \
             Without it, answers are less certain.",
            start.send_marked_values,
        )
        .yes_no(
            "AI chat",
            "People ask in their own words. It reads what the person may see, and cannot change \
             anything. What they write is masked and sent too.",
            now.chat.mode != ChatMode::Off,
        )
        .text(
            "Chat messages",
            "For everyone together, each day.",
            &now.chat.messages_per_day.to_string(),
        )
        .text(
            "Chat per person",
            "Messages of one person, each day.",
            &now.chat.messages_per_person.to_string(),
        )
        .text(
            "Keep chats",
            "Days. Only the person who asked can read a conversation.",
            &now.chat.keep_days.to_string(),
        );
    let name = company.name.clone();
    FormWindow::new(company.name.clone(), form, move |form, cx| {
        let key = if google {
            form.some("Key file").map(|path| read(&path)).transpose()?
        } else {
            form.some("API key")
        };
        if key.is_none() && !has_key {
            return Err(format!("a key of {name} is needed"));
        }
        let model = form.some("Model").or_else(|| form.some("Another model"));
        let place = |label| google.then(|| form.some(label)).flatten();
        let questions = form.get("Questions per day").parse();
        let number = |label: &str| {
            let number = form.get(label).trim().parse::<u32>();
            number.map_err(|_| format!("{label} must be a number"))
        };
        let chat = ChatChange {
            mode: match form.is("AI chat") {
                true => ChatMode::Look,
                false => ChatMode::Off,
            },
            messages_per_day: number("Chat messages")?,
            messages_per_person: number("Chat per person")?,
            keep_days: number("Keep chats")?,
        };
        cx.push(change(
            &name,
            AdvisorChange {
                enabled: true,
                model: model.ok_or("choose a model")?,
                key,
                region: place("Region"),
                project: place("Project"),
                questions_per_day: questions
                    .map_err(|_| "Questions per day must be a number".to_owned())?,
                viewers_may_ask: form.is("Viewers may ask"),
                send_marked_values: form.is("Send matched value"),
                chat: Some(chat),
                ..start.clone()
            },
        ));
        Ok(())
    })
    .about(terms(company))
}

/// Everything about a company.
fn details(theme: Theme, company: &ProviderInfo) -> Vec<Line<'static>> {
    let mut lines = vec![
        pair(theme, "Goes to", company.host.clone()),
        pair(theme, "Training", company.training.clone()),
        pair(theme, "Kept", company.kept.clone()),
        pair(theme, "Stored in", company.place.clone()),
        Line::default(),
    ];
    if let Some(warning) = &company.warning {
        let text = format!("⚠ {}", clean(warning));
        lines.push(theme.span(text, Tone::Attention).into());
        lines.push(Line::default());
    }
    let text = format!(
        "What {} says, read on {}. It can have changed, and your contract may say something else:",
        company.name, company.read_on
    );
    lines.push(theme.span(clean(&text), Tone::Muted).into());
    lines.push(span(clean(&company.source)).into());
    lines
}

fn overview(theme: Theme, now: &AdvisorState) -> Vec<Line<'static>> {
    let Some(company) = now.company() else {
        let text = "Choose a company with e. You need an account there, and pay it for each \
                    question. Nothing is sent before someone asks.";
        return verdict(theme, Tone::Muted, "The Advisor is off", text);
    };
    match (now.enabled, now.key) {
        (false, _) => verdict(
            theme,
            Tone::Muted,
            "The Advisor is off",
            "Nothing is sent. Choose a company with e to turn it on.",
        ),
        (true, false) => verdict(
            theme,
            Tone::Bad,
            "The API key cannot be read",
            "Nobody can ask the Advisor now. Enter the key again with e.",
        ),
        (true, true) => {
            let text = format!(
                "It asks {}, {}. {} of {} questions are left today. Press i on an event.",
                company.name,
                now.model,
                number(now.questions_left.into()),
                number(now.questions_per_day.into())
            );
            verdict(theme, Tone::Good, "The Advisor is on", text)
        }
    }
}

impl Screen for Advisor {
    fn title(&self) -> String {
        "AI Advisor".into()
    }

    fn about(&self) -> &'static str {
        "A language model helps to decide whether a blocked request was an attack or a real \
         visitor. It only gives advice, and it cannot change anything."
    }

    fn keys(&self) -> Keys {
        let mut keys = vec![
            ("e", "use this company, or change"),
            ("Enter", "what it does with data"),
        ];
        let state = self.state.value.as_ref();
        if state.is_some_and(|state| state.key) {
            keys.push(("t", "test"));
        }
        if state.is_some_and(|state| state.enabled) {
            keys.push(("d", "turn off"));
        }
        keys
    }

    fn load(&mut self, cx: &mut Cx) {
        self.state.load(cx, async |client| client.advisor().await);
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.state.poll();
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        let Some(now) = &self.state.value else {
            return false;
        };
        match (key.code, self.list.of(&now.providers), now.company()) {
            (KeyCode::Enter, Some(company), _) => {
                let lines = details(cx.theme, company);
                cx.push(Reader::new(company.name.clone(), lines).window());
            }
            (KeyCode::Char('e'), Some(company), _) => cx.push(settings_form(now, company)),
            (KeyCode::Char('d'), _, Some(company)) if now.enabled => {
                let off = AdvisorChange {
                    enabled: false,
                    ..now.unchanged(company.id)
                };
                cx.push(change(&company.name, off));
            }
            (KeyCode::Char('t'), _, Some(company)) if now.key => {
                let settings = now.unchanged(company.id);
                let about = format!(
                    "Sends one fixed sentence to {}, and no data of yours.",
                    company.name
                );
                let test = async move |client: rakitra_client::Client<'_>| {
                    client.test_advisor(&settings).await
                };
                cx.push(Review::act("Test the connection", "", about, test));
            }
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let Some(now) = &self.state.value else {
            let line = self.state.missing(theme).unwrap_or_default();
            frame.render_widget(line, area);
            return;
        };
        let area = above(frame, area, theme, overview(theme, now));
        let [table, below] =
            Layout::vertical([Constraint::Length(6), Constraint::Fill(1)]).areas(area);
        let columns = [
            ("COMPANY", Constraint::Length(14)),
            ("TRAINING WITH YOUR DATA", Constraint::Fill(1)),
        ];
        let rows = now.providers.iter().map(|company| {
            let used = now.enabled && now.provider == Some(company.id);
            let mark = if used { " ●" } else { "" };
            vec![
                span(format!("{}{mark}", company.name)),
                span(company.training.clone()),
            ]
        });
        let rows = rows.collect();
        self.list.draw(frame, table, theme, &columns, rows, "");
        let yes_no = |value| if value { "yes" } else { "no" };
        let mut lines = vec![
            pair(theme, "Viewers ask", yes_no(now.viewers_may_ask)),
            pair(theme, "Matched value", {
                let sent = "sent, masked";
                if now.send_marked_values {
                    sent
                } else {
                    "not sent"
                }
            }),
        ];
        lines.push(pair(
            theme,
            "AI chat",
            match now.chat.mode {
                ChatMode::Off => "off".to_owned(),
                ChatMode::Look => format!(
                    "only reads, {} messages each day, {} for one person",
                    now.chat.messages_per_day, now.chat.messages_per_person
                ),
            },
        ));
        if let Some(region) = &now.region {
            lines.push(pair(theme, "Region", region.clone()));
        }
        Text::new(lines).draw(frame, below, theme);
    }
}

#[cfg(test)]
mod tests {
    use rakitra_client::{ChatState, ModelInfo};

    use super::*;
    use crate::ui::Effect;

    fn company(id: AdvisorProvider) -> ProviderInfo {
        ProviderInfo {
            id,
            name: id.name().into(),
            host: "api.example.com".into(),
            models: vec![ModelInfo {
                id: "m-1".into(),
                tested: false,
            }],
            training: "Not used".into(),
            kept: "30 days".into(),
            place: "Somewhere".into(),
            warning: (id == AdvisorProvider::Deepseek).then(|| "Read this first.".into()),
            source: "https://example.com".into(),
            read_on: "2026-12-29".into(),
        }
    }

    fn state() -> AdvisorState {
        AdvisorState {
            enabled: true,
            may_ask: true,
            provider: Some(AdvisorProvider::Openai),
            model: "m-1".into(),
            project: None,
            region: None,
            key: true,
            questions_per_day: 100,
            questions_left: 97,
            viewers_may_ask: false,
            send_marked_values: true,
            chat: ChatState::default(),
            providers: AdvisorProvider::ALL.map(company).into(),
        }
    }

    #[test]
    fn a_key_is_only_kept_for_the_same_company() {
        let now = state();
        for (index, opens) in [(0, true), (3, false)] {
            let mut cx = Cx::nowhere();
            let mut form = settings_form(&now, &now.providers[index]);
            form.key(KeyCode::Enter.into(), &mut cx);
            assert_eq!(matches!(cx.effects[..], [Effect::Push(_)]), opens);
        }
        let mut cx = Cx::nowhere();
        let mut form = settings_form(&now, &now.providers[3]);
        for code in [KeyCode::Char('k'), KeyCode::Enter] {
            form.key(code.into(), &mut cx);
        }
        assert!(matches!(cx.effects[..], [Effect::Push(_)]));
        assert!(terms(&now.providers[3]).contains("⚠ Read this first."));
        assert!(!terms(&now.providers[0]).contains('⚠'));
    }
}
