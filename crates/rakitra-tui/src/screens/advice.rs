// SPDX-License-Identifier: AGPL-3.0-only
//! T12: what the AI Advisor thinks about one event, what it would do first, or whether a rule can
//! start to block (EZ-13). Nothing is sent before the person asks.

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::text::{date, localize, next_day};
use rakitra_client::{
    Advice, AdviceAnswer, AdviceStep, AdvisorState, AskRequest, Done, EventDetail, Fact, Facts,
    FactsRequest, KnownAs,
};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};

use super::app::AppView;
use super::apps::change_mode;
use super::event::{block, judge, let_through};
use super::rules::{RuleView, set_mode};
use super::{DOCTOR, FALSE_POSITIVES, READINESS};
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Effect, Keys, Reader, Screen, Slot, Text, clean, span, verdict};

/// What a question is about.
#[derive(Clone, PartialEq, Eq)]
enum About {
    Event(String),
    /// "What should I do first?"
    Next,
    /// A rule that only records.
    Rule(String),
    /// An application where no rule blocks.
    App(String),
}

pub struct AdviceView {
    about: About,
    detail: Slot<EventDetail>,
    state: Slot<AdvisorState>,
    /// An earlier answer, and then the question that this person asks.
    advice: Slot<Option<Advice>>,
    preview: Slot<Facts>,
    rating: Slot<Done>,
    /// What was answered to "Did this help?".
    helped: Option<bool>,
    text: Text,
}

/// The keys of the steps to do first.
const NUMBERS: [&str; 5] = ["1", "2", "3", "4", "5"];

/// The key that does this step, the same as on the event.
fn key_of(step: &str) -> Option<(char, &'static str)> {
    match step {
        "let_through" => Some(('e', "open the form")),
        "open_setting" => Some(('e', "open the setting")),
        "mark_attack" => Some(('a', "mark it")),
        "block_ip" => Some(('b', "open the form")),
        "start_block" => Some(('b', "start to block")),
        "check_mistakes" => Some(('m', "open them")),
        "try_replay" => Some(('t', "open the rule")),
        _ => None,
    }
}

impl AdviceView {
    pub fn new(event: &str) -> Self {
        Self::about(About::Event(event.into()))
    }

    /// "What should I do first?"
    pub fn next() -> Self {
        Self::about(About::Next)
    }

    /// "Can this rule start to block?"
    pub fn rule(id: &str) -> Self {
        Self::about(About::Rule(id.into()))
    }

    /// The same for an application where no rule blocks.
    pub fn app(name: &str) -> Self {
        Self::about(About::App(name.into()))
    }

    fn about(about: About) -> Self {
        Self {
            about,
            detail: Slot::default(),
            state: Slot::default(),
            advice: Slot::default(),
            preview: Slot::default(),
            rating: Slot::default(),
            helped: None,
            text: Text::default(),
        }
    }

    fn advice(&self) -> Option<&Advice> {
        self.advice.value.as_ref()?.as_ref()
    }

    fn answer(&self) -> Option<&AdviceAnswer> {
        self.advice()?.answer.as_ref()
    }

    fn is(&self, state: &str) -> bool {
        self.advice().is_some_and(|advice| advice.state == state)
    }

    fn may_ask(&self) -> bool {
        let state = self.state.value.as_ref();
        state.is_some_and(|state| state.enabled && state.may_ask && state.questions_left > 0)
            && !self.is("thinking")
    }

    fn offers(&self, key: char) -> bool {
        let steps = self.answer().into_iter().flat_map(|answer| &answer.steps);
        steps.into_iter().any(|step| {
            step.title().is_some() && key_of(&step.step).is_some_and(|(known, _)| known == key)
        })
    }

    /// What Rakitra WAF wrote itself cannot be rated.
    fn may_rate(&self) -> bool {
        self.is("done") && self.advice().is_some_and(|advice| !advice.id.is_empty())
    }

    fn request(&self) -> FactsRequest {
        let mut request = FactsRequest::default();
        let (question, place, name) = match &self.about {
            About::Next => {
                request.question = "next".into();
                return request;
            }
            About::Event(id) => ("event", &mut request.event, id),
            About::Rule(id) => ("ready", &mut request.rule, id),
            About::App(name) => ("ready", &mut request.app, name),
        };
        *place = Some(name.clone());
        request.question = question.into();
        request
    }

    /// The steps to do first, as they are numbered.
    fn tasks(&self) -> impl Iterator<Item = &AdviceStep> {
        let steps = self.answer().into_iter().flat_map(|answer| &answer.steps);
        steps.filter(|step| step.task.is_some()).take(NUMBERS.len())
    }

    /// Goes to what a step is about. The person decides there.
    fn open(step: &AdviceStep, cx: &mut Cx) {
        let apps = step.task.as_ref().map_or(&[][..], |task| &task.apps);
        match (step.step.as_str(), apps) {
            ("open_app", [app]) => cx.push(AppView::new(app)),
            ("open_mistakes", _) => cx.effects.push(Effect::Go(FALSE_POSITIVES)),
            ("open_readiness", _) => cx.effects.push(Effect::Go(READINESS)),
            _ => cx.effects.push(Effect::Go(DOCTOR)),
        }
    }

    fn load_state(&mut self, cx: &Cx) {
        self.state.load(cx, async |client| client.advisor().await);
    }

    fn ask(&mut self, cx: &Cx) {
        let FactsRequest {
            question,
            event,
            rule,
            app,
        } = self.request();
        let request = AskRequest {
            question,
            event,
            rule,
            app,
            again: self.advice().is_some(),
        };
        self.helped = None;
        self.advice.load(cx, async move |client| {
            client.ask_advisor(&request).await.map(Some)
        });
    }

    fn follow(&mut self, cx: &Cx) {
        let Some(id) = self.advice().map(|advice| advice.id.clone()) else {
            return;
        };
        self.advice
            .load(cx, async move |client| client.advice(&id).await.map(Some));
    }

    fn stop(&mut self, cx: &Cx) {
        let Some(id) = self.advice().map(|advice| advice.id.clone()) else {
            return;
        };
        self.advice.load(cx, async move |client| {
            client.stop_advice(&id).await.map(Some)
        });
    }

    /// What was sent, or what would be sent first.
    fn show_facts(&mut self, cx: &mut Cx) {
        if let Some(advice) = self.advice().filter(|advice| !advice.facts.is_empty()) {
            let about = format!(
                "This is everything that {} received. Sensitive data was replaced first.",
                advice.provider
            );
            let lines = facts(cx.theme, &about, &advice.facts, &advice.names);
            cx.push(Reader::new("What was sent", lines).window());
            return;
        }
        let request = self.request();
        self.preview
            .load(cx, async move |client| client.advisor_facts(&request).await);
        cx.say(Tone::Muted, "Collecting the facts. Nothing is sent.");
    }

    fn describe(&mut self, theme: Theme) {
        let mut lines = self.lines(theme);
        if let Some(error) = &self.advice.error {
            lines.push(Line::default());
            lines.push(theme.span(format!("✕ {}", clean(error)), Tone::Bad).into());
        }
        self.text.replace(lines);
    }

    fn lines(&self, theme: Theme) -> Vec<Line<'static>> {
        let Some(state) = &self.state.value else {
            return self.state.missing(theme).into_iter().collect();
        };
        if !state.enabled {
            let text = "An admin can turn it on under Settings, AI Advisor.";
            return verdict(theme, Tone::Muted, "The AI Advisor is off", text);
        }
        let mut lines = Vec::new();
        if let Some(advice) = self.advice() {
            match (advice.state.as_str(), &advice.answer) {
                ("done", Some(answer)) => return answer_lines(theme, advice, answer, self.helped),
                ("thinking", _) => {
                    let title = format!("{} is reading the facts…", clean(&advice.provider));
                    let looked = advice.looked.last();
                    let looked = looked.map(|text| format!("Looks at: {text}"));
                    return verdict(theme, Tone::Brand, title, looked.unwrap_or_default());
                }
                ("stopped", _) => {
                    lines.push(span("Stopped. Nothing more is sent.").into());
                    lines.push(Line::default());
                }
                _ => {
                    let why = advice.error.as_deref().unwrap_or_default();
                    lines.extend(verdict(theme, Tone::Bad, "There is no answer", why));
                    lines.push(Line::default());
                }
            }
        } else if self.advice.value.is_none() && self.advice.is_running() {
            return vec![theme.span("Loading…", Tone::Muted).into()];
        }
        let title = match &self.about {
            About::Event(_) => "A second opinion".to_owned(),
            About::Next => "What should I do first?".to_owned(),
            About::Rule(name) | About::App(name) => {
                format!("Can {} start to block?", clean(name))
            }
        };
        lines.push(Span::styled(title, theme.heading()).into());
        let text = if !state.may_ask && !matches!(self.about, About::Event(_)) {
            "Nobody with the same rights asked this in the last days. Your account cannot ask it."
                .into()
        } else if !state.may_ask {
            "Nobody asked the Advisor about this event, or you may not see all of the facts in \
             the answer. Your account cannot ask it."
                .into()
        } else if state.questions_left == 0 {
            format!(
                "All {} questions of today were asked. You can ask again after {}.",
                state.questions_per_day,
                next_day()
            )
        } else {
            let company = state.company().map_or("the company", |found| &found.name);
            let does = match self.about {
                About::Event(_) => "looks at the facts and tells you what it thinks",
                About::Rule(_) | About::App(_) => {
                    "looks at what was found so far, and says whether real visitors would be \
                     stopped"
                }
                About::Next => {
                    "looks at the security check, possible mistakes, and rules that can start to \
                     block, and says what matters most"
                }
            };
            format!(
                "A language model {does}. Press i to ask, or s to see first what is sent to \
                 {company}."
            )
        };
        lines.push(theme.span(text, Tone::Muted).into());
        lines
    }
}

fn step_lines(theme: Theme, number: usize, step: &AdviceStep) -> Vec<Line<'static>> {
    let Some(title) = step.title() else {
        return Vec::new();
    };
    let title = clean(title);
    let task = step.task.as_ref();
    if task.is_some_and(|task| task.done) {
        let text = format!("{number}. ✓ {title}  done");
        return vec![theme.span(text, Tone::Good).into()];
    }
    let mut first = vec![span(format!("{number}. {title}"))];
    if task.is_some() {
        first.push(theme.span(format!("  [{number}]"), Tone::Brand));
        first.push(theme.span(" open", Tone::Muted));
    }
    if let Some((key, text)) = key_of(&step.step) {
        first.push(theme.span(format!("  [{key}]"), Tone::Brand));
        first.push(theme.span(format!(" {text}"), Tone::Muted));
    }
    let mut lines = vec![
        first.into(),
        theme
            .span(
                format!(
                    "   {}{}",
                    clean(&step.why),
                    task.map_or_else(String::new, |task| in_facts(&task.facts))
                ),
                Tone::Muted,
            )
            .into(),
    ];
    if let Some(warning) = &step.warning {
        let text = format!("   ⚠ {}", clean(warning));
        lines.push(theme.span(text, Tone::Attention).into());
    }
    lines
}

/// `  facts 1, 2`
fn in_facts(numbers: &[u32]) -> String {
    let word = if numbers.len() == 1 { "fact" } else { "facts" };
    let numbers: Vec<_> = numbers.iter().map(ToString::to_string).collect();
    if numbers.is_empty() {
        return String::new();
    }
    format!("  {word} {}", numbers.join(", "))
}

fn answer_lines(
    theme: Theme,
    advice: &Advice,
    answer: &AdviceAnswer,
    helped: Option<bool>,
) -> Vec<Line<'static>> {
    let tone = match answer.verdict.as_str() {
        "attack" => Tone::Bad,
        "visitor" | "ready" => Tone::Good,
        _ => Tone::Attention,
    };
    let next = advice.question == "next";
    let mut lines = match next {
        true => vec![Span::styled("What to do first", theme.heading()).into()],
        false => verdict(theme, tone, answer.title(), ""),
    };
    lines.push(span(clean(&answer.summary)).into());
    let heading = |text: &'static str| Line::from(Span::styled(text, theme.heading()));
    if !answer.reasons.is_empty() {
        lines.extend([Line::default(), heading("Why")]);
    }
    for reason in &answer.reasons {
        lines.push(
            vec![
                span(format!("· {}", localize(&clean(&reason.text)))),
                theme.span(in_facts(&reason.facts), Tone::Muted),
            ]
            .into(),
        );
    }
    let steps = answer.steps.iter().filter(|step| step.title().is_some());
    let steps: Vec<_> = steps
        .zip(1..)
        .flat_map(|(step, number)| step_lines(theme, number, step))
        .collect();
    if !steps.is_empty() {
        lines.push(Line::default());
        lines.extend((!next).then(|| heading("What to do")));
        lines.extend(steps);
    }
    if let Some(note) = &answer.note {
        lines.push(Line::default());
        let text = format!("⚠ {}", clean(note));
        lines.push(theme.span(text, Tone::Attention).into());
    }
    if advice.provider.is_empty() {
        let text = "Written by Rakitra WAF. Nothing was sent.";
        lines.extend([Line::default(), theme.span(text, Tone::Muted).into()]);
        return lines;
    }
    let tested = if advice.tested { "" } else { " (not tested)" };
    let about = format!(
        "Written by a language model. It can be wrong. {}, {}{tested}, asked by {} on {}.",
        clean(&advice.provider),
        clean(&advice.model),
        clean(&advice.person),
        date(advice.time)
    );
    lines.extend([Line::default(), theme.span(about, Tone::Muted).into()]);
    let help = match helped.or(advice.helped) {
        Some(true) => "Did this help? You said yes.",
        Some(false) => "Did this help? You said no.",
        None => "Did this help? y: yes, n: no.",
    };
    lines.push(theme.span(help, Tone::Note).into());
    lines
}

/// The facts as a language model gets them, and who is who.
pub fn facts(theme: Theme, about: &str, facts: &[Fact], names: &[KnownAs]) -> Vec<Line<'static>> {
    let mut lines: Vec<Line<'static>> = vec![theme.span(clean(about), Tone::Muted).into()];
    for fact in facts {
        lines.push(Line::default());
        lines.push(
            vec![
                theme.span(format!("Fact {}  ", fact.number), Tone::Muted),
                Span::styled(clean(&fact.about), theme.heading()),
            ]
            .into(),
        );
        lines.extend(
            fact.lines
                .iter()
                .map(|line| span(localize(&clean(line))).into()),
        );
    }
    if !names.is_empty() {
        lines.push(Line::default());
        let text = "Who is who. Only you see this. It is never sent.";
        lines.push(theme.span(text, Tone::Note).into());
    }
    for known in names {
        lines.push(
            vec![
                theme.span(format!("{:<16} ", clean(&known.alias)), Tone::Muted),
                span(clean(&known.name)),
            ]
            .into(),
        );
    }
    lines
}

impl Screen for AdviceView {
    fn title(&self) -> String {
        "AI Advisor".into()
    }

    fn keys(&self) -> Keys {
        let mut keys = Keys::new();
        if self.is("thinking") {
            return vec![("x", "stop"), ("Esc", "back")];
        }
        if self.may_ask() {
            let again = self.advice().is_some();
            keys.push(("i", if again { "ask again" } else { "ask" }));
        }
        if self.state.value.as_ref().is_some_and(|state| state.enabled) {
            let sent = self.is("done");
            keys.push((
                "s",
                if sent {
                    "see what was sent"
                } else {
                    "see what is sent"
                },
            ));
        }
        for (key, name, text) in [
            ('e', "e", "let through"),
            ('a', "a", "an attack"),
            (
                'b',
                "b",
                match self.about {
                    About::Event(_) => "block IP",
                    _ => "start to block",
                },
            ),
            ('m', "m", "mistakes"),
            ('t', "t", "open the rule"),
        ] {
            if self.offers(key) {
                keys.push((name, text));
            }
        }
        let open = self.tasks().zip(NUMBERS);
        let open = open.filter(|(step, _)| step.task.as_ref().is_some_and(|task| !task.done));
        if let Some((_, key)) = open.into_iter().next() {
            keys.push((key, "open a step"));
        }
        if self.may_rate() {
            keys.push(("y", "it helped"));
            keys.push(("n", "it did not"));
        }
        keys
    }

    fn load(&mut self, cx: &mut Cx) {
        if let About::Event(id) = self.about.clone() {
            self.detail
                .load(cx, async move |client| client.event(&id).await);
        }
        self.load_state(cx);
        // A question that failed or was stopped is only known here.
        if self.advice().is_none() {
            let about = self.about.clone();
            self.advice.load(cx, async move |client| match &about {
                About::Event(id) => client.advice_about(id).await,
                About::Next => client.advice_next().await,
                About::Rule(rule) => client.advice_ready(Some(rule), None).await,
                About::App(app) => client.advice_ready(None, Some(app)).await,
            });
        }
        self.describe(cx.theme);
    }

    fn tick(&mut self, cx: &mut Cx) {
        if self.is("thinking") && !self.advice.is_running() {
            self.follow(cx);
        }
    }

    fn poll(&mut self, cx: &mut Cx) {
        self.detail.poll();
        let mut changed = self.state.poll();
        if self.advice.poll() {
            changed = true;
            // One question less is left.
            if !self.is("thinking") && self.state.value.is_some() {
                self.load_state(cx);
            }
        }
        if changed {
            self.describe(cx.theme);
        }
        if self.preview.poll() {
            match (self.preview.value.take(), &self.preview.error) {
                (Some(found), _) => {
                    let about = "This is what is sent first. Sensitive data is replaced before it \
                                 leaves this server.";
                    let lines = facts(cx.theme, about, &found.facts, &found.names);
                    cx.message = None;
                    cx.push(Reader::new("What is sent", lines).window());
                }
                (None, Some(error)) => cx.say(Tone::Bad, format!("✕ {error}")),
                (None, None) => {}
            }
        }
        if self.rating.poll() {
            if self.rating.value.take().is_some() {
                cx.say(Tone::Good, "✓ Thank you. This stays on your server.");
            } else if let Some(error) = &self.rating.error {
                self.helped = None;
                cx.say(Tone::Bad, format!("✕ {error}"));
            }
            self.describe(cx.theme);
        }
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        let KeyCode::Char(letter) = key.code else {
            return self.text.key(key);
        };
        let event = self.detail.value.as_ref().map(|detail| &detail.event);
        match letter {
            'x' if self.is("thinking") => self.stop(cx),
            // A second press must not start a second question.
            'i' if self.may_ask() && !self.advice.is_running() => {
                self.ask(cx);
                cx.say(Tone::Muted, "Asking…");
            }
            's' if self.state.value.as_ref().is_some_and(|state| state.enabled)
                && !self.is("thinking") =>
            {
                self.show_facts(cx);
            }
            '1'..='5' => {
                let index = usize::try_from(u32::from(letter) - u32::from('1')).unwrap_or(0);
                let step = self.tasks().nth(index).cloned();
                // Otherwise it leads to the menu, as everywhere.
                let Some(step) =
                    step.filter(|step| step.task.as_ref().is_some_and(|task| !task.done))
                else {
                    return self.tasks().next().is_some();
                };
                Self::open(&step, cx);
            }
            'y' | 'n' if self.may_rate() => {
                let helped = letter == 'y';
                let Some(id) = self.advice().map(|advice| advice.id.clone()) else {
                    return false;
                };
                self.helped = Some(helped);
                self.rating.load(cx, async move |client| {
                    client.rate_advice(&id, helped).await
                });
            }
            'b' | 'm' | 't' if self.offers(letter) && event.is_none() => {
                match (letter, &self.about) {
                    ('m', _) => cx.effects.push(Effect::Go(FALSE_POSITIVES)),
                    ('b', About::Rule(rule)) => cx.push(set_mode(rule, "block")),
                    // The application decides there, so another mode of a rule would not block.
                    ('b', About::App(app)) => {
                        cx.push(change_mode(app.clone(), "block", "", None));
                    }
                    ('t', About::Rule(rule)) => cx.push(RuleView::new(rule)),
                    _ => return false,
                }
            }
            'e' | 'a' | 'b' if self.offers(letter) => match (letter, event) {
                ('e', Some(event)) => let_through(cx, event),
                ('b', Some(event)) => block(cx, event),
                ('a', Some(event)) => cx.push(judge(&event.id, "attack")),
                _ => return false,
            },
            _ => return self.text.key(key),
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        self.text.draw(frame, area, theme);
    }
}

#[cfg(test)]
mod tests {
    use rakitra_client::{AdviceReason, AdviceTask};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;
    use crate::ui::Effect;

    fn state() -> AdvisorState {
        AdvisorState {
            enabled: true,
            may_ask: true,
            provider: None,
            model: "m-1".into(),
            project: None,
            region: None,
            key: true,
            questions_per_day: 100,
            questions_left: 5,
            viewers_may_ask: false,
            send_marked_values: true,
            chat: rakitra_client::ChatState::default(),
            providers: Vec::new(),
        }
    }

    fn step(step: &str) -> AdviceStep {
        AdviceStep {
            step: step.into(),
            why: "Because".into(),
            warning: (step == "let_through").then(|| "This makes protection weaker.".into()),
            task: None,
        }
    }

    fn done(steps: &[&str]) -> Advice {
        Advice {
            id: "a1".into(),
            state: "done".into(),
            event: Some("RKT-7F3A-91C2".into()),
            provider: "OpenAI".into(),
            model: "m-1".into(),
            person: "Ana".into(),
            answer: Some(AdviceAnswer {
                verdict: "visitor".into(),
                summary: "Readers share \u{1b}[31mcode.".into(),
                reasons: vec![AdviceReason {
                    text: "Many did the same".into(),
                    facts: vec![2],
                }],
                steps: steps.iter().map(|name| step(name)).collect(),
                note: None,
            }),
            facts: vec![Fact {
                number: 2,
                about: "Similar events".into(),
                lines: vec!["31 visitors".into()],
            }],
            ..Advice::default()
        }
    }

    fn view(state: AdvisorState, advice: Option<Advice>) -> AdviceView {
        let mut view = AdviceView::new("RKT-7F3A-91C2");
        view.state.value = Some(state);
        view.advice.value = Some(advice);
        view.describe(Theme::without_colors());
        view
    }

    fn text(view: &mut AdviceView) -> String {
        let mut terminal = Terminal::new(TestBackend::new(78, 19)).unwrap();
        let theme = Theme::without_colors();
        terminal
            .draw(|frame| view.draw(frame, frame.area(), theme))
            .unwrap();
        terminal.backend().to_string()
    }

    fn names(view: &AdviceView) -> Vec<&'static str> {
        view.keys().into_iter().map(|(key, _)| key).collect()
    }

    #[test]
    fn shows_the_answer_and_only_keys_of_steps_that_are_offered() {
        let mut view = view(
            state(),
            Some(done(&["let_through", "unknown", "do_nothing"])),
        );
        let shown = text(&mut view);
        for part in [
            "✓ Probably a real visitor",
            "· Many did the same  fact 2",
            "1. Let this value through on this page  [e] open the form",
            "⚠ This makes protection weaker.",
            "2. Leave it as it is",
            "It can be wrong. OpenAI, m-1 (not tested)",
        ] {
            assert!(shown.contains(part), "{part} not in\n{shown}");
        }
        assert!(!shown.contains('\u{1b}') && !shown.contains("unknown"));
        assert_eq!(names(&view), ["i", "s", "e", "y", "n"]);
        let mut cx = Cx::nowhere();
        for key in ['a', 'b'] {
            assert!(!view.key(KeyCode::Char(key).into(), &mut cx), "{key}");
        }
        assert!(view.key(KeyCode::Char('s').into(), &mut cx));
        assert!(matches!(cx.effects[..], [Effect::Push(_)]));
    }

    #[test]
    fn shows_what_to_do_first_and_opens_it() {
        let task = |name: &str, title: &str, apps: &[&str], done| AdviceStep {
            task: Some(AdviceTask {
                title: title.into(),
                apps: apps.iter().map(|app| (*app).into()).collect(),
                facts: vec![1],
                done,
                ..AdviceTask::default()
            }),
            ..step(name)
        };
        let mut advice = done(&[]);
        advice.question = "next".into();
        advice.event = None;
        let answer = advice.answer.as_mut().unwrap();
        answer.reasons.clear();
        answer.steps = vec![
            task(
                "open_finding",
                "Turn on protection for blog",
                &["blog"],
                true,
            ),
            task(
                "open_mistakes",
                "Look at 4 possible mistakes in shop",
                &["shop"],
                false,
            ),
        ];
        let mut view = AdviceView::next();
        view.state.value = Some(state());
        view.advice.value = Some(Some(advice.clone()));
        view.describe(Theme::without_colors());
        let shown = text(&mut view);
        for part in [
            "What to do first",
            "1. ✓ Turn on protection for blog  done",
            "2. Look at 4 possible mistakes in shop  [2] open",
            "Because  fact 1",
        ] {
            assert!(shown.contains(part), "{part} not in\n{shown}");
        }
        assert!(!shown.contains("Not sure"), "{shown}");
        assert_eq!(names(&view), ["i", "s", "2", "y", "n"]);
        let mut cx = Cx::nowhere();
        // What is done has nothing to open, and does not go to the menu by surprise.
        assert!(view.key(KeyCode::Char('1').into(), &mut cx) && cx.effects.is_empty());
        assert!(view.key(KeyCode::Char('2').into(), &mut cx));
        assert!(matches!(cx.effects[..], [Effect::Go(FALSE_POSITIVES)]));

        // Nobody was asked, so there is nothing to rate.
        advice.id = String::new();
        advice.provider = String::new();
        view.advice.value = Some(Some(advice));
        view.describe(Theme::without_colors());
        assert!(text(&mut view).contains("Nothing was sent."));
        assert_eq!(names(&view), ["i", "s", "2"]);
    }

    #[test]
    fn says_why_nobody_can_be_asked() {
        let off = AdvisorState {
            enabled: false,
            ..state()
        };
        let used = AdvisorState {
            questions_left: 0,
            ..state()
        };
        let reader = AdvisorState {
            may_ask: false,
            ..state()
        };
        for (state, wanted) in [
            (off, "The AI Advisor is off"),
            (used, "All 100 questions of today were asked."),
            (reader, "Your account cannot ask it."),
        ] {
            let mut view = view(state, None);
            let shown = text(&mut view);
            assert!(shown.contains(wanted), "{shown}");
            assert!(!names(&view).contains(&"i"));
            let mut cx = Cx::nowhere();
            assert!(!view.key(KeyCode::Char('i').into(), &mut cx));
        }
    }

    #[test]
    fn a_question_that_is_running_can_only_be_stopped() {
        let thinking = Advice {
            state: "thinking".into(),
            provider: "OpenAI".into(),
            looked: vec!["Similar events".into()],
            ..Advice::default()
        };
        let mut view = view(state(), Some(thinking));
        let shown = text(&mut view);
        assert!(shown.contains("OpenAI is reading the facts…"), "{shown}");
        assert!(shown.contains("Looks at: Similar events"), "{shown}");
        assert_eq!(names(&view), ["x", "Esc"]);
    }
}
