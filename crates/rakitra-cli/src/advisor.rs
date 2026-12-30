// SPDX-License-Identifier: AGPL-3.0-only
//! `advisor`: asks a language model about an event, and sets that up (EZ-13).

use std::io::{self, Write};
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Result, anyhow, bail};
use clap::{ArgAction, Args, Subcommand, ValueEnum};
use rakitra_client::text::{date, localize, next_day, one_line, printable};
use rakitra_client::{
    Advice, AdviceAnswer, AdviceStep, AdvisorChange, AdvisorState, AskRequest, Client, ClientError,
    Facts, FactsRequest, KnownAs, ProviderInfo,
};
use rakitra_rules::{AdvisorProvider, ChatMode};

use crate::integrations::secret;
use crate::manage::{Consent, Loosening, change};
use crate::{Server, ask, print, run};

/// Between two questions whether there is an answer.
const PAUSE: Duration = Duration::from_secs(1);

#[derive(Debug, Subcommand)]
pub enum AdvisorCommand {
    /// Ask: was this a real visitor?
    Event {
        /// ID from the block page, e.g. RKT-7F3A-91C2
        id: String,
        /// Ask again, also when there is an answer about the same facts
        #[arg(long, conflicts_with = "show_facts")]
        again: bool,
        /// Also show everything that the company received
        #[arg(long, conflicts_with = "show_facts")]
        sent: bool,
        /// Only show the facts that would be sent first. Sends nothing
        #[arg(long)]
        show_facts: bool,
        #[command(flatten)]
        server: Server,
    },
    /// Ask: what should I do first?
    Next {
        /// Ask again, also when nothing new came up
        #[arg(long, conflicts_with = "show_facts")]
        again: bool,
        /// Also show everything that the company received
        #[arg(long, conflicts_with = "show_facts")]
        sent: bool,
        /// Only show the facts that would be sent first. Sends nothing
        #[arg(long)]
        show_facts: bool,
        #[command(flatten)]
        server: Server,
    },
    /// Ask: can this rule start to block?
    Ready {
        /// ID of a rule that only records, see `readiness`
        #[arg(required_unless_present = "app")]
        rule: Option<String>,
        /// An application where no rule blocks, in place of one rule
        #[arg(long, conflicts_with = "rule")]
        app: Option<String>,
        /// Ask again, also when nothing new was found
        #[arg(long, conflicts_with = "show_facts")]
        again: bool,
        /// Also show everything that the company received
        #[arg(long, conflicts_with = "show_facts")]
        sent: bool,
        /// Only show the facts that would be sent first. Sends nothing
        #[arg(long)]
        show_facts: bool,
        #[command(flatten)]
        server: Server,
    },
    /// Say whether the last answer helped. This stays on the server
    Helped {
        /// ID of the event or of the rule, app:NAME, or next for: what should I do first?
        id: String,
        answer: YesNo,
        #[command(flatten)]
        server: Server,
    },
    /// Show whether it is on, which company is asked, and what that company does with the data
    Status {
        /// Show all companies that can be chosen
        #[arg(long)]
        companies: bool,
        #[command(flatten)]
        server: Server,
    },
    /// Turn it on, or change settings. Anything not given stays as it is
    Set(#[command(flatten)] Box<SetArgs>),
    /// Turn it off. The other settings are kept
    Off {
        #[command(flatten)]
        consent: Consent,
        #[command(flatten)]
        loosening: Loosening,
        #[command(flatten)]
        server: Server,
    },
    /// Send one fixed sentence to the company, and no data of yours
    Test {
        #[command(flatten)]
        server: Server,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum YesNo {
    Yes,
    No,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Company {
    Openai,
    Anthropic,
    /// Google Cloud, with Gemini in Vertex AI
    #[value(alias = "google_vertex")]
    Google,
    Deepseek,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ChatChoice {
    Off,
    Look,
}

impl From<ChatChoice> for ChatMode {
    fn from(choice: ChatChoice) -> Self {
        match choice {
            ChatChoice::Off => Self::Off,
            ChatChoice::Look => Self::Look,
        }
    }
}

impl From<Company> for AdvisorProvider {
    fn from(company: Company) -> Self {
        match company {
            Company::Openai => Self::Openai,
            Company::Anthropic => Self::Anthropic,
            Company::Google => Self::GoogleVertex,
            Company::Deepseek => Self::Deepseek,
        }
    }
}

#[derive(Debug, Args)]
pub struct SetArgs {
    /// The company that offers the model
    #[arg(long)]
    provider: Option<Company>,
    /// Name of the model, see `advisor status --companies`
    #[arg(long)]
    model: Option<String>,
    /// File with the API key, or - to read it from stdin. For Google Cloud the JSON file of a
    /// service account
    #[arg(long)]
    key_file: Option<PathBuf>,
    /// Google Cloud: where data is processed, e.g. europe-west4
    #[arg(long)]
    region: Option<String>,
    /// Google Cloud: if not given, the project of the key
    #[arg(long)]
    project: Option<String>,
    /// For everyone together
    #[arg(long)]
    questions_per_day: Option<u32>,
    #[arg(long, action = ArgAction::Set, value_name = "true|false")]
    viewers_may_ask: Option<bool>,
    /// Send the value that a rule matched, masked. Without it, answers are less certain
    #[arg(long, action = ArgAction::Set, value_name = "true|false")]
    send_marked_values: Option<bool>,
    /// The AI chat, where people ask in their own words. `look` lets it read, and never change
    /// anything
    #[arg(long)]
    chat: Option<ChatChoice>,
    /// For everyone together
    #[arg(long, value_name = "NUMBER")]
    chat_messages_per_day: Option<u32>,
    #[arg(long, value_name = "NUMBER")]
    chat_messages_per_person: Option<u32>,
    /// How long people can read their conversations
    #[arg(long, value_name = "DAYS")]
    chat_keep_days: Option<u32>,
    #[command(flatten)]
    consent: Consent,
    #[command(flatten)]
    loosening: Loosening,
    #[command(flatten)]
    server: Server,
}

/// What a question is about.
#[derive(Debug, Clone, PartialEq, Eq)]
enum About {
    Event(String),
    /// "What should I do first?"
    Next,
    Rule(String),
    App(String),
}

impl About {
    /// From the argument of `helped`.
    fn read(text: &str) -> Self {
        let event = text
            .get(..4)
            .is_some_and(|start| start.eq_ignore_ascii_case("RKT-"));
        match text.strip_prefix("app:") {
            Some(app) => Self::App(app.into()),
            None if event => Self::Event(text.into()),
            None if text.eq_ignore_ascii_case("next") => Self::Next,
            None => Self::Rule(text.into()),
        }
    }

    fn of(advice: &Advice) -> Self {
        match (&advice.event, &advice.rule, &advice.app) {
            (Some(event), ..) => Self::Event(event.clone()),
            (_, Some(rule), _) => Self::Rule(rule.clone()),
            (_, _, Some(app)) => Self::App(app.clone()),
            _ => Self::Next,
        }
    }

    /// The other way around of `read`.
    fn name(&self) -> String {
        match self {
            Self::Event(name) | Self::Rule(name) => one_line(name),
            Self::App(app) => format!("app:{}", one_line(app)),
            Self::Next => "next".into(),
        }
    }

    fn facts(&self) -> FactsRequest {
        let request = |question: &str| FactsRequest {
            question: question.into(),
            ..FactsRequest::default()
        };
        match self.clone() {
            Self::Event(event) => FactsRequest {
                event: Some(event),
                ..request("event")
            },
            Self::Next => request("next"),
            Self::Rule(rule) => FactsRequest {
                rule: Some(rule),
                ..request("ready")
            },
            Self::App(app) => FactsRequest {
                app: Some(app),
                ..request("ready")
            },
        }
    }
}

pub fn execute(command: &AdvisorCommand) -> Result<bool> {
    match command {
        AdvisorCommand::Event {
            id,
            show_facts: true,
            server,
            ..
        } => show_facts(server, &About::Event(id.clone())),
        AdvisorCommand::Event {
            id,
            again,
            sent,
            server,
            ..
        } => answer(server, &About::Event(id.clone()), *again, *sent),
        AdvisorCommand::Next {
            show_facts: true,
            server,
            ..
        } => show_facts(server, &About::Next),
        AdvisorCommand::Next {
            again,
            sent,
            server,
            ..
        } => answer(server, &About::Next, *again, *sent),
        AdvisorCommand::Ready {
            rule,
            app,
            again,
            sent,
            show_facts: only_facts,
            server,
        } => {
            let about = match (rule, app) {
                (_, Some(app)) => About::App(app.clone()),
                (rule, None) => About::Rule(rule.clone().unwrap_or_default()),
            };
            if *only_facts {
                return show_facts(server, &about);
            }
            answer(server, &about, *again, *sent)
        }
        AdvisorCommand::Helped { id, answer, server } => helped(server, id, *answer),
        AdvisorCommand::Status { companies, server } => {
            let found = ask(server, async |client| client.advisor().await)?;
            print(server, &found, |out| {
                describe_state(out, &found)?;
                if *companies {
                    writeln!(out)?;
                    return found
                        .providers
                        .iter()
                        .try_for_each(|company| describe_company(out, company));
                }
                Ok(())
            })?;
            Ok(true)
        }
        AdvisorCommand::Set(arguments) => set(arguments),
        AdvisorCommand::Off {
            consent,
            loosening,
            server,
        } => {
            let found = ask(server, async |client| client.advisor().await)?;
            let Some(provider) = found.provider else {
                bail!("the AI Advisor is not set up");
            };
            let request = AdvisorChange {
                enabled: false,
                ..found.unchanged(provider)
            };
            send(server, consent, loosening, &request)
        }
        AdvisorCommand::Test { server } => {
            let found = ask(server, async |client| client.advisor().await)?;
            let Some(provider) = found.provider else {
                bail!("the AI Advisor is not set up. See: rakitra-waf advisor set --help");
            };
            let request = found.unchanged(provider);
            let done = ask(server, async |client| client.test_advisor(&request).await)?;
            print(server, &done, |out| {
                writeln!(out, "{}", localize(&done.message))
            })?;
            Ok(true)
        }
    }
}

fn send(
    server: &Server,
    consent: &Consent,
    loosening: &Loosening,
    request: &AdvisorChange,
) -> Result<bool> {
    change(server, consent, loosening, async |client, step| {
        let request = AdvisorChange {
            dry_run: step.dry_run,
            accept_loosening: step.accept_loosening,
            ..request.clone()
        };
        client.set_advisor(&request).await
    })
}

fn set(arguments: &SetArgs) -> Result<bool> {
    let server = &arguments.server;
    let found = ask(server, async |client| client.advisor().await)?;
    let Some(provider) = arguments.provider.map(Into::into).or(found.provider) else {
        bail!("choose a company with --provider. See: rakitra-waf advisor status --companies");
    };
    let mut request = AdvisorChange {
        enabled: true,
        ..found.unchanged(provider)
    };
    if let Some(model) = &arguments.model {
        request.model.clone_from(model);
    }
    if request.model.is_empty() {
        let company = found.providers.iter().find(|info| info.id == provider);
        let models = company.map(models).unwrap_or_default();
        bail!("choose a model with --model: {models}");
    }
    request.key = arguments.key_file.as_deref().map(secret).transpose()?;
    if arguments.region.is_some() {
        request.region.clone_from(&arguments.region);
    }
    // The project of a new key is found in the key.
    if arguments.project.is_some() || request.key.is_some() {
        request.project.clone_from(&arguments.project);
    }
    request.questions_per_day = arguments
        .questions_per_day
        .unwrap_or(request.questions_per_day);
    request.viewers_may_ask = arguments.viewers_may_ask.unwrap_or(request.viewers_may_ask);
    request.send_marked_values = arguments
        .send_marked_values
        .unwrap_or(request.send_marked_values);
    let mut chat = found.chat.unchanged();
    chat.mode = arguments.chat.map_or(chat.mode, Into::into);
    for (wanted, value) in [
        (arguments.chat_messages_per_day, &mut chat.messages_per_day),
        (
            arguments.chat_messages_per_person,
            &mut chat.messages_per_person,
        ),
        (arguments.chat_keep_days, &mut chat.keep_days),
    ] {
        *value = wanted.unwrap_or(*value);
    }
    request.chat = Some(chat);
    send(server, &arguments.consent, &arguments.loosening, &request)
}

fn models(company: &ProviderInfo) -> String {
    let models = company.models.iter().map(|model| {
        let note = if model.tested { "" } else { " (not tested)" };
        format!("{}{note}", model.id)
    });
    models.collect::<Vec<_>>().join(", ")
}

fn describe_state(out: &mut dyn Write, found: &AdvisorState) -> io::Result<()> {
    let Some(company) = found.company() else {
        return writeln!(
            out,
            "The AI Advisor is off, and no company is chosen. Nothing is sent."
        );
    };
    match (found.enabled, found.key) {
        (true, true) => writeln!(out, "The AI Advisor is on.")?,
        (true, false) => writeln!(
            out,
            "✕ The API key cannot be read, so nobody can ask. Set it again with --key-file."
        )?,
        (false, _) => writeln!(out, "The AI Advisor is off. Nothing is sent.")?,
    }
    let yes_no = |value| if value { "yes" } else { "no" };
    writeln!(out, "Company         {}", company.name)?;
    let known = company.models.iter().find(|model| model.id == found.model);
    let tested = known.is_some_and(|model| model.tested);
    let note = if tested { "" } else { " (not tested)" };
    writeln!(out, "Model           {}{note}", one_line(&found.model))?;
    if let Some(region) = &found.region {
        writeln!(out, "Region          {}", one_line(region))?;
    }
    if let Some(project) = &found.project {
        writeln!(out, "Project         {}", one_line(project))?;
    }
    writeln!(
        out,
        "Questions       {} of {} left, until {}",
        found.questions_left,
        found.questions_per_day,
        next_day()
    )?;
    writeln!(out, "Viewers ask     {}", yes_no(found.viewers_may_ask))?;
    writeln!(out, "Matched values  {}", yes_no(found.send_marked_values))?;
    let chat = &found.chat;
    if chat.mode == ChatMode::Off {
        writeln!(out, "Chat            off")?;
    } else {
        writeln!(
            out,
            "Chat            only reads, {} messages each day, {} for one person, kept {} days",
            chat.messages_per_day, chat.messages_per_person, chat.keep_days
        )?;
    }
    writeln!(out)?;
    describe_company(out, company)
}

fn describe_company(out: &mut dyn Write, company: &ProviderInfo) -> io::Result<()> {
    writeln!(out, "{}, {}", company.name, company.host)?;
    writeln!(out, "  Models    {}", models(company))?;
    writeln!(out, "  Training  {}", company.training)?;
    writeln!(out, "  Kept      {}", company.kept)?;
    writeln!(out, "  Stored    {}", company.place)?;
    if let Some(warning) = &company.warning {
        writeln!(out, "  ⚠ {warning}")?;
    }
    writeln!(
        out,
        "  Source    {}, read on {}",
        company.source, company.read_on
    )
}

fn show_facts(server: &Server, about: &About) -> Result<bool> {
    let request = about.facts();
    let found = ask(server, async |client| client.advisor_facts(&request).await)?;
    print(server, &found, |out| {
        writeln!(
            out,
            "Nothing was sent. A language model would get to see this:"
        )?;
        describe_facts(out, &found)
    })?;
    Ok(true)
}

pub(crate) fn describe_facts(out: &mut dyn Write, found: &Facts) -> io::Result<()> {
    for fact in &found.facts {
        writeln!(out, "\nFact {}  {}", fact.number, one_line(&fact.about))?;
        for line in &fact.lines {
            writeln!(out, "    {}", one_line(line))?;
        }
    }
    if !found.names.is_empty() {
        writeln!(out, "\nOnly you see these names. They are never sent:")?;
    }
    for KnownAs { alias, name } in &found.names {
        writeln!(out, "    {alias:<15}  {}", one_line(name))?;
    }
    Ok(())
}

/// Asks, and shows the answer.
fn answer(server: &Server, about: &About, again: bool, sent: bool) -> Result<bool> {
    let (advice, client_ip) = run(server, async |client| {
        let advice = converse(&client, about, again).await?;
        let steps = advice.answer.iter().flat_map(|answer| &answer.steps);
        let block = steps.into_iter().any(|step| step.step == "block_ip");
        let client_ip = match about {
            About::Event(id) if block => client.event(id).await?.event.client,
            _ => None,
        };
        Ok((advice, client_ip))
    })?;
    let Some(answer) = &advice.answer else {
        bail!("there is no answer");
    };
    print(server, &advice, |out| {
        describe_answer(out, &advice, answer, client_ip.as_deref())?;
        if sent && !advice.provider.is_empty() {
            writeln!(
                out,
                "\nThis is everything that {} received. Sensitive data was replaced first.",
                advice.provider
            )?;
            let facts = Facts {
                facts: advice.facts.clone(),
                names: advice.names.clone(),
            };
            describe_facts(out, &facts)?;
        }
        Ok(())
    })?;
    Ok(true)
}

/// Tells how far it is on standard error, so that the output only has the answer.
fn tell(text: &str) {
    let mut err = io::stderr().lock();
    let _ = writeln!(err, "{}", printable(one_line(text).as_bytes()));
}

/// Asks, and waits for the answer. Ctrl+C stops the question on the server too.
async fn converse(client: &Client<'_>, about: &About, again: bool) -> Result<Advice> {
    let state = client.advisor().await?;
    if state.enabled && !state.may_ask {
        // An answer that someone else asked for can still be read.
        return earlier(client, about).await?.ok_or_else(|| {
            anyhow!("you may not ask the Advisor, and there is no answer yet that you may read")
        });
    }
    let FactsRequest {
        question,
        event,
        rule,
        app,
    } = about.facts();
    let request = AskRequest {
        question,
        event,
        rule,
        app,
        again,
    };
    let mut advice = client.ask_advisor(&request).await?;
    if advice.state == "thinking" {
        tell(&format!(
            "{} is reading the facts… Ctrl+C stops it.",
            advice.provider
        ));
    }
    let mut told = 0;
    while advice.state == "thinking" {
        for looked in advice.looked.iter().skip(told) {
            tell(&format!("Looks at: {looked}"));
        }
        told = advice.looked.len();
        let next = async {
            tokio::time::sleep(PAUSE).await;
            client.advice(&advice.id).await
        };
        let next: Result<Advice, ClientError> = tokio::select! {
            next = next => next,
            _ = tokio::signal::ctrl_c() => client.stop_advice(&advice.id).await,
        };
        advice = next?;
    }
    match advice.state.as_str() {
        "done" => Ok(advice),
        "stopped" => bail!("stopped. Nothing more is sent"),
        _ => {
            let why = advice.error.unwrap_or_default();
            bail!("there is no answer: {}", one_line(&why))
        }
    }
}

async fn earlier(client: &Client<'_>, about: &About) -> Result<Option<Advice>, ClientError> {
    match about {
        About::Event(id) => client.advice_about(id).await,
        About::Next => client.advice_next().await,
        About::Rule(rule) => client.advice_ready(Some(rule), None).await,
        About::App(app) => client.advice_ready(None, Some(app)).await,
    }
}

/// The command that opens what a step is about. Each of them asks before it changes something.
fn command_for(step: &AdviceStep, about: &About, client_ip: Option<&str>) -> Option<String> {
    let app = step.task.as_ref().and_then(|task| match &*task.apps {
        [app] => Some(one_line(app)),
        _ => None,
    });
    let event = about.name();
    Some(match step.step.as_str() {
        "start_block" => match about {
            About::App(app) => format!("rakitra-waf app mode {} block", one_line(app)),
            _ => format!("rakitra-waf rule mode {event} block"),
        },
        "check_mistakes" => "rakitra-waf false-positive list".into(),
        // It tries every rule that only records.
        "try_replay" => "rakitra-waf replay --since 7d --enforce".into(),
        "open_finding" => "rakitra-waf doctor".into(),
        "open_app" => format!("rakitra-waf app show {}", app?),
        "open_mistakes" => "rakitra-waf false-positive list".into(),
        "open_readiness" => "rakitra-waf readiness".into(),
        "let_through" => {
            format!(
                "rakitra-waf exception add --event {event} --expires 7d --reason \"WHY IT IS SAFE\""
            )
        }
        "mark_attack" => format!("rakitra-waf false-positive dismiss {event}"),
        "block_ip" => format!("rakitra-waf access add {}", one_line(client_ip?)),
        "open_setting" => format!("rakitra-waf events show {event}"),
        _ => return None,
    })
}

fn describe_answer(
    out: &mut dyn Write,
    advice: &Advice,
    answer: &AdviceAnswer,
    client_ip: Option<&str>,
) -> io::Result<()> {
    // "What should I do first?" has no verdict.
    let next = advice.question == "next";
    if !next {
        writeln!(out, "{}", answer.title())?;
    }
    writeln!(out, "{}", one_line(&answer.summary))?;
    if !answer.reasons.is_empty() {
        writeln!(out, "\nWhy")?;
    }
    for reason in &answer.reasons {
        writeln!(
            out,
            "- {}{}",
            localize(&one_line(&reason.text)),
            in_facts(&reason.facts)
        )?;
    }
    let about = About::of(advice);
    let steps = answer.steps.iter();
    let steps: Vec<_> = steps
        .filter_map(|step| Some((step, step.title()?)))
        .collect();
    if !steps.is_empty() {
        writeln!(
            out,
            "\n{}",
            if next {
                "What to do first"
            } else {
                "What to do"
            }
        )?;
    }
    for ((step, title), number) in steps.into_iter().zip(1..) {
        let title = one_line(title);
        if step.task.as_ref().is_some_and(|task| task.done) {
            writeln!(out, "{number}. ✓ {title} (done)")?;
            continue;
        }
        writeln!(out, "{number}. {title}")?;
        let facts = step
            .task
            .as_ref()
            .map_or_else(String::new, |task| in_facts(&task.facts));
        writeln!(out, "   {}{facts}", one_line(&step.why))?;
        if let Some(warning) = &step.warning {
            writeln!(out, "   ⚠ {}", one_line(warning))?;
        }
        if let Some(command) = command_for(step, &about, client_ip) {
            writeln!(out, "   {command}")?;
        }
    }
    if let Some(note) = &answer.note {
        writeln!(out, "\n⚠ {}", one_line(note))?;
    }
    if advice.provider.is_empty() {
        return writeln!(out, "\nWritten by Rakitra WAF. Nothing was sent.");
    }
    let tested = if advice.tested { "" } else { " (not tested)" };
    writeln!(
        out,
        "\nWritten by a language model. It can be wrong. {}, {}{tested}, asked by {} on {}.",
        one_line(&advice.provider),
        one_line(&advice.model),
        one_line(&advice.person),
        date(advice.time)
    )?;
    writeln!(
        out,
        "Did this help? rakitra-waf advisor helped {} yes|no",
        about.name()
    )
}

/// ` (facts 1, 2)`
fn in_facts(numbers: &[u32]) -> String {
    let word = if numbers.len() == 1 { "fact" } else { "facts" };
    let numbers: Vec<_> = numbers.iter().map(ToString::to_string).collect();
    if numbers.is_empty() {
        return String::new();
    }
    format!(" ({word} {})", numbers.join(", "))
}

fn helped(server: &Server, id: &str, answer: YesNo) -> Result<bool> {
    let done = run(server, async |client| {
        let Some(advice) = earlier(&client, &About::read(id)).await? else {
            bail!("there is no answer that you may read");
        };
        if advice.state != "done" {
            bail!("there is no answer yet");
        }
        Ok(client.rate_advice(&advice.id, answer == YesNo::Yes).await?)
    })?;
    print(server, &done, |out| {
        writeln!(out, "{}", localize(&done.message))
    })?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use rakitra_client::{AdviceReason, AdviceTask, Fact};

    use super::*;

    fn step(step: &str, warning: Option<&str>) -> AdviceStep {
        AdviceStep {
            step: step.into(),
            why: "It is rare".into(),
            warning: warning.map(Into::into),
            task: None,
        }
    }

    #[test]
    fn shows_an_answer_with_the_commands_for_its_steps() {
        let answer = AdviceAnswer {
            verdict: "visitor".into(),
            summary: "Readers share code.".into(),
            reasons: vec![AdviceReason {
                text: "Many did the same".into(),
                facts: vec![1, 2],
            }],
            steps: vec![
                step("let_through", Some("This makes protection weaker.")),
                step("something_new", None),
                step("block_ip", None),
            ],
            note: Some("Look twice.".into()),
        };
        let advice = Advice {
            event: Some("RKT-7F3A-91C2".into()),
            provider: "OpenAI".into(),
            model: "m-1".into(),
            person: "Ana".into(),
            ..Advice::default()
        };
        let mut out = Vec::new();
        describe_answer(&mut out, &advice, &answer, Some("203.0.113.9")).unwrap();
        let text = String::from_utf8(out).unwrap();
        for part in [
            "Probably a real visitor\nReaders share code.",
            "- Many did the same (facts 1, 2)",
            "1. Let this value through on this page\n   It is rare\n   ⚠ This makes",
            "exception add --event RKT-7F3A-91C2 --expires 7d",
            "2. Block this visitor",
            "access add 203.0.113.9",
            "⚠ Look twice.",
            "It can be wrong. OpenAI, m-1 (not tested), asked by Ana",
        ] {
            assert!(text.contains(part), "{part} not in\n{text}");
        }
        assert!(!text.contains("something_new"), "{text}");
        // Without an IP there is nothing to block.
        assert_eq!(
            command_for(&step("block_ip", None), &About::Next, None),
            None
        );
    }

    #[test]
    fn a_question_about_a_rule_leads_to_its_commands() {
        for (name, command) in [
            ("sqli-001", "rakitra-waf rule mode sqli-001 block"),
            ("app:shop", "rakitra-waf app mode shop block"),
        ] {
            let about = About::read(name);
            assert_eq!(about.name(), name);
            let facts = about.facts();
            let advice = Advice {
                question: facts.question,
                rule: facts.rule,
                app: facts.app,
                ..Advice::default()
            };
            assert_eq!(About::of(&advice), about);
            let start = command_for(&step("start_block", None), &about, None);
            assert_eq!(start.as_deref(), Some(command));
        }
        assert_eq!(About::read("NEXT"), About::Next);
        assert_eq!(About::read("rkt-1"), About::Event("rkt-1".into()));
    }

    #[test]
    fn shows_what_to_do_first() {
        let task = |title: &str, apps: &[&str], done| {
            Some(AdviceTask {
                title: title.into(),
                apps: apps.iter().map(|app| (*app).into()).collect(),
                facts: vec![1],
                done,
                ..AdviceTask::default()
            })
        };
        let answer = AdviceAnswer {
            summary: "Two things can wait.".into(),
            steps: vec![
                AdviceStep {
                    task: task("Find out why shop does not answer", &["shop"], false),
                    ..step("open_app", None)
                },
                AdviceStep {
                    task: task("Turn on HTTPS for blog", &["blog"], true),
                    ..step("open_finding", None)
                },
            ],
            ..AdviceAnswer::default()
        };
        let show = |provider: &str| {
            let advice = Advice {
                question: "next".into(),
                provider: provider.into(),
                ..Advice::default()
            };
            let mut out = Vec::new();
            describe_answer(&mut out, &advice, &answer, None).unwrap();
            String::from_utf8(out).unwrap()
        };
        let text = show("OpenAI");
        for part in [
            "Two things can wait.\n\nWhat to do first\n1. Find out why shop does not answer\n   It \
             is rare (fact 1)\n   rakitra-waf app show shop\n",
            "2. ✓ Turn on HTTPS for blog (done)\n",
            "advisor helped next yes|no",
        ] {
            assert!(text.contains(part), "{part} not in\n{text}");
        }
        assert!(!text.contains("Not sure"), "{text}");
        assert!(show("").contains("Nothing was sent."));
    }

    #[test]
    fn facts_cannot_break_out_of_their_line() {
        let facts = Facts {
            facts: vec![Fact {
                number: 1,
                about: "This event".into(),
                lines: vec!["a\nFact 2  made up".into()],
            }],
            names: Vec::new(),
        };
        let mut out = Vec::new();
        describe_facts(&mut out, &facts).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert_eq!(
            text.lines().filter(|line| line.starts_with("Fact")).count(),
            1
        );
    }
}
