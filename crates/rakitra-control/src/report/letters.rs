// SPDX-License-Identifier: AGPL-3.0-only
//! Letters for a PDF. English and Indonesian use the fonts that every reader has. For the other
//! languages, the letters that a report uses are a part of the file.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Write;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use pdf_writer::types::{CidFontType, FontFlags, SystemInfo, UnicodeCmap};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Str, TextStr};
use rustybuzz::{Face, Feature, UnicodeBuffer};
use subsetter::GlyphRemapper;

use super::Language;
use super::widths::{BOLD, REGULAR};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Font {
    Regular,
    Bold,
    Mono,
}

impl Font {
    const ALL: [Self; 3] = [Self::Regular, Self::Bold, Self::Mono];

    fn name(self) -> Name<'static> {
        match self {
            Self::Regular => Name(b"F1"),
            Self::Bold => Name(b"F2"),
            Self::Mono => Name(b"F3"),
        }
    }

    fn base(self) -> Name<'static> {
        match self {
            Self::Regular => Name(b"Helvetica"),
            Self::Bold => Name(b"Helvetica-Bold"),
            Self::Mono => Name(b"Courier"),
        }
    }
}

/// WinAnsiEncoding. It is Latin-1 with a few signs in between.
pub(super) fn encode(text: &str) -> Vec<u8> {
    let letters = text.chars().map(|c| match c {
        ' '..='~' | '\u{a0}'..='\u{ff}' => u8::try_from(u32::from(c)).unwrap_or(b'?'),
        '…' => 0x85,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '•' => 0x95,
        '–' => 0x96,
        '—' => 0x97,
        '€' => 0x80,
        _ => b'?',
    });
    letters.collect()
}

fn built_in_width(font: Font, text: &str) -> f32 {
    let text = encode(text);
    let widths = match font {
        Font::Regular => &REGULAR,
        Font::Bold => &BOLD,
        // All of its letters are as wide.
        Font::Mono => return 0.6 * text.iter().map(|_| 1.0).sum::<f32>(),
    };
    let letters = text.iter().map(|byte| {
        let index = usize::from(byte.saturating_sub(32));
        f32::from(widths.get(index).copied().unwrap_or(0))
    });
    letters.sum::<f32>() / 1000.0
}

fn is_hindi(c: char) -> bool {
    ('\u{900}'..='\u{97f}').contains(&c)
}

/// A letter and where it is, in parts of the font size.
struct Glyph {
    id: u16,
    x: f32,
    y: f32,
    /// Where the next one is without any correction.
    after: f32,
}

/// A font that becomes a part of the file.
struct Embedded {
    data: &'static [u8],
    face: Face<'static>,
    label: &'static str,
    /// The letters that were used, with new numbers.
    used: RefCell<GlyphRemapper>,
    /// What people get when they copy a letter, by its old number.
    meanings: RefCell<BTreeMap<u16, char>>,
}

impl Embedded {
    fn open(data: &'static [u8], label: &'static str) -> Option<Self> {
        Some(Self {
            data,
            face: Face::from_slice(data, 0)?,
            label,
            used: RefCell::new(GlyphRemapper::new()),
            meanings: RefCell::default(),
        })
    }

    fn has(&self, c: char) -> bool {
        self.face.glyph_index(c).is_some()
    }

    /// In thousandths of the font size, as PDF counts.
    fn scale(&self, value: i32) -> f32 {
        // Numbers of a font are far below what an `f32` holds exactly.
        #[expect(clippy::cast_precision_loss)]
        let (value, em) = (value as f32, self.face.units_per_em() as f32);
        value / em
    }

    fn shape(&self, text: &str) -> (Vec<Glyph>, f32) {
        let mut buffer = UnicodeBuffer::new();
        buffer.push_str(text);
        // The guess looks at the first letter only, which is often a Latin one.
        if text.chars().any(is_hindi) {
            buffer.set_script(rustybuzz::script::DEVANAGARI);
        }
        buffer.guess_segment_properties();
        // Without it, letters stand where a reader puts them by itself.
        let kerning = Feature::new(rustybuzz::ttf_parser::Tag::from_bytes(b"kern"), 0, ..);
        let shaped = rustybuzz::shape(&self.face, &[kerning], buffer);
        let mut x = 0.0;
        let mut glyphs = Vec::with_capacity(shaped.len());
        for (info, place) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
            let id = u16::try_from(info.glyph_id).unwrap_or_default();
            let wide = self.scale(place.x_advance);
            glyphs.push(Glyph {
                id,
                x: x + self.scale(place.x_offset),
                y: self.scale(place.y_offset),
                after: x + self.scale(place.x_offset) + self.wide(id),
            });
            x += wide;
        }
        (glyphs, x)
    }

    fn wide(&self, id: u16) -> f32 {
        let advance = self
            .face
            .glyph_hor_advance(rustybuzz::ttf_parser::GlyphId(id));
        self.scale(i32::from(advance.unwrap_or_default()))
    }

    fn draw(&self, page: &mut Content, x: f32, y: f32, size: f32, text: &str) {
        let (glyphs, _) = self.shape(text);
        {
            let mut meanings = self.meanings.borrow_mut();
            for c in text.chars() {
                if let Some(id) = self.face.glyph_index(c) {
                    meanings.entry(id.0).or_insert(c);
                }
            }
        }
        // Some scripts join letters or change their order. This is what they stand for.
        let joined = text.chars().any(is_hindi);
        if joined {
            page.begin_marked_content_with_properties(Name(b"Span"))
                .properties()
                .actual_text(TextStr(text));
        }
        let mut used = self.used.borrow_mut();
        let mut start = 0;
        while let Some(first) = glyphs.get(start) {
            // Letters that follow each other without a correction are written together.
            let mut end = start + 1;
            while let (Some(last), Some(next)) = (glyphs.get(end - 1), glyphs.get(end)) {
                if (next.x - last.after).abs() > 0.002 || (next.y - first.y).abs() > 0.0005 {
                    break;
                }
                end += 1;
            }
            let ids = glyphs[start..end].iter();
            let bytes: Vec<u8> = ids
                .flat_map(|glyph| used.remap(glyph.id).to_be_bytes())
                .collect();
            page.set_text_matrix([1.0, 0.0, 0.0, 1.0, x + first.x * size, y + first.y * size]);
            page.show(Str(&bytes));
            start = end;
        }
        if joined {
            page.end_marked_content();
        }
    }

    fn write(&self, pdf: &mut Pdf, id: Ref, next: &mut impl FnMut() -> Ref) {
        const SYSTEM: SystemInfo<'_> = SystemInfo {
            registry: Str(b"Adobe"),
            ordering: Str(b"Identity"),
            supplement: 0,
        };
        let used = self.used.borrow();
        let (cid, about, file, map) = (next(), next(), next(), next());
        // Six letters in front say that it is only a part of the font.
        let name = format!("RKTWAF+{}", self.label);
        let name = Name(name.as_bytes());
        pdf.type0_font(id)
            .base_font(name)
            .encoding_predefined(Name(b"Identity-H"))
            .descendant_font(cid)
            .to_unicode(map);
        let mut font = pdf.cid_font(cid);
        font.subtype(CidFontType::Type2)
            .base_font(name)
            .system_info(SYSTEM)
            .font_descriptor(about)
            .default_width(0.0)
            .cid_to_gid_map_predefined(Name(b"Identity"));
        let widths = used.remapped_gids().map(|old| self.wide(old) * 1000.0);
        font.widths().consecutive(0, widths);
        font.finish();
        let bounds = self.face.global_bounding_box();
        let part = |value: i16| self.scale(i32::from(value)) * 1000.0;
        pdf.font_descriptor(about)
            .name(name)
            .flags(FontFlags::SYMBOLIC)
            .bbox(Rect::new(
                part(bounds.x_min),
                part(bounds.y_min),
                part(bounds.x_max),
                part(bounds.y_max),
            ))
            .italic_angle(0.0)
            .ascent(part(self.face.ascender()))
            .descent(part(self.face.descender()))
            .cap_height(part(self.face.capital_height().unwrap_or_default()))
            .stem_v(80.0)
            .font_file2(file);
        // The whole font works too, only the file is larger.
        let small = subsetter::subset(self.data, 0, &used);
        let small = compress(small.as_deref().unwrap_or(self.data));
        pdf.stream(file, &small).filter(Filter::FlateDecode);
        let mut cmap = UnicodeCmap::new(Name(b"Custom"), SYSTEM);
        for (old, letter) in &*self.meanings.borrow() {
            if let Some(new) = used.get(*old) {
                cmap.pair(new, *letter);
            }
        }
        pdf.cmap(map, &cmap.finish());
    }
}

fn compress(data: &[u8]) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    // Writing to memory cannot fail.
    let _ = encoder.write_all(data);
    encoder.finish().unwrap_or_default()
}

/// The fonts of one document.
pub(super) struct Letters {
    /// Regular and bold.
    own: Option<[Embedded; 2]>,
}

impl Letters {
    pub fn new(language: Language) -> Self {
        let own = match language {
            Language::English | Language::Indonesian => None,
            Language::Russian | Language::Hindi => Some([
                (
                    &include_bytes!("fonts/NotoSans-Regular.ttf")[..],
                    "NotoSans-Regular",
                ),
                (
                    &include_bytes!("fonts/NotoSans-Bold.ttf")[..],
                    "NotoSans-Bold",
                ),
            ]),
            Language::Chinese => Some([
                (
                    &include_bytes!("fonts/NotoSansSC-Regular.ttf")[..],
                    "NotoSansSC-Regular",
                ),
                (
                    &include_bytes!("fonts/NotoSansSC-Bold.ttf")[..],
                    "NotoSansSC-Bold",
                ),
            ]),
        };
        let own = own.and_then(|[(regular, one), (bold, two)]| {
            Some([Embedded::open(regular, one)?, Embedded::open(bold, two)?])
        });
        Self { own }
    }

    fn embedded(&self, font: Font) -> Option<&Embedded> {
        let [regular, bold] = self.own.as_ref()?;
        match font {
            Font::Regular => Some(regular),
            Font::Bold => Some(bold),
            Font::Mono => None,
        }
    }

    /// The font for a word, and the word with only letters that this font has.
    pub fn fit(&self, font: Font, text: &str) -> (Font, String) {
        let Some([regular, bold]) = &self.own else {
            return (font, text.to_owned());
        };
        // Names that visitors and people chose can have letters that other fonts know better.
        let has = |font: &Embedded| text.chars().all(|c| font.has(c));
        let (font, own) = match font {
            Font::Mono if encode(text).contains(&b'?') && !text.contains('?') && has(regular) => {
                (Font::Regular, regular)
            }
            Font::Mono => return (font, text.to_owned()),
            Font::Bold if has(bold) || !has(regular) => (Font::Bold, bold),
            _ => (Font::Regular, regular),
        };
        let known = |c| if own.has(c) { c } else { '?' };
        (font, text.chars().map(known).collect())
    }

    pub fn width(&self, font: Font, text: &str, size: f32) -> f32 {
        let part = match self.embedded(font) {
            Some(own) => own.shape(text).1,
            None => built_in_width(font, text),
        };
        part * size
    }

    pub fn draw(&self, page: &mut Content, x: f32, y: f32, font: Font, size: f32, text: &str) {
        page.begin_text();
        page.set_font(font.name(), size);
        match self.embedded(font) {
            Some(own) => own.draw(page, x, y, size, text),
            None => {
                page.next_line(x, y);
                page.show(Str(&encode(text)));
            }
        }
        page.end_text();
    }

    /// Writes the fonts, and tells their names.
    pub fn write(&self, pdf: &mut Pdf, mut next: impl FnMut() -> Ref) -> Vec<(Name<'static>, Ref)> {
        let mut fonts = Vec::new();
        for font in Font::ALL {
            let id = next();
            match self.embedded(font) {
                Some(own) => own.write(pdf, id, &mut next),
                None => {
                    pdf.type1_font(id)
                        .base_font(font.base())
                        .encoding_predefined(Name(b"WinAnsiEncoding"));
                }
            }
            fonts.push((font.name(), id));
        }
        fonts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_letters_of_western_europe() {
        assert_eq!(encode("é’…"), [0xe9, 0x92, 0x85]);
        assert_eq!(encode("日(\\"), b"?(\\");
    }

    #[test]
    fn fonts_have_the_letters_of_their_language() {
        for (language, text) in [
            (Language::Russian, include_str!("words/ru.json")),
            (Language::Hindi, include_str!("words/hi.json")),
            (Language::Chinese, include_str!("words/zh.json")),
            (Language::Chinese, include_str!("countries.zh.txt")),
        ] {
            let letters = Letters::new(language);
            for font in letters.own.as_ref().unwrap() {
                let missing = text.chars().filter(|c| *c != '\n' && !font.has(*c));
                assert_eq!(
                    missing.collect::<String>(),
                    "",
                    "{language:?} {}",
                    font.label
                );
            }
        }
    }

    #[test]
    fn unknown_letters_become_a_question_mark() {
        let letters = Letters::new(Language::Chinese);
        assert_eq!(
            letters.fit(Font::Regular, "王🦀"),
            (Font::Regular, "王?".into())
        );
        // An address keeps its own font when it can.
        assert_eq!(letters.fit(Font::Mono, "/a").0, Font::Mono);
        assert_eq!(letters.fit(Font::Mono, "/王").0, Font::Regular);
    }

    #[test]
    fn joins_letters_of_hindi() {
        let letters = Letters::new(Language::Hindi);
        let own = letters.embedded(Font::Regular).unwrap();
        // Three signs become one letter.
        let alone = own.shape("क्ष").0.len();
        assert!(alone < 3);
        // Also after a name in Latin letters.
        assert_eq!(own.shape("WAF क्ष").0.len(), 4 + alone);
    }
}
