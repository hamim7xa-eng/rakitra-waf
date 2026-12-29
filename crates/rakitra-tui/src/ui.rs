// SPDX-License-Identifier: AGPL-3.0-only
//! What the screens are made of.

use std::rc::Rc;

use crossterm::event::{KeyCode, KeyEvent};
use rakitra_client::text::{localize, milliseconds, one_line, printable};
use rakitra_client::{Client, ClientError, Target};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Row, Table, TableState};
use tokio::sync::{Notify, oneshot};
use tokio::task::AbortHandle;

use crate::form::Input;
use crate::screens::Place;
use crate::theme::{Theme, Tone};
use crate::words::Titles;

pub type Keys = Vec<(&'static str, &'static str)>;

pub trait Screen {
    fn title(&self) -> String;
    /// What the screen is for, in a sentence or two under its title.
    fn about(&self) -> &'static str {
        ""
    }
    /// The keys of this screen and what they do.
    fn keys(&self) -> Keys;
    /// Whether it is a window over the screen below.
    fn overlay(&self) -> bool {
        false
    }
    /// Whether letters are text at the moment.
    fn typing(&self) -> bool {
        false
    }
    /// Whether it asks who the person is.
    fn is_login(&self) -> bool {
        false
    }
    /// Asks the server for what it shows. Also after something changed.
    fn load(&mut self, _cx: &mut Cx) {}
    /// Every second.
    fn tick(&mut self, _cx: &mut Cx) {}
    /// When an answer may have arrived.
    fn poll(&mut self, _cx: &mut Cx) {}
    /// Whether it did something with the key. Otherwise it may have a meaning everywhere.
    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool;
    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme);
}

/// Gets the new text. Explains what is wrong with it, so that the person can continue editing.
pub type Accept = Rc<dyn Fn(&str, &mut Cx) -> Result<(), String>>;

/// Something the program does after a screen handled a key.
pub enum Effect {
    Push(Box<dyn Screen>),
    /// Back to the screen below.
    Close,
    /// Closes the windows, and loads the screens again.
    Done,
    Go(Place),
    Edit {
        /// Ending of the file name, so that editors know the language.
        suffix: &'static str,
        text: String,
        accept: Accept,
    },
    Copy(String),
    Connect(Target),
    /// The same server, with a new session.
    LoggedIn(Target),
    Quit,
}

/// What a screen can use.
pub struct Cx {
    pub theme: Theme,
    pub target: Rc<Target>,
    pub wake: Rc<Notify>,
    pub effects: Vec<Effect>,
    pub message: Option<(Tone, String)>,
    /// What the rules are called.
    pub titles: Titles,
}

impl Cx {
    pub fn new(target: Target, theme: Theme) -> Self {
        Self {
            theme,
            target: Rc::new(target),
            wake: Rc::default(),
            effects: Vec::new(),
            message: None,
            titles: Titles::default(),
        }
    }

    /// Without a server.
    #[cfg(test)]
    pub fn nowhere() -> Self {
        let target = Target::Local("/does/not/exist.sock".into());
        Self::new(target, Theme::without_colors())
    }

    /// Types into the screen that was opened last.
    #[cfg(test)]
    pub fn type_in(&mut self, codes: &[KeyCode]) {
        let Some(Effect::Push(mut screen)) = self.effects.pop() else {
            panic!("nothing was opened");
        };
        for code in codes {
            screen.key((*code).into(), self);
        }
    }

    pub fn push(&mut self, screen: impl Screen + 'static) {
        self.effects.push(Effect::Push(Box::new(screen)));
    }

    pub fn close(&mut self) {
        self.effects.push(Effect::Close);
    }

    pub fn say(&mut self, tone: Tone, text: impl Into<String>) {
        self.message = Some((tone, localize(&text.into())));
    }

    pub fn edit(
        &mut self,
        suffix: &'static str,
        text: String,
        accept: impl Fn(&str, &mut Self) -> Result<(), String> + 'static,
    ) {
        self.effects.push(Effect::Edit {
            suffix,
            text,
            accept: Rc::new(accept),
        });
    }
}

/// An answer of the server that may still be on its way. What was there before stays until then.
pub struct Slot<T> {
    running: Option<(oneshot::Receiver<Result<T, ClientError>>, AbortHandle)>,
    pub value: Option<T>,
    pub error: Option<String>,
}

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self {
            running: None,
            value: None,
            error: None,
        }
    }
}

impl<T> Drop for Slot<T> {
    fn drop(&mut self) {
        if let Some((_, task)) = &self.running {
            task.abort();
        }
    }
}

impl<T: 'static> Slot<T> {
    pub fn load(
        &mut self,
        cx: &Cx,
        ask: impl AsyncFnOnce(Client<'_>) -> Result<T, ClientError> + 'static,
    ) {
        let (send, receive) = oneshot::channel();
        let (target, wake) = (Rc::clone(&cx.target), Rc::clone(&cx.wake));
        let task = tokio::task::spawn_local(async move {
            let answer = ask(Client::new(&target, "tui")).await;
            if send.send(answer).is_ok() {
                wake.notify_one();
            }
        });
        if let Some((_, old)) = self.running.replace((receive, task.abort_handle())) {
            old.abort();
        }
    }

    /// Whether an answer arrived.
    pub fn poll(&mut self) -> bool {
        let Some((receive, _)) = &mut self.running else {
            return false;
        };
        match receive.try_recv() {
            Err(oneshot::error::TryRecvError::Empty) => return false,
            Err(oneshot::error::TryRecvError::Closed) => {
                self.error = Some("the request stopped".into());
            }
            Ok(Ok(value)) => {
                self.value = Some(value);
                self.error = None;
            }
            Ok(Err(error)) => self.error = Some(explain(&error)),
        }
        self.running = None;
        true
    }

    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// Shows why there is nothing to show yet. `None` when there is something.
    pub fn missing(&self, theme: Theme) -> Option<Line<'static>> {
        if self.value.is_some() {
            return None;
        }
        Some(match &self.error {
            Some(error) => theme.span(format!("✕ {}", clean(error)), Tone::Bad).into(),
            None => theme.span("Loading…", Tone::Muted).into(),
        })
    }
}

/// With its cause, such as a missing right to use the socket.
pub fn explain(error: &ClientError) -> String {
    let cause = std::error::Error::source(error).map(|cause| format!(": {cause}"));
    let text = error.to_string();
    if let ClientError::Untrusted { server, .. } = error {
        return format!("{text}. Quit first, then run rakitra-waf login {server}");
    }
    match cause {
        Some(cause) if !text.contains(cause.trim_start_matches(": ")) => text + &cause,
        _ => text,
    }
}

/// Visitors choose some of the text. It stays in one line and cannot control the terminal.
pub fn clean(text: &str) -> String {
    printable(one_line(text).as_bytes())
}

/// Text of several lines, without control characters.
pub fn lines(text: &str) -> Vec<Line<'static>> {
    printable(text.as_bytes())
        .lines()
        .map(|line| Line::from(line.replace('\t', "    ")))
        .collect()
}

/// `1,234,567`
pub fn number(value: u64) -> String {
    let digits = value.to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

/// `0.96 ms`
pub fn time(value: f64) -> String {
    milliseconds(value)
}

/// `12.5`
pub fn rate(value: f64) -> String {
    format!("{value:.1}")
}

/// Splits long lines instead of cutting them, between words where that is possible.
pub fn wrap(lines: &[Line<'static>], width: u16) -> Vec<Line<'static>> {
    let width = usize::from(width.max(1));
    let mut all = Vec::new();
    for line in lines {
        let spans = line.spans.iter();
        let letters: Vec<(char, Style)> = spans
            .flat_map(|span| span.content.chars().map(|c| (c, span.style)))
            .collect();
        let mut start = 0;
        while start < letters.len() || start == 0 {
            let mut used = 0;
            let fitting = letters[start..].iter().take_while(|(c, _)| {
                used += Span::raw(c.to_string()).width();
                used <= width
            });
            let mut end = (start + fitting.count().max(1)).min(letters.len());
            if end < letters.len() {
                // Not after the space of an indentation, and not far from the edge.
                let space = letters[start..end].iter().rposition(|(c, _)| *c == ' ');
                if let Some(space) = space.filter(|space| *space > width / 2) {
                    end = start + space + 1;
                }
            }
            let mut part: Vec<Span<'static>> = Vec::new();
            for (c, style) in &letters[start..end] {
                match part.last_mut() {
                    Some(last) if last.style == *style => last.content.to_mut().push(*c),
                    _ => part.push(Span::styled(c.to_string(), *style)),
                }
            }
            all.push(Line::from(part).style(line.style));
            start = end.max(1);
        }
    }
    all
}

/// Text that can be longer than the screen.
#[derive(Default)]
pub struct Text {
    pub lines: Vec<Line<'static>>,
    top: usize,
    most: usize,
    page: usize,
}

impl Text {
    pub fn new(lines: Vec<Line<'static>>) -> Self {
        Self {
            lines,
            ..Self::default()
        }
    }

    /// Other lines, at the same place.
    pub fn replace(&mut self, lines: Vec<Line<'static>>) {
        self.lines = lines;
    }

    pub fn key(&mut self, key: KeyEvent) -> bool {
        self.top = match key.code {
            KeyCode::Up | KeyCode::Char('k') => self.top.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => self.top + 1,
            KeyCode::PageUp => self.top.saturating_sub(self.page),
            KeyCode::PageDown | KeyCode::Char(' ') => self.top + self.page,
            KeyCode::Home => 0,
            KeyCode::End => self.most,
            _ => return false,
        }
        .min(self.most);
        true
    }

    pub fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let mut all = wrap(&self.lines, area.width);
        let mut height = usize::from(area.height);
        if all.len() > height {
            height = height.saturating_sub(1);
        }
        self.page = height.max(1);
        self.most = all.len().saturating_sub(height);
        self.top = self.top.min(self.most);
        if self.most > 0 {
            let last = (self.top + height).min(all.len());
            let text = format!("line {last} of {}, [↑↓] scroll", all.len());
            all = all.split_off(self.top);
            all.truncate(height);
            all.push(theme.span(text, Tone::Muted).into());
        }
        for (line, row) in all.iter().zip(area.rows()) {
            frame.render_widget(line, row);
        }
    }
}

/// A column: its title and width.
pub type Column = (&'static str, Constraint);

/// Rows to choose from, with a search.
#[derive(Default)]
pub struct List {
    state: TableState,
    /// The rows that fit the search, by their number without it.
    shown: Vec<usize>,
    page: usize,
    search: Input,
    searching: bool,
    /// Keys do not belong to it, so no row is marked.
    quiet: bool,
}

impl List {
    pub fn quiet() -> Self {
        Self {
            quiet: true,
            ..Self::default()
        }
    }

    /// The chosen row, counted without the search.
    pub fn selected(&self) -> Option<usize> {
        self.shown.get(self.state.selected()?).copied()
    }

    /// The chosen item.
    pub fn of<'a, T>(&self, items: &'a [T]) -> Option<&'a T> {
        items.get(self.selected()?)
    }

    /// Stays on the same item when others were put before it, except at the start.
    pub fn moved(&mut self, by: usize) {
        if let Some(index) = self.state.selected().filter(|index| *index > 0) {
            self.state.select(Some(index + by));
            *self.state.offset_mut() += by;
        }
    }

    pub fn first(&mut self) {
        self.state = TableState::default();
    }

    pub fn typing(&self) -> bool {
        self.searching
    }

    pub fn key(&mut self, key: KeyEvent) -> bool {
        if self.searching {
            match key.code {
                KeyCode::Esc => {
                    self.search = Input::default();
                    self.searching = false;
                }
                KeyCode::Enter => self.searching = false,
                KeyCode::Up | KeyCode::Down => return self.step(key.code),
                _ => {
                    self.search.key(key);
                    self.first();
                }
            }
            return true;
        }
        if key.code == KeyCode::Char('/') {
            self.searching = true;
            return true;
        }
        // The first Esc ends the search, the next one leaves the screen.
        if key.code == KeyCode::Esc && !self.search.text.is_empty() {
            self.search = Input::default();
            return true;
        }
        self.step(key.code)
    }

    fn step(&mut self, code: KeyCode) -> bool {
        let index = self.state.selected().unwrap_or(0);
        let last = self.shown.len().saturating_sub(1);
        let index = match code {
            KeyCode::Up | KeyCode::Char('k') => index.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => index + 1,
            KeyCode::PageUp => index.saturating_sub(self.page),
            KeyCode::PageDown => index + self.page,
            KeyCode::Home => 0,
            KeyCode::End => last,
            _ => return false,
        };
        self.state.select(Some(index.min(last)));
        true
    }

    pub fn draw(
        &mut self,
        frame: &mut Frame,
        area: Rect,
        theme: Theme,
        columns: &[Column],
        rows: Vec<Vec<Span<'static>>>,
        empty: &str,
    ) {
        let mut area = area;
        if self.searching || !self.search.text.is_empty() {
            let [line, rest] =
                Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(area);
            let label = theme.span("Search: ", Tone::Muted);
            self.search.draw(frame, line, label, self.searching, theme);
            area = rest;
        }
        let wanted = self.search.text.to_lowercase();
        let fits = |row: &[Span<'static>]| {
            wanted.is_empty()
                || row
                    .iter()
                    .any(|cell| cell.content.to_lowercase().contains(&wanted))
        };
        let total = rows.len();
        let (shown, rows): (Vec<_>, Vec<_>) = rows
            .into_iter()
            .enumerate()
            .filter(|(_, row)| fits(row))
            .unzip();
        self.shown = shown;
        if rows.is_empty() {
            let text = if total == 0 { empty } else { "No matches." };
            Text::new(vec![theme.span(text, Tone::Muted).into()]).draw(frame, area, theme);
            return;
        }
        let index = self.state.selected().unwrap_or(0).min(rows.len() - 1);
        self.state.select((!self.quiet).then_some(index));
        let titled = columns.iter().any(|(title, _)| !title.is_empty());
        self.page = usize::from(area.height.saturating_sub(titled.into())).max(1);
        let rows = rows.into_iter().map(|row| {
            Row::new(
                row.into_iter()
                    .map(|cell| Span::styled(clean(&cell.content), cell.style)),
            )
        });
        let mut table = Table::new(rows, columns.iter().map(|(_, width)| *width))
            .row_highlight_style(theme.selected())
            .highlight_symbol("> ");
        if titled {
            let titles = columns.iter().map(|(title, _)| *title);
            table = table.header(Row::new(titles).style(theme.style(Tone::Muted)));
        }
        frame.render_stateful_widget(table, area, &mut self.state);
    }
}

/// A window in the middle, at most as large as asked for. Returns the space inside.
pub fn window(frame: &mut Frame, area: Rect, theme: Theme, title: &str, size: (u16, u16)) -> Rect {
    let area = area.centered(
        Constraint::Length(size.0.min(area.width)),
        Constraint::Length(size.1.min(area.height)),
    );
    frame.render_widget(Clear, area);
    let block = Block::bordered()
        .title(Span::styled(format!(" {} ", clean(title)), theme.heading()))
        .border_style(theme.border())
        .style(theme.base());
    let inner = block.inner(area);
    frame.render_widget(block, area);
    Rect {
        x: inner.x + 1,
        width: inner.width.saturating_sub(2),
        ..inner
    }
}

/// Writes what a screen is for, and returns the space below it.
pub fn intro(frame: &mut Frame, area: Rect, theme: Theme, text: &str) -> Rect {
    /// A lower screen needs its lines for the content.
    const LOW: u16 = 12;
    if text.is_empty() || area.height < LOW {
        return area;
    }
    let lines = wrap(
        &[theme.span(text.to_owned(), Tone::Muted).into()],
        area.width.min(110),
    );
    let [top, _, rest] = Layout::vertical([
        Constraint::Length(u16::try_from(lines.len()).unwrap_or(1)),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(area);
    for (line, row) in lines.iter().zip(top.rows()) {
        frame.render_widget(line, row);
    }
    rest
}

/// How something is, in one sentence, and what that means.
pub fn verdict(
    theme: Theme,
    tone: Tone,
    title: impl AsRef<str>,
    text: impl AsRef<str>,
) -> Vec<Line<'static>> {
    let symbol = match tone {
        Tone::Good => "✓",
        Tone::Bad => "✕",
        Tone::Attention => "⚠",
        Tone::Note => "ℹ",
        Tone::Plain | Tone::Muted | Tone::Brand => "○",
    };
    let title = theme.span(format!("{symbol} {}", clean(title.as_ref())), tone);
    let mut all = vec![title.patch_style(ratatui::style::Modifier::BOLD).into()];
    if !text.as_ref().is_empty() {
        all.push(theme.span(clean(text.as_ref()), Tone::Muted).into());
    }
    all
}

/// Puts lines above something that takes the rest of the space, with an empty line between them.
pub fn above(frame: &mut Frame, area: Rect, theme: Theme, lines: Vec<Line<'static>>) -> Rect {
    let height = wrap(&lines, area.width).len() + 1;
    let height = u16::try_from(height).unwrap_or(area.height);
    let [top, rest] =
        Layout::vertical([Constraint::Length(height), Constraint::Fill(1)]).areas(area);
    Text::new(lines).draw(frame, top, theme);
    rest
}

/// `─ To do ───`
pub fn rule(frame: &mut Frame, area: Rect, theme: Theme, title: &str) {
    let block = Block::new()
        .borders(ratatui::widgets::Borders::TOP)
        .border_style(theme.border())
        .title(Span::styled(format!("─ {title} "), theme.heading()));
    frame.render_widget(block, area);
}

/// `Client   203.0.113.9`
pub fn pair(theme: Theme, name: &str, value: impl Into<Span<'static>>) -> Line<'static> {
    let value: Span<'static> = value.into();
    let value = Span::styled(clean(&value.content), value.style);
    vec![theme.span(format!("{name:<13} "), Tone::Muted), value].into()
}

/// A bar for a share of the largest number.
pub fn bar(value: u64, most: u64, width: u16) -> String {
    let filled = u128::from(value) * u128::from(width) / u128::from(most.max(1));
    "█".repeat(
        usize::try_from(filled)
            .unwrap_or(0)
            .max(usize::from(value > 0)),
    )
}

/// Text in a window or on a screen of its own.
pub struct Reader {
    title: String,
    text: Text,
    overlay: bool,
    copy: Option<String>,
}

impl Reader {
    pub fn new(title: impl Into<String>, lines: Vec<Line<'static>>) -> Self {
        Self {
            title: title.into(),
            text: Text::new(lines),
            overlay: false,
            copy: None,
        }
    }

    pub fn window(mut self) -> Self {
        self.overlay = true;
        self
    }

    /// `c` copies this.
    pub fn copies(mut self, text: String) -> Self {
        self.copy = Some(text);
        self
    }
}

impl Screen for Reader {
    fn title(&self) -> String {
        self.title.clone()
    }

    fn keys(&self) -> Keys {
        let mut keys = vec![("↑↓", "scroll")];
        if self.copy.is_some() {
            keys.push(("c", "copy"));
        }
        keys.push(("Esc", "close"));
        keys
    }

    fn overlay(&self) -> bool {
        self.overlay
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx) -> bool {
        match (key.code, &self.copy) {
            (KeyCode::Char('c'), Some(text)) => cx.effects.push(Effect::Copy(text.clone())),
            (KeyCode::Enter, _) if self.overlay => cx.close(),
            _ => return self.text.key(key),
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect, theme: Theme) {
        let mut area = area;
        if self.overlay {
            let width = area.width.min(96);
            let height = wrap(&self.text.lines, width.saturating_sub(4)).len();
            let height = u16::try_from(height + 2).unwrap_or(u16::MAX);
            area = window(frame, area, theme, &self.title, (width, height));
        }
        self.text.draw(frame, area, theme);
    }
}

/// The last line of defense: nothing that a visitor chose may reach the terminal as a command.
pub fn harmless(frame: &mut Frame) {
    for cell in &mut frame.buffer_mut().content {
        let symbol = cell.symbol();
        if !symbol.is_ascii() || symbol.contains(|c: char| c.is_control()) {
            let clean = printable(symbol.as_bytes());
            if clean != symbol {
                cell.set_symbol(&clean);
            }
        }
    }
}

pub fn cursor(frame: &mut Frame, x: u16, y: u16) {
    frame.set_cursor_position(Position { x, y });
}

pub fn span(text: impl Into<String>) -> Span<'static> {
    Span::styled(text.into(), Style::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_large_numbers() {
        assert_eq!(number(0), "0");
        assert_eq!(number(999), "999");
        assert_eq!(number(1_234_567), "1,234,567");
    }

    #[test]
    fn long_lines_continue_on_the_next() {
        let line = Line::from(vec![span("abc"), span("defg")]);
        let text = |line: &Line| {
            line.spans
                .iter()
                .map(|span| &*span.content)
                .collect::<String>()
        };
        let parts: Vec<_> = wrap(&[line, Line::default()], 5).iter().map(text).collect();
        assert_eq!(parts, ["abcde", "fg", ""]);
        // Two columns each.
        let parts: Vec<_> = wrap(&["世界人".into()], 4).iter().map(text).collect();
        assert_eq!(parts, ["世界", "人"]);
        let parts: Vec<_> = wrap(&["one two three".into()], 10)
            .iter()
            .map(text)
            .collect();
        assert_eq!(parts, ["one two ", "three"]);
    }

    #[test]
    fn bars_show_shares() {
        assert_eq!(bar(5, 10, 10), "█████");
        assert_eq!(bar(1, 1_000_000, 10), "█");
        assert_eq!(bar(0, 0, 10), "");
    }
}
