// SPDX-License-Identifier: AGPL-3.0-only
//! `chat`: ask the AI chat in your own words (EZ-15). It only reads.

use std::io::{self, BufRead, IsTerminal, Write};
use std::time::Duration;

use anyhow::{Result, bail};
use clap::Subcommand;
use rakitra_client::text::{date, localize, one_line, printable};
use rakitra_client::{
    Chat, ChatMessage, ChatPreviewRequest, ChatSummary, Client, ClientError, Facts,
};

use crate::advisor::describe_facts;
use crate::{Server, ask, print, run};

/// Between two questions whether there is an answer.
const PAUSE: Duration = Duration::from_secs(1);

#[derive(Debug, Subcommand)]
pub enum ChatCommand {
    /// Ask something. Without a text, you can ask one thing after the other
    Ask {
        /// E.g. "What did 203.0.113.9 try yesterday?"
        text: Option<String>,
        /// Go on with this conversation, see `chat list`
        #[arg(long = "in", value_name = "ID")]
        chat: Option<String>,
        /// Also show everything that the company received for this message
        #[arg(long, conflicts_with = "preview")]
        sent: bool,
        /// Only show what would be sent of the text. Sends nothing
        #[arg(long, requires = "text")]
        preview: bool,
        #[command(flatten)]
        server: Server,
    },
    /// Show your conversations. Nobody else can see them
    List {
        #[command(flatten)]
        server: Server,
    },
    /// Show one of your conversations
    Show {
        id: String,
        /// Also show everything that the company received
        #[arg(long)]
        sent: bool,
        #[command(flatten)]
        server: Server,
    },
    /// Delete one of your conversations from this server
    Delete {
        id: String,
        #[command(flatten)]
        server: Server,
    },
}

pub fn execute(command: &ChatCommand) -> Result<bool> {
    match command {
        ChatCommand::Ask {
            text: Some(text),
            chat,
            preview: true,
            server,
            ..
        } => show_preview(server, text, chat.as_deref()),
        ChatCommand::Ask {
            text: Some(text),
            chat,
            sent,
            server,
            ..
        } => {
            let found = run(server, async |client| {
                Ok(answer(&client, chat.as_deref(), text).await?)
            })?;
            print(server, &found, |out| {
                if let Some(last) = found.messages.last() {
                    describe(out, last)?;
                    if *sent {
                        describe_sent(out, &found, last)?;
                    }
                }
                writeln!(out, "\nGo on: rakitra-waf chat ask --in {} \"…\"", found.id)
            })?;
            Ok(is_done(&found))
        }
        ChatCommand::Ask {
            chat, sent, server, ..
        } => talk(server, chat.clone(), *sent),
        ChatCommand::List { server } => {
            let found = ask(server, async |client| client.chats().await)?;
            print(server, &found, |out| describe_list(out, &found))?;
            Ok(true)
        }
        ChatCommand::Show { id, sent, server } => {
            let found = ask(server, async |client| client.chat(id).await)?;
            print(server, &found, |out| {
                for message in &found.messages {
                    writeln!(out, "> {}", one_line(&message.text))?;
                    describe(out, message)?;
                    if *sent {
                        describe_sent(out, &found, message)?;
                    }
                    writeln!(out)?;
                }
                writeln!(out, "{}", ending(&found))
            })?;
            Ok(true)
        }
        ChatCommand::Delete { id, server } => {
            let done = ask(server, async |client| client.delete_chat(id).await)?;
            print(server, &done, |out| {
                writeln!(out, "{}", localize(&done.message))
            })?;
            Ok(true)
        }
    }
}

fn is_done(chat: &Chat) -> bool {
    chat.messages
        .last()
        .is_some_and(|message| message.state == "done")
}

fn show_preview(server: &Server, text: &str, chat: Option<&str>) -> Result<bool> {
    let request = ChatPreviewRequest {
        text: text.into(),
        chat: chat.map(Into::into),
    };
    let found = ask(server, async |client| client.preview_chat(&request).await)?;
    print(server, &found, |out| {
        writeln!(
            out,
            "Nothing was sent. The company would receive this, and what it looks at:"
        )?;
        writeln!(out, "    {}", one_line(&found.sent))?;
        let names = Facts {
            facts: Vec::new(),
            names: found.names.clone(),
        };
        describe_facts(out, &names)
    })?;
    Ok(true)
}

/// Tells how far it is on standard error, so that the output only has the answer.
fn tell(text: &str) {
    let mut err = io::stderr().lock();
    let _ = writeln!(err, "{}", printable(one_line(text).as_bytes()));
}

/// Sends a message, and waits for the answer. Ctrl+C stops it on the server too.
async fn answer(client: &Client<'_>, id: Option<&str>, text: &str) -> Result<Chat, ClientError> {
    let mut chat = client.say(id, text).await?;
    let mut told = 0;
    loop {
        let Some(last) = chat.messages.last().filter(|last| last.state == "thinking") else {
            return Ok(chat);
        };
        if told == 0 && last.looked.is_empty() {
            tell(&format!("{} is thinking… Ctrl+C stops it.", last.provider));
        }
        for looked in last.looked.iter().skip(told) {
            tell(&format!("Looks at: {looked}"));
        }
        told = last.looked.len().max(1);
        let id = chat.id.clone();
        let next = async {
            tokio::time::sleep(PAUSE).await;
            client.chat(&id).await
        };
        chat = tokio::select! {
            next = next => next,
            _ = tokio::signal::ctrl_c() => client.stop_chat(&id).await,
        }?;
    }
}

/// One question after the other, until there is an empty line.
fn talk(server: &Server, mut chat: Option<String>, sent: bool) -> Result<bool> {
    if server.json || !io::stdin().is_terminal() {
        bail!("give the text of your question, e.g. rakitra-waf chat ask \"What happened today?\"");
    }
    tell("It only reads, and cannot change anything. An empty line ends it.");
    loop {
        eprint!("> ");
        io::stderr().flush()?;
        let mut line = String::new();
        if io::stdin().lock().read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        let found = run(server, async |client| {
            Ok(answer(&client, chat.as_deref(), &line).await?)
        });
        // A question can be refused, and the next one not.
        match found {
            Ok(found) => {
                print(server, &found, |out| {
                    let Some(last) = found.messages.last() else {
                        return Ok(());
                    };
                    describe(out, last)?;
                    if sent {
                        describe_sent(out, &found, last)?;
                    }
                    writeln!(out)
                })?;
                chat = Some(found.id);
            }
            Err(error) => tell(&format!("✕ {error:#}")),
        }
    }
    if let Some(id) = chat {
        tell(&format!("Read it again: rakitra-waf chat show {id}"));
    }
    Ok(true)
}

fn describe_list(out: &mut dyn Write, found: &[ChatSummary]) -> io::Result<()> {
    if found.is_empty() {
        return writeln!(out, "You have no conversations.");
    }
    for chat in found {
        let title = match chat.state.as_str() {
            "locked" => "(uses something that you may no longer see)".into(),
            _ => one_line(&chat.title),
        };
        let count = chat.messages;
        writeln!(
            out,
            "{}  {}  {:<6}  {count:>2}  {title}",
            one_line(&chat.id),
            date(chat.last),
            one_line(&chat.state)
        )?;
    }
    Ok(())
}

/// ` (facts 1, 2)`
fn in_facts(numbers: &[u32]) -> String {
    let word = if numbers.len() == 1 { "fact" } else { "facts" };
    let numbers: Vec<_> = numbers.iter().map(ToString::to_string).collect();
    match numbers.is_empty() {
        true => String::new(),
        false => format!(" ({word} {})", numbers.join(", ")),
    }
}

fn describe(out: &mut dyn Write, message: &ChatMessage) -> io::Result<()> {
    match message.state.as_str() {
        "done" => {}
        "thinking" => return writeln!(out, "The answer is not there yet."),
        "stopped" => return writeln!(out, "Stopped. Nothing more is sent."),
        _ => {
            let why = message.error.as_deref().unwrap_or_default();
            return writeln!(out, "✕ There is no answer: {}", one_line(why));
        }
    }
    for part in &message.answer {
        let label = part.label().map(|label| format!("{label}: "));
        writeln!(
            out,
            "{}{}{}",
            label.unwrap_or_default(),
            localize(&one_line(&part.text)),
            in_facts(&part.facts)
        )?;
        if let Some(warning) = part.warning() {
            writeln!(out, "   ⚠ {}", one_line(&warning))?;
        }
    }
    let tested = if message.tested { "" } else { " (not tested)" };
    writeln!(
        out,
        "\nWritten by a language model. It can be wrong, and it changed nothing. {}, {}{tested}.",
        one_line(&message.provider),
        one_line(&message.model)
    )
}

fn describe_sent(out: &mut dyn Write, chat: &Chat, message: &ChatMessage) -> io::Result<()> {
    writeln!(
        out,
        "\n{} received this, and the earlier messages of the conversation. Sensitive data was \
         replaced first.",
        one_line(&message.provider)
    )?;
    writeln!(out, "    {}", one_line(&message.sent))?;
    let facts = Facts {
        facts: message.facts.clone(),
        names: chat.names.clone(),
    };
    describe_facts(out, &facts)
}

fn ending(chat: &Chat) -> String {
    match chat.state.as_str() {
        "open" => format!("You can go on until {}.", date(chat.ends)),
        "full" => "This conversation is full. Start a new one.".into(),
        _ => "This conversation has ended. Start a new one.".into(),
    }
}

#[cfg(test)]
mod tests {
    use rakitra_client::ChatPart;

    use super::*;

    fn part(kind: &str, facts: &[u32], unknown: &[&str]) -> ChatPart {
        ChatPart {
            kind: kind.into(),
            text: format!("About {kind}\u{1b}[31m"),
            facts: facts.into(),
            unknown: unknown.iter().map(|text| (*text).into()).collect(),
        }
    }

    fn text(message: &ChatMessage) -> String {
        let mut out = Vec::new();
        describe(&mut out, message).unwrap();
        printable(&out)
    }

    #[test]
    fn says_what_a_fact_shows_and_what_is_a_guess() {
        let message = ChatMessage {
            state: "done".into(),
            answer: vec![
                part("found", &[1, 3], &["48"]),
                part("guess", &[], &[]),
                part("general", &[], &[]),
                part("advice", &[2], &[]),
            ],
            provider: "DeepSeek".into(),
            model: "m-1".into(),
            ..ChatMessage::default()
        };
        let shown = text(&message);
        for part in [
            "About found",
            "(facts 1, 3)",
            "Not in these facts, so check it: 48",
            "Suggestion of the AI: About guess",
            "In general: About general",
            "What you could do: About advice",
            "it changed nothing. DeepSeek, m-1 (not tested).",
        ] {
            assert!(shown.contains(part), "{part} not in\n{shown}");
        }
        assert!(!shown.contains('\u{1b}'));
    }

    #[test]
    fn says_why_there_is_no_answer() {
        let failed = ChatMessage {
            state: "failed".into(),
            error: Some("the model refused".into()),
            ..ChatMessage::default()
        };
        assert!(text(&failed).contains("There is no answer: the model refused"));
        let stopped = ChatMessage {
            state: "stopped".into(),
            ..ChatMessage::default()
        };
        assert!(text(&stopped).starts_with("Stopped."));
    }

    #[test]
    fn a_locked_conversation_has_no_title() {
        let mut out = Vec::new();
        let locked = ChatSummary {
            id: "abc".into(),
            state: "locked".into(),
            ..ChatSummary::default()
        };
        describe_list(&mut out, &[locked]).unwrap();
        let shown = String::from_utf8(out).unwrap();
        assert!(shown.contains("may no longer see"), "{shown}");
    }
}
