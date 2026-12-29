// SPDX-License-Identifier: AGPL-3.0-only
//! A PDF on A4. Letters that its fonts do not have become a question mark.

use pdf_writer::types::{ActionType, AnnotationType};
use pdf_writer::{Content, Finish, Pdf, Rect, Ref, Str, TextStr};

use super::letters::{Font, Letters};
use super::{ADDRESS, Block, Column, Document, Language, Line, Link, Look, PRODUCT, State};

const WIDTH: f32 = 595.0;
const HEIGHT: f32 = 842.0;
const MARGIN: f32 = 52.0;
const INNER: f32 = WIDTH - 2.0 * MARGIN;
/// Below this is the footer.
const BOTTOM: f32 = 70.0;
const BODY: f32 = 10.0;
const SMALL: f32 = 8.5;
/// Space between a cell and its text.
const PAD: f32 = 6.0;
/// The baseline is this much below the top of a line, as a part of the font size.
const ASCENT: f32 = 0.8;

type Color = [f32; 3];

const INK: Color = [0.122, 0.125, 0.141];
const MUTED: Color = [0.337, 0.357, 0.412];
const LINE: Color = [0.851, 0.863, 0.890];
const PAPER: Color = [0.965, 0.969, 0.980];
const ORANGE: Color = [1.0, 0.569, 0.0];
const BRAND: Color = [0.651, 0.294, 0.0];
const RED: Color = [0.616, 0.149, 0.176];
const GREEN: Color = [0.090, 0.396, 0.251];
const YELLOW: Color = [0.447, 0.349, 0.0];
const BLUE: Color = [0.137, 0.341, 0.608];

/// Numbers here are far below what an `f32` holds exactly.
fn count(number: usize) -> f32 {
    f32::from(u16::try_from(number).unwrap_or(u16::MAX))
}

/// Letters of one font, and where they start on their line.
#[derive(Debug, Clone, PartialEq)]
struct Run {
    font: Font,
    size: f32,
    x: f32,
    text: String,
}

/// Letters that stay together on a line, in one or more fonts.
#[derive(Debug, Default)]
struct Word {
    spaced: bool,
    parts: Vec<(Font, f32, String)>,
}

/// Chinese has no spaces. A line can end after every sign, except where that looks wrong.
fn may_break(before: char, after: char) -> bool {
    let chinese = |c| matches!(c, '\u{2e80}'..='\u{9fff}' | '\u{ff00}'..='\u{ffef}');
    let opens = |c| "（“‘《「".contains(c);
    let ends = |c| "，。、；：？！）”’》」…".contains(c);
    (chinese(before) || chinese(after) || ends(before)) && !opens(before) && !ends(after)
}

fn words(line: &Line, size: f32, letters: &Letters, language: Language) -> Vec<Word> {
    // A word can consist of several parts, such as an IP and the full stop after it. What belongs
    // together is measured together.
    let mut words = vec![Word::default()];
    let mut last = ' ';
    for part in &line.0 {
        let (font, size) = match part.look {
            Look::Plain => (Font::Regular, size),
            Look::Strong => (Font::Bold, size),
            // Courier is wider than the others.
            Look::Code => (Font::Mono, size * 0.92),
        };
        for (index, text) in part.text.split(' ').enumerate() {
            if index > 0 {
                words.push(Word {
                    spaced: true,
                    ..Word::default()
                });
                last = ' ';
            }
            let mut piece = String::new();
            let mut pieces = Vec::new();
            for c in text.chars() {
                if language == Language::Chinese && last != ' ' && may_break(last, c) {
                    pieces.push(std::mem::take(&mut piece));
                }
                piece.push(c);
                last = c;
            }
            pieces.push(piece);
            for (index, piece) in pieces.into_iter().enumerate() {
                if index > 0 {
                    words.push(Word::default());
                }
                if let Some(word) = words.last_mut()
                    && !piece.is_empty()
                {
                    let (font, piece) = letters.fit(font, &piece);
                    word.parts.push((font, size, piece));
                }
            }
        }
    }
    words
}

/// Breaks text into lines of at most this width.
fn wrap(
    line: &Line,
    size: f32,
    width: f32,
    letters: &Letters,
    language: Language,
) -> Vec<Vec<Run>> {
    let mut current: Vec<Run> = Vec::new();
    let mut x = 0.0;
    let mut broken: Vec<Vec<Run>> = Vec::new();
    let mut spaced = false;
    for word in words(line, size, letters, language) {
        spaced |= word.spaced;
        let Some((_, size, _)) = word.parts.first() else {
            continue;
        };
        let parts = word.parts.iter();
        let length: f32 = parts
            .map(|(font, size, text)| letters.width(*font, text, *size))
            .sum();
        // Courier has a wide space, which looks like two.
        let space = if spaced {
            letters.width(Font::Regular, " ", *size)
        } else {
            0.0
        };
        let mut joins = !spaced;
        spaced = false;
        if x > 0.0 && x + space + length > width {
            broken.push(std::mem::take(&mut current));
            x = 0.0;
        } else if x > 0.0 {
            x += space;
        }
        for (font, size, text) in word.parts {
            let whole = letters.width(font, &text, size);
            // Something that is longer than a line, such as an address, is broken anywhere.
            let pieces = if whole > width {
                text.chars().map(String::from).collect()
            } else {
                vec![text]
            };
            for piece in pieces {
                let wide = letters.width(font, &piece, size);
                if x > 0.0 && x + wide > width {
                    broken.push(std::mem::take(&mut current));
                    x = 0.0;
                }
                match current.last_mut() {
                    // After a space a run of its own starts, so that the space does not depend on
                    // the font before it.
                    Some(run) if joins && run.font == font => run.text.push_str(&piece),
                    _ => current.push(Run {
                        font,
                        size,
                        x,
                        text: piece,
                    }),
                }
                joins = true;
                x += wide;
            }
        }
    }
    broken.push(current);
    broken
}

/// Pages that are filled from top to bottom.
struct Pages<'a> {
    letters: &'a Letters,
    language: Language,
    done: Vec<Content>,
    page: Content,
    /// The top of what comes next, measured from the bottom of the page.
    y: f32,
}

impl<'a> Pages<'a> {
    fn new(letters: &'a Letters, language: Language) -> Self {
        Self {
            letters,
            language,
            done: Vec::new(),
            page: Content::new(),
            y: HEIGHT - MARGIN,
        }
    }

    fn turn(&mut self) {
        self.done
            .push(std::mem::replace(&mut self.page, Content::new()));
        self.y = HEIGHT - MARGIN;
    }

    fn wrap(&self, line: &Line, size: f32, width: f32) -> Vec<Vec<Run>> {
        wrap(line, size, width, self.letters, self.language)
    }

    /// Starts a new page when there is no room for this much. Returns whether it did.
    fn need(&mut self, height: f32) -> bool {
        let full = self.y - height < BOTTOM;
        if full {
            self.turn();
        }
        full
    }

    fn text(&mut self, x: f32, y: f32, font: Font, size: f32, color: Color, text: &str) {
        let [r, g, b] = color;
        self.page.set_fill_rgb(r, g, b);
        let (font, text) = self.letters.fit(font, text);
        self.letters.draw(&mut self.page, x, y, font, size, &text);
    }

    fn fill(&mut self, x: f32, y: f32, width: f32, height: f32, color: Color) {
        let [r, g, b] = color;
        self.page.set_fill_rgb(r, g, b);
        self.page.rect(x, y, width, height);
        self.page.fill_nonzero();
    }

    /// Lines of text below `y`.
    fn lines(&mut self, x: f32, y: f32, size: f32, leading: f32, color: Color, lines: &[Vec<Run>]) {
        for (index, line) in lines.iter().enumerate() {
            let base = y - size * ASCENT - count(index) * leading;
            for run in line.iter().filter(|run| !run.text.is_empty()) {
                self.text(x + run.x, base, run.font, run.size, color, &run.text);
            }
        }
    }

    /// Text over the whole width, which may continue on the next page.
    fn paragraph(&mut self, x: f32, line: &Line, after: f32) {
        const LEADING: f32 = BODY * 1.5;
        for line in self.wrap(line, BODY, WIDTH - MARGIN - x) {
            self.need(LEADING);
            let y = self.y;
            self.lines(x, y, BODY, LEADING, INK, &[line]);
            self.y -= LEADING;
        }
        self.y -= after;
    }

    /// A heading stays together with the start of what follows it, which needs this much room.
    fn heading(&mut self, text: &str, size: f32, before: f32, after: f32, follows: f32) {
        self.need(before + size * 1.3 + after + follows);
        if self.y < HEIGHT - MARGIN {
            self.y -= before;
        }
        let base = self.y - size * ASCENT;
        self.text(MARGIN, base, Font::Bold, size, INK, text);
        self.y -= size * 1.3 + after;
    }

    fn facts(&mut self, facts: &[(&'static str, Line)]) {
        const LEADING: f32 = BODY * 1.4;
        // The names are longer in some languages.
        let name_width = facts
            .iter()
            .map(|(name, _)| self.letters.width(Font::Regular, name, BODY) + PAD)
            .fold(120.0, f32::max);
        let rows: Vec<_> = facts
            .iter()
            .map(|(name, value)| {
                (
                    *name,
                    self.wrap(value, BODY, INNER - name_width - 3.0 * PAD),
                )
            })
            .collect();
        for (index, (name, value)) in rows.iter().enumerate() {
            let height = count(value.len()) * LEADING + PAD;
            self.need(height);
            let top = self.y;
            if index % 2 == 0 {
                self.fill(MARGIN, top - height, INNER, height, PAPER);
            }
            let text = top - PAD / 2.0 - 1.0;
            let base = text - BODY * ASCENT;
            self.text(MARGIN + PAD, base, Font::Regular, BODY, MUTED, name);
            self.lines(MARGIN + PAD + name_width, text, BODY, LEADING, INK, value);
            self.y -= height;
        }
        self.y -= 4.0;
    }

    /// The five stages next to each other, so that one look tells how far it went.
    fn chain(&mut self, links: &[Link]) {
        const GAP: f32 = 8.0;
        const TALL: f32 = 76.0;
        self.y -= 6.0;
        self.need(TALL + 10.0);
        let width = (INNER + GAP) / count(links.len().max(1)) - GAP;
        let top = self.y;
        for (index, link) in links.iter().enumerate() {
            let x = MARGIN + count(index) * (width + GAP);
            let (color, ink) = match link.state {
                State::NotSeen => (LINE, MUTED),
                State::Blocked => (GREEN, INK),
                State::NotBlocked(_) => (RED, INK),
            };
            self.fill(x, top - TALL, width, TALL, PAPER);
            self.fill(x, top - 3.0, width, 3.0, color);
            let name = self.wrap(&Line::from(link.name), SMALL, width - 2.0 * PAD);
            self.lines(x + PAD, top - 10.0, SMALL, SMALL * 1.25, ink, &name);
            let number = link.requests.to_string();
            self.text(x + PAD, top - 51.0, Font::Bold, 17.0, ink, &number);
            let (font, color) = match link.state {
                State::NotSeen => (Font::Regular, MUTED),
                State::Blocked => (Font::Regular, GREEN),
                State::NotBlocked(_) => (Font::Bold, RED),
            };
            let state = link.state.text(self.language);
            self.text(x + PAD, top - 67.0, font, SMALL, color, &state);
        }
        self.y -= TALL + 6.0;
    }

    fn table_head(&mut self, columns: &[Column], widths: &[f32]) {
        const TALL: f32 = 20.0;
        let top = self.y;
        self.fill(MARGIN, top - TALL, INNER, TALL, PAPER);
        let mut x = MARGIN;
        for (column, width) in columns.iter().zip(widths) {
            self.text(x + PAD, top - 13.0, Font::Bold, SMALL, MUTED, column.name);
            x += width;
        }
        self.y -= TALL;
    }

    /// The names of the columns come back on every page.
    fn table(&mut self, columns: &[Column], rows: &[Vec<Line>]) {
        const LEADING: f32 = SMALL * 1.35;
        let widths: Vec<f32> = columns
            .iter()
            .map(|column| INNER * f32::from(column.share) / 100.0)
            .collect();
        self.need(60.0);
        self.table_head(columns, &widths);
        for row in rows {
            let cells: Vec<_> = row
                .iter()
                .zip(&widths)
                .map(|(cell, width)| self.wrap(cell, SMALL, width - 2.0 * PAD))
                .collect();
            let most = cells.iter().map(Vec::len).max().unwrap_or(1);
            let height = count(most) * LEADING + 2.0 * PAD - 2.0;
            if self.need(height) {
                self.table_head(columns, &widths);
            }
            let top = self.y;
            let mut x = MARGIN;
            for (cell, width) in cells.iter().zip(&widths) {
                self.lines(x + PAD, top - PAD + 1.0, SMALL, LEADING, INK, cell);
                x += width;
            }
            self.fill(MARGIN, top - height, INNER, 0.6, LINE);
            self.y -= height;
        }
        self.y -= 6.0;
    }

    fn steps(&mut self, steps: &[Line]) {
        const INDENT: f32 = 18.0;
        for (index, step) in steps.iter().enumerate() {
            self.need(BODY * 3.0);
            let base = self.y - BODY * ASCENT;
            let number = format!("{}.", index + 1);
            self.text(MARGIN, base, Font::Bold, BODY, BRAND, &number);
            self.paragraph(MARGIN + INDENT, step, 4.0);
        }
    }

    /// The symbol of the logo, 20 points high.
    fn symbol(&mut self, x: f32, y: f32) {
        const SCALE: f32 = 20.0 / 60.4;
        let [r, g, b] = BRAND;
        let page = &mut self.page;
        page.save_state();
        page.set_fill_rgb(r, g, b);
        // The drawing has its zero at the top left.
        page.transform([SCALE, 0.0, 0.0, -SCALE, x - 5.2 * SCALE, y + 78.4 * SCALE]);
        for left in [41.0, 5.2] {
            page.move_to(left, 78.4)
                .cubic_to(left, 58.6, left + 16.0, 42.5, left + 35.8, 42.5)
                .line_to(left + 35.8, 56.9)
                .cubic_to(left + 24.0, 56.9, left + 14.3, 66.5, left + 14.3, 78.4)
                .close_path();
        }
        page.rect(76.8, 56.9, 14.4, 21.5);
        page.rect(76.8, 32.4, 14.4, 10.1);
        page.move_to(5.2, 18.0)
            .line_to(76.8, 18.0)
            .cubic_to(84.8, 18.0, 91.2, 24.5, 91.2, 32.4)
            .line_to(5.2, 32.4)
            .close_path();
        page.fill_nonzero();
        page.restore_state();
    }

    fn title(&mut self, document: &Document) {
        self.fill(0.0, HEIGHT - 6.0, WIDTH, 6.0, ORANGE);
        let y = HEIGHT - MARGIN - 14.0;
        self.symbol(MARGIN, y);
        self.text(MARGIN + 38.0, y + 5.0, Font::Bold, 13.0, BRAND, PRODUCT);
        self.y = y - 30.0;
        let base = self.y - 26.0 * ASCENT;
        self.text(
            MARGIN,
            base,
            Font::Bold,
            26.0,
            INK,
            self.language.say("title"),
        );
        self.y -= 40.0;
        let base = self.y - BODY * ASCENT;
        let id = &document.id;
        self.text(MARGIN, base, Font::Mono, BODY, MUTED, id);
        let color = match &*document.level {
            "critical" | "high" => RED,
            "medium" => YELLOW,
            _ => BLUE,
        };
        let level = self.language.level(&document.level);
        let level = self.language.fill("severity", &[("level", level)]);
        let x = MARGIN + self.letters.width(Font::Mono, id, BODY) + 16.0;
        self.text(x, base, Font::Bold, BODY, color, &level);
        self.y -= 26.0;
    }
}

fn footer(pages: &mut Pages, id: &str, number: usize, total: usize) {
    const Y: f32 = 40.0;
    pages.fill(MARGIN, Y + 14.0, INNER, 0.6, LINE);
    let language = pages.language;
    let about = language.say("about");
    let made = language.fill("made", &[("product", PRODUCT), ("about", about)]);
    pages.text(MARGIN, Y, Font::Regular, SMALL, MUTED, &made);
    pages.text(MARGIN, Y - 12.0, Font::Regular, SMALL, BRAND, ADDRESS);
    let (number, total) = (number.to_string(), total.to_string());
    let place = [("id", id), ("number", &number), ("total", &total)];
    let place = language.fill("page", &place);
    let x = WIDTH - MARGIN - pages.letters.width(Font::Regular, &place, SMALL);
    pages.text(x, Y, Font::Regular, SMALL, MUTED, &place);
}

pub(super) fn write(document: &Document) -> Vec<u8> {
    let letters = Letters::new(document.language);
    let mut pages = Pages::new(&letters, document.language);
    pages.title(document);
    for block in &document.blocks {
        match block {
            // A smaller heading can follow, with the start of its text.
            Block::Heading(text) => pages.heading(text, 15.0, 16.0, 4.0, 82.0),
            Block::Subheading(text) => pages.heading(text, 11.0, 6.0, 1.0, 60.0),
            Block::Text(line) => pages.paragraph(MARGIN, line, 5.0),
            Block::Facts(facts) => pages.facts(facts),
            Block::Chain(links) => pages.chain(links),
            Block::Table { columns, rows } => pages.table(columns, rows),
            Block::Steps(steps) => pages.steps(steps),
        }
    }
    pages.turn();
    let bodies = std::mem::take(&mut pages.done);
    let total = bodies.len();
    let mut finished = Vec::with_capacity(total);
    for (index, body) in bodies.into_iter().enumerate() {
        pages.page = body;
        footer(&mut pages, &document.id, index + 1, total);
        let page = std::mem::replace(&mut pages.page, Content::new());
        finished.push(page.finish());
    }
    assemble(document, &letters, &finished)
}

fn assemble(document: &Document, letters: &Letters, bodies: &[pdf_writer::Buf]) -> Vec<u8> {
    let mut last = 0;
    let mut next = || {
        last += 1;
        Ref::new(last)
    };
    let (catalog, tree, info, link) = (next(), next(), next(), next());
    let ids: Vec<_> = bodies.iter().map(|_| (next(), next())).collect();
    let mut pdf = Pdf::new();
    pdf.catalog(catalog)
        .pages(tree)
        .lang(TextStr(document.language.code()));
    let title = format!("{} {}", document.language.say("title"), document.id);
    pdf.document_info(info)
        .title(TextStr(&title))
        .creator(TextStr(PRODUCT))
        .producer(TextStr(PRODUCT));
    let total = i32::try_from(bodies.len()).unwrap_or(i32::MAX);
    pdf.pages(tree)
        .kids(ids.iter().map(|(page, _)| *page))
        .count(total);
    let fonts = letters.write(&mut pdf, next);
    // The address in the footer, on every page.
    let mut address = pdf.annotation(link);
    let width = letters.width(Font::Regular, ADDRESS, SMALL);
    address.subtype(AnnotationType::Link);
    address.rect(Rect::new(MARGIN, 25.0, MARGIN + width, 37.0));
    address.border(0.0, 0.0, 0.0, None);
    address
        .action()
        .action_type(ActionType::Uri)
        .uri(Str(ADDRESS.as_bytes()));
    address.finish();
    for ((id, content), body) in ids.into_iter().zip(bodies) {
        let mut page = pdf.page(id);
        page.media_box(Rect::new(0.0, 0.0, WIDTH, HEIGHT));
        page.parent(tree);
        page.contents(content);
        page.annotations([link]);
        let mut resources = page.resources();
        let mut known = resources.fonts();
        for (name, id) in &fonts {
            known.pair(*name, *id);
        }
        known.finish();
        resources.finish();
        page.finish();
        pdf.stream(content, body);
    }
    pdf.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENGLISH: Language = Language::English;

    fn width(line: &[Run], letters: &Letters) -> f32 {
        let last = line.last().unwrap();
        last.x + letters.width(last.font, &last.text, last.size)
    }

    #[test]
    fn lines_fit_and_lose_nothing() {
        let long = "x".repeat(300);
        let line = Line::from("Some words before ")
            .code(&long)
            .plain(". And many more words after it, which need another line.");
        let letters = Letters::new(ENGLISH);
        let lines = wrap(&line, 10.0, 200.0, &letters, ENGLISH);
        assert!(lines.len() > 5);
        assert!(
            lines.iter().all(|line| width(line, &letters) <= 200.1),
            "{lines:?}"
        );
        let text: String = lines.iter().flatten().map(|run| &*run.text).collect();
        // The end of a line has no space, and between words a run starts further to the right.

        // `code` shortens it to 160 letters and a sign for the rest.
        assert_eq!(text.chars().count(), 15 + 161 + 46);
    }

    #[test]
    fn a_full_stop_stays_with_its_word() {
        let line = Line::from("Block ")
            .code("203.0.113.9")
            .plain(". Then wait.");
        let letters = Letters::new(ENGLISH);
        // Narrower than the word itself, it has to break anywhere.
        for size in 65..140_u16 {
            for line in wrap(&line, 10.0, f32::from(size), &letters, ENGLISH) {
                let first = line.iter().find(|run| !run.text.is_empty()).unwrap();
                assert!(!first.text.starts_with('.'), "{size}");
            }
        }
    }

    #[test]
    fn chinese_breaks_between_signs() {
        let letters = Letters::new(Language::Chinese);
        let text = "攻击者借此了解服务器上运行着什么。访客请求了普通访客不会打开的页面和文件，Rakitra WAF 已全部拦截。";
        let line = Line::from(text);
        let lines = wrap(&line, 10.0, 90.0, &letters, Language::Chinese);
        assert!(lines.len() > 4);
        let mut whole = String::new();
        for line in &lines {
            assert!(width(line, &letters) <= 90.1, "{line:?}");
            assert!(!line[0].text.starts_with(['，', '。']), "{line:?}");
            whole.extend(line.iter().map(|run| &*run.text));
        }
        assert_eq!(whole, text.replace(' ', ""));
    }
}
