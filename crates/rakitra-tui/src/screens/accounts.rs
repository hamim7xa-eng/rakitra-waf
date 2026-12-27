// SPDX-License-Identifier: AGPL-3.0-only
//! T10: people who use the panel, and tokens for programs (SC-01, SC-03, SC-07).

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::text::hours;
use rakitra_client::{ApiToken, NewInvitation, NewToken, RoleChange, User};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};

use super::moment;
use crate::form::{Form, FormWindow};
use crate::review::Review;
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, List, Screen, Slot, Text, clean, span};

const ROLES: [(&str, &str); 3] = [
    ("viewer", "Viewer: read only"),
    ("operator", "Operator: manages events and exceptions"),
    ("admin", "Admin: everything, including users"),
];
const SCOPES: &str = "apps:read apps:mode rules:read access:read access:write events:read \
                      events:write exceptions:read exceptions:write replay config:read \
                      config:write doctor:read audit:read";

#[derive(Default)]
pub struct Users {
    users: Slot<Vec<User>>,
    list: List,
}

fn invite() -> FormWindow {
    let form = Form::default()
        .text(
            "Email",
            "The person chooses their own password and MFA.",
            "",
        )
        .choice("Role", "", ROLES, "viewer");
    FormWindow::new("Invite user", form, |form, cx| {
        let email = form.needs("Email")?;
        let role = form.get("Role").to_owned();
        let about = format!("Creates an invitation token for {email} as {role}.");
        let new = NewInvitation {
            email: Some(email),
            name: None,
            role,
        };
        cx.push(Review::act("Invite user", "", about, async move |client| {
            client.invite(&new).await
        }));
        Ok(())
    })
}

impl Screen for Users {
    fn title(&self) -> String {
        "Users and roles".into()
    }

    fn keys(&self) -> Keys {
        vec![
            ("n", "invite"),
            ("m", "role"),
            ("r", "reset"),
            ("d", "disable/enable"),
            ("/", "search"),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.users.load(cx, async |client| client.users().await);
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.users.poll();
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        let Some(users) = &self.users.value else {
            return false;
        };
        if key.code == KeyCode::Char('n') {
            if users.is_empty() {
                let text = "Create the first admin with `rakitra-waf init` in this terminal first.";
                cx.say(Tone::Attention, text);
            } else {
                cx.push(invite());
            }
            return true;
        }
        let Some(user) = self.list.of(users) else {
            return false;
        };
        let (id, email) = (user.id, user.email.clone());
        match key.code {
            KeyCode::Char('m') => {
                let form = Form::default().choice("Role", "", ROLES, &user.role);
                let title = format!("Role of {email}");
                cx.push(FormWindow::new(title, form, move |form, cx| {
                    let role = RoleChange {
                        role: form.get("Role").into(),
                    };
                    let about = format!("{email} becomes {}. Takes effect immediately.", role.role);
                    cx.push(Review::act(
                        "Change role",
                        &*email,
                        about,
                        async move |client| client.set_role(id, &role).await,
                    ));
                    Ok(())
                }));
            }
            KeyCode::Char('r') => {
                let about = "The password, MFA, and all sessions stop working immediately. You \
                             get a token to give to this person.";
                let review = Review::act(
                    format!("Reset {email}"),
                    email,
                    about,
                    async move |client| client.reset_user(id).await,
                );
                cx.push(review.risky());
            }
            KeyCode::Char('d') if user.state == "disabled" => {
                let about = "They can sign in again with their old password and MFA.";
                cx.push(Review::act(
                    format!("Enable {email}"),
                    "",
                    about,
                    async move |client| client.set_disabled(id, false).await,
                ));
            }
            KeyCode::Char('d') => {
                let about = "All their sessions end, and they cannot sign in until the account is \
                             again.";
                let title = format!("Disable {email}");
                let review = Review::act(title, email, about, async move |client| {
                    client.set_disabled(id, true).await
                });
                cx.push(review.risky());
            }
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        if let Some(line) = self.users.missing(theme) {
            frame.render_widget(line, area);
            return;
        }
        let columns = [
            ("EMAIL", Constraint::Fill(3)),
            ("NAME", Constraint::Fill(2)),
            ("ROLE", Constraint::Length(8)),
            ("STATUS", Constraint::Length(12)),
            ("LOGIN UTC", Constraint::Length(12)),
            ("SESS", Constraint::Length(4)),
        ];
        let rows = self.users.value.iter().flatten().map(|user| {
            vec![
                span(user.email.clone()),
                span(user.name.clone()),
                span(user.role.clone()),
                theme.badge(&user.state),
                span(user.last_login.map_or("never".into(), moment)),
                span(format!("{:>4}", user.sessions)),
            ]
        });
        let empty = "No accounts yet. Create the first one with `rakitra-waf init`.";
        self.list
            .draw(frame, area, theme, &columns, rows.collect(), empty);
    }
}

#[derive(Default)]
pub struct Tokens {
    tokens: Slot<Vec<ApiToken>>,
    /// Also those that ended.
    all: bool,
    list: List,
}

impl Tokens {
    fn shown(&self) -> Vec<&ApiToken> {
        let all = self.tokens.value.iter().flatten();
        all.filter(|token| self.all || token.state == "active")
            .collect()
    }
}

fn new_token() -> FormWindow {
    let form = Form::default()
        .text("Name", "What this token is for.", "")
        .text("Permissions", SCOPES, "events:read")
        .text("Application", "Separate with commas. Empty means all.", "")
        .text("Expires", "E.g. 90d.", "90d");
    FormWindow::new("New token", form, |form, cx| {
        let new = NewToken {
            name: form.needs("Name")?,
            scopes: form.list("Permissions"),
            apps: form.list("Application"),
            expires_days: hours(form.get("Expires"))?.div_ceil(24),
        };
        let apps = if new.apps.is_empty() {
            "all applications".into()
        } else {
            new.apps.join(", ")
        };
        let about = format!(
            "{}: {} for {apps}, {} days.",
            clean(&new.name),
            new.scopes.join(", "),
            new.expires_days
        );
        cx.push(Review::act(
            "Create token",
            "",
            about,
            async move |client| client.add_token(&new).await,
        ));
        Ok(())
    })
}

impl Screen for Tokens {
    fn title(&self) -> String {
        "API tokens".into()
    }

    fn keys(&self) -> Keys {
        vec![
            ("n", "new"),
            ("d", "revoke"),
            ("h", if self.all { "active only" } else { "all" }),
            ("/", "search"),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.tokens.load(cx, async |client| client.tokens().await);
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.tokens.poll();
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        match key.code {
            KeyCode::Char('n') => cx.push(new_token()),
            KeyCode::Char('h') => self.all = !self.all,
            KeyCode::Char('d') => {
                let shown = self.shown();
                let Some(token) = self.list.of(&shown).filter(|token| token.state == "active")
                else {
                    return false;
                };
                let (id, name) = (token.id, token.name.clone());
                let about = "Programs using it are refused immediately.";
                let title = format!("Revoke token {name}");
                let review = Review::act(title, name.trim(), about, async move |client| {
                    client.revoke_token(id).await
                });
                cx.push(review.risky());
            }
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        if let Some(line) = self.tokens.missing(theme) {
            frame.render_widget(line, area);
            return;
        }
        let [table, below] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(4)]).areas(area);
        let columns = [
            ("NAME", Constraint::Fill(2)),
            ("STATUS", Constraint::Length(10)),
            ("APPLICATION", Constraint::Fill(1)),
            ("UNTIL UTC", Constraint::Length(11)),
            ("USED UTC", Constraint::Length(12)),
        ];
        let shown = self.shown();
        let rows = shown.iter().map(|token| {
            let apps = if token.apps.is_empty() {
                "all".into()
            } else {
                token.apps.join(", ")
            };
            vec![
                span(token.name.clone()),
                theme.badge(&token.state),
                span(apps),
                span(moment(token.expires)),
                span(token.last_used.map_or("never".into(), moment)),
            ]
        });
        let rows = rows.collect();
        let about = self.list.of(&shown).map(|token| {
            format!(
                "Created by {}. Permissions: {}",
                token.creator,
                token.scopes.join(", ")
            )
        });
        self.list
            .draw(frame, table, theme, &columns, rows, "No tokens.");
        if let Some(about) = about {
            let line = theme.span(clean(&about), Tone::Muted);
            Text::new(vec![line.into()]).draw(frame, below, theme);
        }
    }
}
