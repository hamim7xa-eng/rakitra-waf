// SPDX-License-Identifier: AGPL-3.0-only
//! The languages of a report. English is written first. The other files have the same names, and
//! `{places}` for the same values.

use std::collections::HashMap;
use std::sync::LazyLock;

use super::{Line, Look};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Language {
    #[default]
    English,
    Indonesian,
    Chinese,
    Russian,
    Hindi,
}

type Texts = HashMap<String, String>;

struct Book {
    texts: Texts,
    countries: HashMap<&'static str, &'static str>,
}

impl Book {
    fn open(texts: &str, countries: &'static str) -> Self {
        Self {
            // Every file is read in a test.
            texts: serde_json::from_str(texts).unwrap_or_default(),
            countries: countries
                .lines()
                .filter_map(|line| line.split_once(' '))
                .collect(),
        }
    }
}

macro_rules! book {
    ($texts:literal, $countries:literal) => {{
        static BOOK: LazyLock<Book> =
            LazyLock::new(|| Book::open(include_str!($texts), include_str!($countries)));
        &BOOK
    }};
}

impl Language {
    pub const ALL: [Self; 5] = [
        Self::English,
        Self::Indonesian,
        Self::Chinese,
        Self::Russian,
        Self::Hindi,
    ];

    pub fn parse(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|language| language.code() == code)
    }

    /// The same as in the panel.
    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Indonesian => "id",
            Self::Chinese => "zh",
            Self::Russian => "ru",
            Self::Hindi => "hi",
        }
    }

    fn book(self) -> &'static Book {
        match self {
            Self::English => book!("words/en.json", "countries.txt"),
            Self::Indonesian => book!("words/id.json", "countries.id.txt"),
            Self::Chinese => book!("words/zh.json", "countries.zh.txt"),
            Self::Russian => book!("words/ru.json", "countries.ru.txt"),
            Self::Hindi => book!("words/hi.json", "countries.hi.txt"),
        }
    }

    fn find(self, name: &str) -> Option<&'static str> {
        self.book().texts.get(name).map(String::as_str)
    }

    pub fn say(self, name: &str) -> &'static str {
        let found = self.find(name).or_else(|| Self::English.find(name));
        found.unwrap_or_default()
    }

    /// Text with values in its places.
    pub fn fill(self, name: &str, values: &[(&str, &str)]) -> String {
        fill(self.say(name), values)
    }

    /// The same, with values that have a look of their own.
    pub(super) fn line(self, name: &str, values: &[(&str, &str, Look)]) -> Line {
        let mut line = Line::default();
        for piece in pieces(self.say(name)) {
            line = match piece {
                Piece::Text(text) => line.plain(text),
                Piece::Place(place) => match values.iter().find(|(name, ..)| *name == place) {
                    Some((_, value, look)) => line.with(value, *look),
                    None => line,
                },
            };
        }
        line
    }

    /// Text about a number of things, in the form that the language has for this number. `{count}`
    /// is that number.
    pub fn count(self, name: &str, count: u64, values: &[(&str, &str)]) -> String {
        let form = match self {
            Self::English if count == 1 => "#one",
            Self::Russian => match (count % 10, count % 100) {
                (1, tens) if tens != 11 => "#one",
                (2..=4, tens) if !(12..=14).contains(&tens) => "#few",
                _ => "",
            },
            _ => "",
        };
        let text = self.find(&format!("{name}{form}"));
        let number = count.to_string();
        let mut all = vec![("count", &*number)];
        all.extend_from_slice(values);
        fill(text.unwrap_or_else(|| self.say(name)), &all)
    }

    /// `a, b, and c`
    pub fn list(self, items: &[String]) -> String {
        match items {
            [] => String::new(),
            [one] => one.clone(),
            [one, two] => self.fill("list.two", &[("first", one), ("last", two)]),
            [first @ .., last] => {
                let first = first.join(self.say("list.comma"));
                self.fill("list.more", &[("first", &first), ("last", last)])
            }
        }
    }

    pub fn country(self, code: &str) -> Option<&'static str> {
        self.book().countries.get(code).copied()
    }

    /// The name of what a rule of Rakitra WAF finds. Names that people chose stay as they are.
    pub fn title(self, title: &str) -> &str {
        self.find(&format!("title.{title}")).unwrap_or(title)
    }

    pub fn level(self, level: &str) -> &'static str {
        let known = self.find(&format!("level.{level}"));
        known.unwrap_or_else(|| self.say("level.low"))
    }
}

enum Piece<'a> {
    Text(&'a str),
    Place(&'a str),
}

fn pieces(text: &str) -> impl Iterator<Item = Piece<'_>> {
    text.split('{').enumerate().flat_map(|(index, part)| {
        let place = part.split_once('}').filter(|_| index > 0);
        match place {
            Some((place, rest)) => [Piece::Place(place), Piece::Text(rest)],
            None => [Piece::Text(part), Piece::Text("")],
        }
    })
}

fn fill(text: &str, values: &[(&str, &str)]) -> String {
    let value = |place| {
        let found = values.iter().find(|(name, _)| *name == place);
        found.map_or("", |(_, value)| *value)
    };
    pieces(text)
        .map(|piece| match piece {
            Piece::Text(text) => text,
            Piece::Place(place) => value(place),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn places(text: &str) -> BTreeSet<&str> {
        let all = pieces(text).filter_map(|piece| match piece {
            Piece::Place(place) => Some(place),
            Piece::Text(_) => None,
        });
        all.collect()
    }

    /// Without the forms for numbers. English has the names of what was found in the code.
    fn names(language: Language) -> BTreeSet<&'static str> {
        let names = language.book().texts.keys();
        let names = names.filter(|name| !name.starts_with("title."));
        names.map(|name| name.split('#').next().unwrap()).collect()
    }

    #[test]
    fn every_language_has_every_text() {
        let english = names(Language::English);
        assert!(english.len() > 100);
        let titles = |language: Language| -> BTreeSet<_> {
            let names = language.book().texts.keys();
            names.filter(|name| name.starts_with("title.")).collect()
        };
        for language in Language::ALL.into_iter().skip(1) {
            assert_eq!(names(language), english, "{language:?}");
            assert_eq!(titles(language), titles(Language::Hindi), "{language:?}");
            assert_eq!(language.book().countries.len(), 250, "{language:?}");
            for (name, text) in &language.book().texts {
                let base = name.split('#').next().unwrap();
                if let Some(english) = Language::English.find(base) {
                    assert_eq!(places(text), places(english), "{language:?} {name}");
                }
            }
        }
    }

    #[test]
    fn numbers_have_their_form() {
        let say = |count| Language::Russian.count("who.what", count, &[]);
        assert_eq!(say(1), "1 подозрительный запрос");
        assert_eq!(say(3), "3 подозрительных запроса");
        for many in [11, 12, 25, 111] {
            assert_eq!(say(many), format!("{many} подозрительных запросов"));
        }
        assert_eq!(say(21), "21 подозрительный запрос");
        assert_eq!(
            Language::English.count("who.what", 1, &[]),
            "one suspicious request"
        );
    }

    #[test]
    fn writes_lists_and_countries() {
        let names = ["a", "b", "c"].map(String::from);
        assert_eq!(Language::English.list(&names), "a, b, and c");
        assert_eq!(Language::English.list(&names[..2]), "a and b");
        assert_eq!(Language::Chinese.list(&names), "a、b和c");
        assert_eq!(Language::English.country("ID"), Some("Indonesia"));
        assert_eq!(Language::Russian.country("ID"), Some("Индонезия"));
        assert_eq!(Language::English.country("XX"), None);
    }
}
