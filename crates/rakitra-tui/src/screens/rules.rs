// SPDX-License-Identifier: AGPL-3.0-only
//! T07: the rules, and which of them could block (EZ-09).

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::{
    AppRemoval, Readiness, ReplayRequest, RuleChange, RuleDetail, RuleSummary, RuleTrial,
    RuleTrialRequest,
};
use rakitra_rules::{RuleAction, RuleConfig};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;
use serde_json::Value;

use super::app::AppView;
use super::packages::Packages;
use super::replay::Run;
use super::{MODES, category, read};
use crate::form::{Form, FormWindow};
use crate::review::{Review, Step};
use crate::theme::{Theme, Tone};
use crate::ui::{Cx, Keys, List, Reader, Screen, Slot, Text, clean, lines, number, pair, span};

/// Where a new rule starts.
const TEMPLATE: &str = "\
# Save and close the editor. The changes are shown for review before they are applied.
id: patch-001
name: Block access to the example path
mode: detect
action: score
score: 5
when:
  field: path
  starts_with: /example
";

fn parsed(text: &str) -> Result<RuleConfig, String> {
    RuleConfig::parse(text).map_err(|error| match error.line {
        Some(line) => format!("line {line}: {error}"),
        None => error.to_string(),
    })
}

fn json(rule: RuleConfig) -> Result<Value, String> {
    serde_json::to_value(rule).map_err(|error| error.to_string())
}

fn add(text: &str) -> Result<Review, String> {
    let rule = parsed(text)?;
    let id = rule.id.clone();
    let settings = json(rule)?;
    let title = format!("Add rule {id}");
    Ok(Review::new(title, id, async move |client, step: Step| {
        let change = RuleChange {
            settings: settings.clone(),
            dry_run: step.dry_run,
            accept_loosening: step.accept_loosening,
            ..RuleChange::default()
        };
        client.add_rule(&change).await
    }))
}

/// Without a revision, the rule is taken as it is at the moment.
fn set(id: &str, settings: Value, revision: String) -> Review {
    let id = id.to_owned();
    let title = format!("Edit rule {id}");
    Review::new(title, id.clone(), async move |client, step: Step| {
        let change = RuleChange {
            settings: settings.clone(),
            revision: Some(revision.clone()),
            note: String::new(),
            dry_run: step.dry_run,
            accept_loosening: step.accept_loosening,
        };
        client.set_rule(&id, &change).await
    })
}

fn set_mode(id: &str, mode: &str) -> Review {
    let (id, mode) = (id.to_owned(), mode.to_owned());
    let title = format!("{id}: {}", crate::theme::badge(&mode).0);
    Review::new(title, id.clone(), async move |client, step: Step| {
        let detail = client.rule(&id).await?;
        let mut settings = serde_json::to_value(&detail.settings).unwrap_or_default();
        settings["mode"] = mode.clone().into();
        let change = RuleChange {
            settings,
            revision: Some(detail.revision),
            note: String::new(),
            dry_run: step.dry_run,
            accept_loosening: step.accept_loosening,
        };
        client.set_rule(&id, &change).await
    })
}

fn mode_form(id: &str, mode: &str) -> FormWindow {
    let id = id.to_owned();
    let form = Form::default().choice("Mode", "", MODES, mode);
    FormWindow::new(format!("Mode {id}"), form, move |form, cx| {
        cx.push(set_mode(&id, form.get("Mode")));
        Ok(())
    })
}

fn removal(id: &str) -> Review {
    let id = id.to_owned();
    let title = format!("Delete rule {id}");
    Review::new(title, id.clone(), async move |client, step: Step| {
        let removal = AppRemoval {
            dry_run: step.dry_run,
            accept_loosening: step.accept_loosening,
        };
        client.remove_rule(&id, &removal).await
    })
    .risky()
}

#[derive(Default)]
pub struct Rules {
    rules: Slot<Vec<RuleSummary>>,
    list: List,
}

impl Screen for Rules {
    fn title(&self) -> String {
        "Rules".into()
    }

    fn keys(&self) -> Keys {
        vec![
            ("Enter", "open"),
            ("n", "new"),
            ("i", "import"),
            ("space", "on/off"),
            ("m", "mode"),
            ("d", "delete"),
            ("c", "CRS/patch"),
            ("/", "search"),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.rules.load(cx, async |client| client.rules().await);
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.rules.poll();
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        match key.code {
            KeyCode::Char('c') => {
                cx.push(Packages::default());
                return true;
            }
            KeyCode::Char('n') => {
                cx.edit(".yaml", TEMPLATE.into(), |text, cx| {
                    cx.push(add(text)?);
                    Ok(())
                });
                return true;
            }
            KeyCode::Char('i') => {
                let hint =
                    "YAML holding one rule, as in the rules section of the configuration file.";
                let form = Form::default().text("File", hint, "");
                cx.push(FormWindow::new("Import rule", form, |form, cx| {
                    cx.push(add(&read(&form.needs("File")?)?)?);
                    Ok(())
                }));
                return true;
            }
            _ => {}
        }
        let rules = self.rules.value.as_deref().unwrap_or_default();
        let Some(rule) = self.list.of(rules) else {
            return false;
        };
        let mode = rule.mode.to_string();
        match key.code {
            KeyCode::Enter => cx.push(RuleView::new(&rule.id)),
            KeyCode::Char(' ') => {
                cx.push(set_mode(
                    &rule.id,
                    if mode == "off" { "detect" } else { "off" },
                ));
            }
            KeyCode::Char('m') => cx.push(mode_form(&rule.id, &mode)),
            KeyCode::Char('d') => cx.push(removal(&rule.id)),
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        if let Some(line) = self.rules.missing(theme) {
            frame.render_widget(line, area);
            return;
        }
        let columns = [
            ("ID", Constraint::Fill(2)),
            ("NAME", Constraint::Fill(3)),
            ("ACTION", Constraint::Length(9)),
            ("MODE", Constraint::Length(12)),
            ("HITS 7D", Constraint::Length(9)),
        ];
        let rules = self.rules.value.iter().flatten();
        let rows = rules.map(|rule| {
            let action = match rule.action {
                RuleAction::Score => format!("score {}", rule.score),
                RuleAction::Block => "block".into(),
                RuleAction::Allow => "allow".into(),
            };
            let mode = if rule.ended {
                theme.badge("expired")
            } else {
                theme.badge(&rule.mode.to_string())
            };
            vec![
                span(rule.id.clone()),
                span(rule.name.clone()),
                span(action),
                mode,
                span(format!("{:>9}", rule.hits.map_or("?".into(), number))),
            ]
        });
        let empty = "No rules yet. Press n to create the first one.";
        self.list
            .draw(frame, area, theme, &columns, rows.collect(), empty);
    }
}

/// One rule, as it is in the configuration.
pub struct RuleView {
    id: String,
    detail: Slot<RuleDetail>,
    text: Text,
}

impl RuleView {
    pub fn new(id: &str) -> Self {
        Self {
            id: id.into(),
            detail: Slot::default(),
            text: Text::default(),
        }
    }

    fn trial_form(&self, settings: Value) -> FormWindow {
        let form = Form::default()
            .text("Method", "", "GET")
            .text("Path", "Path and query, e.g. /search?q=a", "/")
            .text("Header", "One \"Name: value\".", "")
            .text("Body", "", "")
            .text("Client IP", "", "");
        let title = format!("Test {}", self.id);
        FormWindow::new(title, form, move |form, cx| {
            let header = form.some("Header").map(|text| match text.split_once(':') {
                Some((name, value)) => Ok((name.trim().to_owned(), value.trim().to_owned())),
                None => Err("header: write it as \"Name: value\""),
            });
            let request = RuleTrialRequest {
                settings: settings.clone(),
                method: form.get("Method").into(),
                target: form.get("Path").into(),
                headers: header.transpose()?.into_iter().collect(),
                body: form.get("Body").into(),
                client: form.some("Client IP"),
            };
            cx.push(Trial {
                request,
                answer: Slot::default(),
            });
            Ok(())
        })
        .about("This request is not sent anywhere.")
    }
}

impl Screen for RuleView {
    fn title(&self) -> String {
        format!("Rule {}", self.id)
    }

    fn keys(&self) -> Keys {
        vec![
            ("e", "edit in $EDITOR"),
            ("m", "mode"),
            ("t", "test"),
            ("r", "replay"),
            ("d", "delete"),
            ("Esc", "back"),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        let id = self.id.clone();
        self.detail
            .load(cx, async move |client| client.rule(&id).await);
    }

    fn poll(&mut self, cx: &mut Cx) {
        if self.detail.poll()
            && let Some(detail) = &self.detail.value
        {
            let theme = cx.theme;
            let rule = &detail.settings;
            let looks_for = match &rule.detector {
                Some(detector) => {
                    let name = serde_json::to_value(detector).unwrap_or_default();
                    category(name.as_str().unwrap_or_default()).to_owned()
                }
                None => "custom conditions".into(),
            };
            let mut text = vec![
                pair(theme, "Name", rule.name.clone()),
                pair(theme, "Mode", theme.badge(&rule.mode.to_string())),
                pair(theme, "Looks for", looks_for),
                Line::default(),
            ];
            text.extend(lines(&detail.yaml));
            self.text = Text::new(text);
        }
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        let Some(detail) = &self.detail.value else {
            return false;
        };
        let settings = || serde_json::to_value(&detail.settings).unwrap_or_default();
        match key.code {
            KeyCode::Char('e') => {
                let (id, revision) = (self.id.clone(), detail.revision.clone());
                cx.edit(".yaml", detail.yaml.clone(), move |text, cx| {
                    let rule = parsed(text)?;
                    if rule.id != id {
                        return Err(format!(
                            "the id cannot be changed from {id} to {}. Create a new rule",
                            rule.id
                        ));
                    }
                    cx.push(set(&id, json(rule)?, revision.clone()));
                    Ok(())
                });
            }
            KeyCode::Char('m') => {
                cx.push(mode_form(&self.id, &detail.settings.mode.to_string()));
            }
            KeyCode::Char('t') => cx.push(self.trial_form(settings())),
            KeyCode::Char('r') => {
                let mut rule = settings();
                rule["mode"] = "block".into();
                let request = ReplayRequest {
                    rule: Some(rule),
                    since_hours: Some(24 * 7),
                    ..ReplayRequest::default()
                };
                cx.push(Run::new(format!("If {} blocked", self.id), request, None));
            }
            KeyCode::Char('d') => cx.push(removal(&self.id).then(Cx::close)),
            _ => return self.text.key(key),
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        match self.detail.missing(theme) {
            Some(line) => frame.render_widget(line, area),
            None => self.text.draw(frame, area, theme),
        }
    }
}

/// One made up request.
struct Trial {
    request: RuleTrialRequest,
    answer: Slot<RuleTrial>,
}

impl Screen for Trial {
    fn title(&self) -> String {
        "Test result".into()
    }

    fn keys(&self) -> Keys {
        vec![("Esc", "edit request")]
    }

    fn overlay(&self) -> bool {
        true
    }

    fn load(&mut self, cx: &mut Cx) {
        let request = self.request.clone();
        self.answer
            .load(cx, async move |client| client.try_rule(&request).await);
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.answer.poll();
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if key.code == KeyCode::Enter {
            cx.close();
        }
        key.code == KeyCode::Enter
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let mut lines: Vec<Line> = self.answer.missing(theme).into_iter().collect();
        if let Some(trial) = &self.answer.value {
            lines.push(
                match (&trial.location, trial.matched) {
                    (Some(place), _) => {
                        theme.span(format!("✓ Matches in {}", clean(place)), Tone::Good)
                    }
                    (None, true) => theme.span("✓ Matches", Tone::Good),
                    (None, false) => theme.span("✕ No match", Tone::Attention),
                }
                .into(),
            );
            for item in &trial.comparisons {
                let holds = if item.holds { "✓" } else { "✕" };
                lines.push(format!("  {holds} condition {}", clean(&item.place)).into());
            }
        }
        Reader::new(self.title(), lines)
            .window()
            .draw(frame, area, theme);
    }
}

/// Rules that only record, and whether they could block.
#[derive(Default)]
pub struct Ready {
    rules: Slot<Vec<Readiness>>,
    list: List,
}

impl Screen for Ready {
    fn title(&self) -> String {
        "Readiness".into()
    }

    fn keys(&self) -> Keys {
        vec![
            ("Enter", "open rule"),
            ("a", "open application"),
            ("b", "start blocking"),
            ("/", "search"),
        ]
    }

    fn load(&mut self, cx: &mut Cx) {
        self.rules.load(cx, async |client| client.readiness().await);
    }

    fn poll(&mut self, _cx: &mut Cx) {
        self.rules.poll();
    }

    fn typing(&self) -> bool {
        self.list.typing()
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        if self.list.key(key) {
            return true;
        }
        let rules = self.rules.value.as_deref().unwrap_or_default();
        let Some(item) = self.list.of(rules) else {
            return false;
        };
        match key.code {
            KeyCode::Enter => cx.push(RuleView::new(&item.rule)),
            KeyCode::Char('a') => cx.push(AppView::new(&item.app)),
            KeyCode::Char('b') => cx.push(set_mode(&item.rule, "block")),
            _ => return false,
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        if let Some(line) = self.rules.missing(theme) {
            frame.render_widget(line, area);
            return;
        }
        let [table, why] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(3)]).areas(area);
        let columns = [
            ("APPLICATION", Constraint::Fill(1)),
            ("RULE", Constraint::Fill(1)),
            ("SUGGESTION", Constraint::Length(19)),
            ("REQUEST", Constraint::Length(9)),
            ("EVENT", Constraint::Length(7)),
        ];
        let rules = self.rules.value.as_deref().unwrap_or_default();
        let rows = rules.iter().map(|item| {
            vec![
                span(item.app.clone()),
                span(item.rule.clone()),
                theme.badge(&item.state),
                span(format!("{:>9}", number(item.requests))),
                span(format!("{:>7}", number(item.events))),
            ]
        });
        let empty = "No rules are in record-only mode.";
        self.list
            .draw(frame, table, theme, &columns, rows.collect(), empty);
        if let Some(item) = self.list.of(rules) {
            let line = theme.span(clean(&item.why), Tone::Muted);
            Text::new(vec![Line::default(), line.into()]).draw(frame, why, theme);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_template_is_a_rule() {
        assert_eq!(parsed(TEMPLATE).unwrap().id, "patch-001");
        let problem = parsed("id: a\nname: b\nmod: x\n").unwrap_err();
        assert!(problem.starts_with("line 3: "), "{problem}");
    }
}
