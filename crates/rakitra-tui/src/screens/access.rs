// SPDX-License-Identifier: AGPL-3.0-only
//! T07: who is refused or allowed, by address, country and network.

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::text::{date, hours, own_address};
use rakitra_client::{AccessChange, AccessEntry, AccessOverview, AccessRemoval};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};

use super::{app_options, moment, read};
use crate::form::{Form, FormWindow};
use crate::review::{Review, Step};
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, List, Screen, Slot, Text, clean, number, span};

const KINDS: [(&str, &str); 3] = [
    ("ip", "IP addresses"),
    ("country", "Countries"),
    ("asn", "Networks (ASN)"),
];
const LISTS: [(&str, &str); 3] = [
    ("deny", "Block"),
    ("allow", "Always let in"),
    ("only", "Let in only these countries"),
];

#[derive(Default)]
pub struct Access {
    access: Slot<AccessOverview>,
    apps: Slot<Vec<String>>,
    list: List,
}

/// Asks what to add, and shows what it does to recorded requests first.
pub fn add_form(apps: &[String], app: Option<&str>, value: &str, reason: &str) -> FormWindow {
    let form = Form::default()
        .choice("What", "", KINDS, "ip")
        .text(
            "Which",
            "E.g. 203.0.113.9, 198.51.100.0/24, ID for Indonesia, or AS64500. Separate with commas.",
            value,
        )
        .choice(
            "What to do",
            "\"Always let in\" wins over \"Block\". The rules still look for attacks.",
            LISTS,
            "deny",
        )
        .choice(
            "For",
            "",
            app_options(apps, "All applications"),
            app.unwrap_or(""),
        )
        .text("Ends after", "E.g. 24h or 7d. Empty means never.", "")
        .text("Reason", "Your team sees it later. Optional.", reason)
        .text(
            "CSV file",
            "For many at once: one per line, and optionally a reason in the second column.",
            "",
        );
    FormWindow::new("Add to the lists", form, |form, cx| {
        let csv = form.some("CSV file").map(|path| read(&path)).transpose()?;
        let values = form.list("Which");
        if values.is_empty() && csv.is_none() {
            return Err("fill in Which, or a CSV file".into());
        }
        cx.push(add(AccessChange {
            app: form.some("For"),
            kind: form.get("What").into(),
            list: form.get("What to do").into(),
            values,
            csv,
            reason: form.get("Reason").into(),
            expires_hours: form
                .some("Ends after")
                .map(|text| hours(&text))
                .transpose()?,
            own_address: own_address(),
            dry_run: true,
        }));
        Ok(())
    })
}

pub fn add(change: AccessChange) -> Review {
    Review::new(
        "Add to the lists",
        "add",
        async move |client, step: Step| {
            let change = AccessChange {
                dry_run: step.dry_run,
                ..change.clone()
            };
            client.add_access(&change).await
        },
    )
}

pub fn remove(entry: &AccessEntry) -> Review {
    let id = entry.id.unwrap_or(0);
    Review::new(
        "Remove from the lists",
        &*entry.value,
        async move |client, step: Step| {
            let removal = AccessRemoval {
                ids: vec![id],
                own_address: own_address(),
                dry_run: step.dry_run,
            };
            client.remove_access(&removal).await
        },
    )
}

pub fn entry_cells(theme: Theme, entry: &AccessEntry) -> Vec<Span<'static>> {
    let prefix = if entry.kind == "asn" { "AS" } else { "" };
    let end = match (entry.created, entry.expires) {
        (None, _) => "settings".into(),
        (_, None) => "never".into(),
        (_, Some(time)) => moment(time),
    };
    vec![
        theme.badge(&entry.list),
        span(format!("{prefix}{}", entry.value)),
        span(entry.app.clone().unwrap_or_else(|| "all".into())),
        span(end),
        span(format!("{:>8}", entry.used.map_or("-".into(), number))),
    ]
}

impl Access {
    fn install(cx: &mut Cx) {
        let kinds = [("country", "Countries"), ("asn", "Networks (ASN)")];
        let form = Form::default()
            .choice("It knows", "", kinds, "country")
            .text(
                "File",
                "A database in the MMDB format on this computer, e.g. from MaxMind or DB-IP.",
                "",
            );
        cx.push(FormWindow::new(
            "Install a location database",
            form,
            |form, cx| {
                let (kind, path) = (form.get("It knows").to_owned(), form.needs("File")?);
                let bytes =
                    std::fs::read(&path).map_err(|error| format!("cannot read {path}: {error}"))?;
                let about = format!(
                    "{path}, {} bytes, copied and used immediately in place of the old one.",
                    number(bytes.len() as u64)
                );
                cx.push(Review::act(
                    "Install database",
                    "",
                    about,
                    async move |client| client.install_database(&kind, bytes.clone()).await,
                ));
                Ok(())
            },
        ));
    }
}

impl Screen for Access {
    fn title(&self) -> String {
        "IPs and countries".into()
    }

    fn about(&self) -> &'static str {
        "Who may open your applications, whatever they send. A change works right away."
    }

    fn keys(&self) -> Keys {
        vec![
            ("n", "add"),
            ("d", "remove"),
            ("g", "location database"),
            ("/", "search"),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.access.load(cx, async |client| client.access().await);
        self.apps.load(cx, async |client| {
            let apps = client.apps().await?;
            Ok(apps.into_iter().map(|app| app.name).collect())
        });
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.access.poll();
        self.apps.poll();
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        let entries = self.access.value.as_ref().map(|access| &*access.entries);
        match (key.code, self.list.of(entries.unwrap_or_default())) {
            (KeyCode::Char('n'), _) => {
                let apps = self.apps.value.as_deref().unwrap_or_default();
                cx.push(add_form(apps, None, "", ""));
            }
            (KeyCode::Char('g'), _) => Self::install(cx),
            (KeyCode::Char('d'), Some(entry)) if entry.id.is_some() => cx.push(remove(entry)),
            (KeyCode::Char('d'), Some(_)) => {
                let text =
                    "This one is part of the settings. Change it under Settings, Configuration.";
                cx.say(Tone::Attention, text);
            }
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let Some(access) = &self.access.value else {
            let line = self.access.missing(theme).unwrap_or_default();
            frame.render_widget(line, area);
            return;
        };
        let [table, below] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(4)]).areas(area);
        let columns = [
            ("WHAT HAPPENS", Constraint::Length(20)),
            ("WHO", Constraint::Fill(2)),
            ("FOR", Constraint::Fill(1)),
            ("ENDS UTC", Constraint::Length(11)),
            ("USED", Constraint::Length(8)),
        ];
        let rows = access.entries.iter().map(|entry| entry_cells(theme, entry));
        let empty =
            "Everyone may come in. Press n to block an IP or a country, or to let in only some.";
        self.list
            .draw(frame, table, theme, &columns, rows.collect(), empty);
        let mut lines = Vec::new();
        if let Some(entry) = self.list.of(&access.entries) {
            let text = match entry.created {
                Some(time) => {
                    let (owner, reason) = (&entry.owner, &entry.reason);
                    format!("By {owner} on {}. {reason}", date(time))
                }
                None => "Written in the settings of the application.".into(),
            };
            lines.push(Line::from(theme.span(clean(&text), Tone::Muted)));
        }
        let databases = access.databases.iter().map(|found| {
            let text = format!(
                "Location database for {}: {}, from {}",
                match &*found.kind {
                    "asn" => "networks",
                    _ => "countries",
                },
                found.name,
                date(found.built)
            );
            Line::from(theme.span(clean(&text), Tone::Muted))
        });
        lines.extend(databases);
        if access.databases.is_empty() {
            let text = "Countries and networks need a location database. Press g to install one.";
            lines.push(theme.span(text, Tone::Note).into());
        }
        Text::new(lines).draw(frame, below, theme);
    }
}
