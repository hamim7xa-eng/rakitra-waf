// SPDX-License-Identifier: AGPL-3.0-only
//! SQL and NoSQL injection.
//!
//! The value is split into SQL tokens, and the tokens are compared with the shapes attacks need:
//! leaving a string, a condition that is always true, a second statement, and so on. Keywords
//! alone never count, because they are ordinary words. Quotes are tokens of their own: which of
//! them open or close a string depends on the query of the application, which is not known here.

use rakitra_engine::{Detector, Inspection, Match, Source};

use crate::TEXT;

pub struct SqlInjection;

/// Whether one value looks like SQL injection, for rules that ask this themselves.
pub fn looks_like_sql_injection(value: &[u8]) -> bool {
    is_injection(value)
}

impl Detector for SqlInjection {
    fn inspect(&self, input: &Inspection<'_>) -> Result<Option<Match>, String> {
        input.find(TEXT, |field, value| {
            let named = matches!(field.location.source, Source::Query | Source::Body)
                && has_operator_name(&field.location.name);
            named || is_injection(value)
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Token<'a> {
    Word(&'a [u8]),
    Number,
    /// `'`, `"` or `` ` ``.
    Quote(u8),
    /// `@name` or `@@name`.
    Variable,
    /// `=`, `<>`, `like` and other comparisons.
    Compare,
    /// `||`, `&&`.
    Logic,
    /// Arithmetic and other operators.
    Operator(u8),
    Open,
    Close,
    Comma,
    Dot,
    Semicolon,
    /// `--`, `#` or an unclosed `/*`: hides the rest of the query.
    Cut,
    Other,
}

fn tokenize(input: &[u8]) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    let mut rest = input;
    while let Some((&byte, tail)) = rest.split_first() {
        let (token, length) = match (byte, tail.first()) {
            (b'-', Some(b'-')) => {
                // `--` starts a comment, except in runs of dashes and in names such as `a--b`.
                let after = tail.get(1);
                let comment = after.is_none_or(|next| next.is_ascii_whitespace() || *next == b'+')
                    || (after != Some(&b'-') && matches!(tokens.last(), Some(Token::Quote(_))));
                if comment {
                    (Token::Cut, 2)
                } else {
                    (Token::Operator(b'-'), 2)
                }
            }
            (b'/', Some(b'*')) => {
                if let Some(code) = tail.strip_prefix(b"*!") {
                    // MySQL runs the content of `/*!50000 … */`.
                    let version = code.iter().take_while(|byte| byte.is_ascii_digit()).count();
                    rest = &code[version..];
                    continue;
                }
                match memchr::memmem::find(&tail[1..], b"*/") {
                    Some(end) => {
                        rest = &tail[1 + end + 2..];
                        continue;
                    }
                    None => (Token::Cut, rest.len()),
                }
            }
            (b'*', Some(b'/')) => {
                rest = &tail[1..];
                continue;
            }
            (b'|', Some(b'|')) | (b'&', Some(b'&')) => (Token::Logic, 2),
            (b'<', Some(b'=' | b'>')) | (b'>' | b'!' | b'=' | b':', Some(b'=')) => {
                (Token::Compare, 2)
            }
            (b'=' | b'<' | b'>', _) => (Token::Compare, 1),
            (b'\'' | b'"' | b'`', _) => (Token::Quote(byte), 1),
            (b'#', _) => (Token::Cut, 1),
            (b'(', _) => (Token::Open, 1),
            (b')', _) => (Token::Close, 1),
            (b',', _) => (Token::Comma, 1),
            (b';', _) => (Token::Semicolon, 1),
            (b'.', Some(b'0'..=b'9')) => (Token::Number, 1 + word(tail)),
            (b'.', _) => (Token::Dot, 1),
            (b'0'..=b'9', _) => {
                let (length, plain) = number(rest);
                let token = if plain {
                    Token::Number
                } else {
                    Token::Word(&rest[..length])
                };
                (token, length)
            }
            (b'@', _) => {
                let name = tail.strip_prefix(b"@").unwrap_or(tail);
                let length = word(name);
                if length == 0 {
                    (Token::Other, 1)
                } else {
                    (Token::Variable, rest.len() - name.len() + length)
                }
            }
            (b'+' | b'-' | b'*' | b'/' | b'%' | b'^' | b'~' | b'!' | b'|' | b'&', _) => {
                (Token::Operator(byte), 1)
            }
            _ if byte.is_ascii_whitespace() || byte < 0x20 || byte == 0x7f => {
                rest = tail;
                continue;
            }
            // A no-break space separates words in some databases. The other characters that start
            // with this byte are symbols.
            (0xc2, Some(0xa0)) => {
                rest = &tail[1..];
                continue;
            }
            (0xc2, Some(_)) => (Token::Other, 2),
            _ => match word(rest) {
                0 => (Token::Other, 1),
                length => {
                    let word = &rest[..length];
                    let token = if is(word, &["like", "rlike", "regexp", "glob"]) {
                        Token::Compare
                    } else {
                        Token::Word(word)
                    };
                    (token, length)
                }
            },
        };
        tokens.push(token);
        rest = &rest[length..];
    }
    tokens
}

fn word(input: &[u8]) -> usize {
    input
        .iter()
        .take_while(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$' | 0x80..=0xc1 | 0xc3..)
        })
        .count()
}

/// Length of a number, and whether it is one. Databases read `1or` as `1 or`, so a keyword ends
/// it, but `5pm` is a word.
fn number(input: &[u8]) -> (usize, bool) {
    if let [b'0', b'x' | b'X', digits @ ..] = input {
        let digits = digits.iter().take_while(|b| b.is_ascii_hexdigit());
        return (2 + digits.count(), true);
    }
    let digits = input
        .iter()
        .take_while(|byte| byte.is_ascii_digit() || **byte == b'.')
        .count();
    let suffix = word(&input[digits..]);
    let glued = &input[digits..digits + suffix];
    if is(
        glued,
        &[
            "or", "and", "union", "xor", "having", "order", "group", "div",
        ],
    ) {
        (digits, true)
    } else {
        let exponent = glued.split_first().is_some_and(|(first, rest)| {
            matches!(first, b'e' | b'E') && rest.iter().all(u8::is_ascii_digit)
        });
        (digits + suffix, suffix == 0 || exponent)
    }
}

fn is(word: &[u8], list: &[&str]) -> bool {
    list.iter()
        .any(|item| word.eq_ignore_ascii_case(item.as_bytes()))
}

/// Tokens with bounded look-ahead, so that the whole search takes linear time.
#[derive(Clone, Copy)]
struct Cursor<'t, 'a>(&'t [Token<'a>]);

impl<'t, 'a> Cursor<'t, 'a> {
    fn at(self, index: usize) -> Option<Token<'a>> {
        self.0.get(index).copied()
    }

    fn skip(self, count: usize) -> Self {
        Self(self.0.get(count..).unwrap_or_default())
    }

    fn word(self, index: usize, list: &[&str]) -> bool {
        matches!(self.at(index), Some(Token::Word(word)) if is(word, list))
    }

    fn name(self, index: usize) -> bool {
        matches!(self.at(index), Some(Token::Word(_)))
    }

    /// Skips up to eight of the given tokens.
    fn skip_while(self, matches: impl Fn(Token<'a>) -> bool) -> Self {
        let count = self.0.iter().take(8).take_while(|t| matches(**t)).count();
        self.skip(count)
    }

    fn ends(self) -> bool {
        self.0.is_empty()
    }
}

fn is_injection(value: &[u8]) -> bool {
    if value.len() < 3 || value.iter().all(|b| b.is_ascii_alphanumeric()) {
        return false;
    }
    if has_operator_document(value) {
        return true;
    }
    let tokens = tokenize(value);
    let quotes = tokens
        .iter()
        .filter(|token| matches!(token, Token::Quote(b'\'' | b'"')))
        .count();
    let open_string = quotes % 2 == 1;
    if starts_condition(Cursor(&tokens)) || is_empty_comparison(&tokens) {
        return true;
    }
    let mut quotes_before = 0;
    (0..tokens.len()).any(|index| {
        let here = Cursor(&tokens[index..]);
        let before = index
            .checked_sub(1)
            .and_then(|index| tokens.get(index))
            .copied();
        match tokens[index] {
            Token::Quote(b'\'' | b'"') => {
                quotes_before += 1;
                let after = here.skip(1);
                // `' and name='x`: the application adds the quote that is missing at the end. In
                // `a="x" and b="y"` the quote before `and` ends a string of the value itself.
                let balanced = quotes_before % 2 == 1 && compares_string(after);
                leaves_string(after, open_string || balanced)
            }
            Token::Semicolon => is_statement(here.skip(1)),
            Token::Open => is_subquery(here.skip(1)),
            Token::Logic => is_literal_condition(here.skip(1)),
            Token::Word(word) => {
                // A query that is sent as a whole is a search for SQL, or a tool that runs it.
                (index == 0 && !is(word, &["select"]) && is_statement(here))
                    || is_dangerous_word(word, before, here.skip(1))
            }
            Token::Variable => false,
            _ => false,
        }
    })
}

/// Whether a comparison with a string follows soon.
fn compares_string(after: Cursor<'_, '_>) -> bool {
    after
        .0
        .windows(2)
        .take(8)
        .any(|pair| matches!(pair, [Token::Compare, Token::Quote(_)]))
}

/// What follows a quote that closes the string of the application.
fn leaves_string(after: Cursor<'_, '_>, open_string: bool) -> bool {
    let rest = after.skip_while(|token| token == Token::Close);
    match rest.at(0) {
        Some(Token::Cut) => open_string && rest.skip(1).0.len() <= 4,
        Some(Token::Semicolon) => {
            let next = rest.skip(1);
            is_statement(next) || (open_string && next.at(0) == Some(Token::Cut))
        }
        Some(Token::Logic) => is_condition(rest.skip(1), open_string),
        Some(Token::Word(word)) if is(word, &["or", "and", "xor", "having", "where"]) => {
            is_condition(rest.skip(1), open_string)
        }
        Some(Token::Word(word)) if is(word, &["order", "group"]) => {
            rest.word(1, &["by"]) && matches!(rest.at(2), Some(Token::Number | Token::Open))
        }
        Some(Token::Word(word)) if is(word, &["limit", "offset"]) => {
            open_string && rest.at(1) == Some(Token::Number)
        }
        // `'+(select …)+'`, `'-sleep(5)-'`, `'||utl_http.request(…)||'`
        Some(Token::Operator(_)) => {
            let next = rest
                .skip(1)
                .skip_while(|token| matches!(token, Token::Operator(_) | Token::Open));
            if next.word(0, &["select", "case"]) {
                return next.at(1).is_some();
            }
            // A call, after which the string of the application goes on.
            matches!(next.at(0), Some(Token::Word(word)) if is_function(word))
                && next.at(1) == Some(Token::Open)
                && operand(next).is_some_and(|(_, rest)| match rest.at(0) {
                    None => open_string,
                    Some(token) => matches!(
                        token,
                        Token::Operator(_)
                            | Token::Quote(_)
                            | Token::Logic
                            | Token::Cut
                            | Token::Close
                            | Token::Compare
                    ),
                })
        }
        _ => false,
    }
}

/// A condition after `or` or `and`. `loose` accepts names, since the value already left a string.
fn is_condition(start: Cursor<'_, '_>, loose: bool) -> bool {
    let start = start.skip_while(|token| match token {
        Token::Open | Token::Operator(b'!' | b'-' | b'+' | b'~') => true,
        Token::Word(word) => is(word, &["not", "binary"]),
        _ => false,
    });
    if start.word(0, &["exists", "select"]) {
        return start.at(1).is_some();
    }
    let Some((literal, rest)) = operand(start) else {
        return false;
    };
    let rest = rest.skip_while(|token| token == Token::Close);
    let compared = match rest.at(0) {
        Some(Token::Compare) => Some(rest.skip(1)),
        Some(Token::Word(word)) if is(word, &["is", "between", "in", "not"]) => Some(rest.skip(1)),
        _ => None,
    };
    match compared {
        Some(right) => {
            if loose {
                return true;
            }
            let right = right.skip_while(|token| {
                matches!(
                    token,
                    Token::Open | Token::Compare | Token::Operator(b'-' | b'+')
                )
            });
            literal
                && operand(right).is_some_and(|(literal, rest)| literal && continues_query(rest))
        }
        // `or 1`, `or true#`, `or 1) --`
        None if matches!(start.at(0), Some(Token::Quote(_))) => {
            // `"cats" or "dogs"` is a search, unless the rest of the query is hidden.
            loose && rest.at(0) == Some(Token::Cut)
        }
        None => {
            literal
                && loose
                && (matches!(
                    rest.at(0),
                    None | Some(Token::Cut | Token::Semicolon | Token::Logic)
                ) || (rest.word(0, &["limit", "union"]) && rest.at(1).is_some()))
        }
    }
}

fn is_literal_condition(start: Cursor<'_, '_>) -> bool {
    is_condition(start, false)
}

/// Whether a query could go on like this after a condition. "1=1 is always true" is a sentence.
fn continues_query(rest: Cursor<'_, '_>) -> bool {
    match rest.at(0) {
        None => true,
        Some(Token::Word(word)) => is(
            word,
            &[
                "and",
                "or",
                "xor",
                "union",
                "order",
                "group",
                "having",
                "limit",
                "offset",
                "then",
                "waitfor",
                "procedure",
                "into",
                "rlike",
                "for",
                "else",
                "end",
            ],
        ),
        Some(Token::Comma | Token::Other | Token::Dot | Token::Number | Token::Variable) => false,
        Some(_) => true,
    }
}

/// Reads a value. Returns whether it is a literal or a known function, and what follows.
fn operand<'t, 'a>(start: Cursor<'t, 'a>) -> Option<(bool, Cursor<'t, 'a>)> {
    match start.at(0)? {
        Token::Number | Token::Variable => Some((true, start.skip(1))),
        Token::Quote(quote) => {
            // An empty or short string; the closing quote may be left to the application.
            let length = start
                .skip(1)
                .0
                .iter()
                .take(8)
                .position(|token| *token == Token::Quote(quote));
            match length {
                Some(length) => Some((true, start.skip(length + 2))),
                None if start.0.len() <= 3 => Some((true, Cursor(&[]))),
                None => None,
            }
        }
        Token::Word(word) => {
            let literal = is(word, &["true", "false", "null"]);
            if start.at(1) != Some(Token::Open) {
                // `table.column`
                let rest = if start.at(1) == Some(Token::Dot) {
                    3
                } else {
                    1
                };
                return Some((literal, start.skip(rest)));
            }
            let mut depth = 0u32;
            for (index, token) in start.0.iter().enumerate().take(64) {
                match token {
                    Token::Open => depth += 1,
                    Token::Close => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            return Some((is_function(word), start.skip(index + 1)));
                        }
                    }
                    _ => {}
                }
            }
            is_function(word).then_some((true, Cursor(&[])))
        }
        _ => None,
    }
}

/// `1 or 1=1`, `1) and sleep(5)`, `admin or 1=1`: the application did not use quotes.
fn starts_condition(start: Cursor<'_, '_>) -> bool {
    let sign = usize::from(matches!(start.at(0), Some(Token::Operator(b'-'))));
    let start = start.skip(sign);
    if !matches!(
        start.at(0),
        Some(Token::Number | Token::Word(_) | Token::Close)
    ) {
        return false;
    }
    let number = start.at(0) == Some(Token::Number);
    let rest = start.skip(1).skip_while(|token| token == Token::Close);
    if number && rest.word(0, &["order", "group"]) && rest.word(1, &["by"]) {
        return rest.at(2) == Some(Token::Number);
    }
    let logic = matches!(rest.at(0), Some(Token::Logic))
        || rest.word(0, &["or", "and", "xor", "having", "rlike", "div"]);
    if !logic {
        return number
            && matches!(rest.at(0), Some(Token::Semicolon))
            && rest.at(1) == Some(Token::Cut);
    }
    let condition = rest.skip(1);
    is_condition(condition, false)
        || (number && (condition.word(0, &["exists"]) || condition.0.starts_with(&[Token::Open])))
            && condition
                .0
                .iter()
                .take(8)
                .any(|token| matches!(token, Token::Word(word) if is(word, &["select", "case"])))
}

/// `'='`, `'-'` and similar: the string of the application is compared with an empty one.
fn is_empty_comparison(tokens: &[Token<'_>]) -> bool {
    let tokens = match tokens {
        [Token::Word(_) | Token::Number, rest @ ..] => rest,
        all => all,
    };
    match tokens {
        [Token::Quote(open), middle, Token::Quote(close), rest @ ..] => {
            open == close
                && rest.len() <= 6
                && matches!(
                    middle,
                    Token::Compare
                        | Token::Logic
                        | Token::Operator(b'-' | b'+' | b'*' | b'^' | b'|')
                )
        }
        _ => false,
    }
}

/// The start of a statement that would do something on its own.
fn is_statement(start: Cursor<'_, '_>) -> bool {
    let Some(Token::Word(word)) = start.at(0) else {
        return false;
    };
    let ends = |index: usize| {
        matches!(
            start.at(index),
            None | Some(Token::Semicolon | Token::Cut | Token::Quote(_) | Token::Open)
        )
    };
    match word.to_ascii_lowercase().as_slice() {
        b"select" => is_select(start.skip(1)),
        b"insert" | b"replace" => start.word(1, &["into"]) && start.name(2),
        b"delete" => {
            start.word(1, &["from"])
                && start.name(2)
                && (ends(3) || start.word(3, &["where", "limit"]))
        }
        b"update" => {
            start.name(1)
                && start.word(2, &["set"])
                && start.name(3)
                && start.at(4) == Some(Token::Compare)
        }
        b"create" if start.word(1, &["or"]) && start.word(2, &["replace"]) => {
            start.word(3, &["function", "procedure", "view", "trigger"]) && start.name(4)
        }
        b"drop" | b"truncate" | b"create" | b"alter" => {
            let object = start.word(
                1,
                &[
                    "table",
                    "database",
                    "schema",
                    "user",
                    "view",
                    "function",
                    "procedure",
                    "trigger",
                    "login",
                    "index",
                    "column",
                ],
            );
            let named = start.name(2) || matches!(start.at(2), Some(Token::Quote(_)));
            let removes = is(word, &["drop", "truncate"]);
            let continues = matches!(start.at(3), Some(Token::Dot | Token::Comma | Token::Open))
                || start.word(
                    3,
                    &[
                        "exists",
                        "cascade",
                        "add",
                        "drop",
                        "identified",
                        "with",
                        "as",
                        "returns",
                    ],
                );
            object && named && (continues || (removes && ends(3)))
        }
        b"exec" | b"execute" => {
            start.at(1) == Some(Token::Open)
                || matches!(start.at(1), Some(Token::Variable))
                || matches!(start.at(1), Some(Token::Word(name)) if {
                    let name = name.to_ascii_lowercase();
                    name.starts_with(b"xp_") || name.starts_with(b"sp_") || name == b"master"
                })
        }
        b"declare" => start.at(1) == Some(Token::Variable),
        b"shutdown" => {
            matches!(start.at(1), None | Some(Token::Semicolon | Token::Cut))
                || start.word(1, &["with"])
        }
        b"waitfor" => start.word(1, &["delay", "time"]),
        // `copy (select …) to program '…'` runs a command in PostgreSQL.
        b"copy" => start.0.windows(2).take(64).any(|pair| {
            matches!(pair, [Token::Word(first), Token::Word(second)]
                if is(first, &["to", "from"]) && is(second, &["program"]))
        }),
        b"begin" => start.word(1, &["dbms_lock", "execute"]),
        _ => false,
    }
}

/// What follows `select`: a list of columns, and evidence that it is not a sentence.
fn is_select(start: Cursor<'_, '_>) -> bool {
    let start = start.skip_while(
        |token| matches!(token, Token::Word(word) if is(word, &["distinct", "all", "top"])),
    );
    match start.at(0) {
        Some(Token::Variable) => return true,
        Some(Token::Number | Token::Quote(_)) => {
            return matches!(
                start.at(1),
                None | Some(Token::Comma | Token::Cut | Token::Semicolon | Token::Compare)
            ) || start.word(1, &["from", "where"]);
        }
        Some(Token::Open) => return start.word(1, &["select", "case"]),
        Some(Token::Operator(b'*')) => return start.word(1, &["from"]),
        Some(Token::Word(word)) if start.at(1) == Some(Token::Open) => return is_function(word),
        Some(Token::Word(word)) if is(word, &["case"]) => return start.word(1, &["when"]),
        _ => {}
    }
    // `name, users.email from users`: every item must be a plain column.
    let mut rest = start;
    let mut several = false;
    for _ in 0..32 {
        if !rest.name(0) {
            return false;
        }
        rest = rest.skip(1);
        while rest.at(0) == Some(Token::Dot) {
            several = true;
            rest = rest.skip(2);
        }
        if rest.word(0, &["as"]) {
            rest = rest.skip(2);
        }
        if rest.at(0) == Some(Token::Comma) {
            several = true;
            rest = rest.skip(1);
            continue;
        }
        break;
    }
    if !rest.word(0, &["from"]) || !(rest.name(1) || matches!(rest.at(1), Some(Token::Quote(_)))) {
        return false;
    }
    let table = rest.skip(2);
    let table = if table.at(0) == Some(Token::Dot) {
        table.skip(2)
    } else {
        table
    };
    let sql_follows = table.word(
        0,
        &[
            "where", "limit", "union", "order", "group", "having", "join",
        ],
    ) || matches!(
        table.at(0),
        Some(Token::Cut | Token::Semicolon | Token::Close)
    );
    sql_follows || (several && table.ends())
}

/// What follows an opening parenthesis.
fn is_subquery(start: Cursor<'_, '_>) -> bool {
    let start = start.skip_while(|token| token == Token::Open);
    start.word(0, &["select"]) && is_select(start.skip(1))
}

fn is_dangerous_word(word: &[u8], before: Option<Token<'_>>, after: Cursor<'_, '_>) -> bool {
    let lower = word.to_ascii_lowercase();
    let called = after.at(0) == Some(Token::Open);
    match lower.as_slice() {
        b"union" => {
            let rest = after.skip_while(|token| match token {
                Token::Open => true,
                Token::Word(word) => is(word, &["all", "distinct"]),
                _ => false,
            });
            rest.word(0, &["select"]) && is_union_list(rest.skip(1))
                || rest.word(0, &["values"]) && rest.at(1) == Some(Token::Open)
        }
        b"or" | b"and" | b"xor" => is_literal_condition(after),
        b"sleep" => {
            called
                && !matches!(before, Some(Token::Dot))
                && matches!(
                    after.at(1),
                    Some(Token::Number | Token::Open | Token::Quote(_))
                )
        }
        b"benchmark" => {
            called && after.at(1) == Some(Token::Number) && after.at(2) == Some(Token::Comma)
        }
        b"randomblob" | b"zeroblob" | b"generate_series" => {
            called && after.at(1) == Some(Token::Number)
        }
        b"pg_sleep" | b"load_file" | b"extractvalue" | b"updatexml" | b"xp_cmdshell"
        | b"xp_dirtree" | b"xp_regread" | b"sp_oacreate" | b"sp_executesql" | b"sp_makewebtask"
        | b"load_extension" | b"xmltype" | b"utl_inaddr" | b"pg_read_file" | b"lo_import"
        | b"group_concat" | b"sys_context" => {
            called || matches!(after.at(0), Some(Token::Quote(_) | Token::Dot))
        }
        b"dbms_pipe" | b"dbms_lock" | b"utl_http" | b"utl_file" | b"dbms_ldap" | b"dbms_xmlgen" => {
            after.at(0) == Some(Token::Dot)
        }
        b"information_schema" | b"pg_catalog" | b"performance_schema" => {
            after.at(0) == Some(Token::Dot)
        }
        b"waitfor" => {
            after.word(0, &["delay"])
                && matches!(after.at(1), Some(Token::Quote(_) | Token::Variable))
        }
        b"into" => {
            after.word(0, &["outfile", "dumpfile"])
                && matches!(after.at(1), Some(Token::Quote(_) | Token::Number))
        }
        b"procedure" => after.word(0, &["analyse"]) && after.at(1) == Some(Token::Open),
        b"load" => after.word(0, &["data"]) && after.word(2, &["infile"]),
        b"case" => {
            after.word(0, &["when"])
                && after
                    .0
                    .iter()
                    .take(24)
                    .any(|token| matches!(token, Token::Word(word) if is(word, &["then"])))
                && is_condition(after.skip(1), false)
        }
        b"having" => is_literal_condition(after),
        _ => false,
    }
}

/// What follows `union select`. "The union select committee" is not a list of columns.
fn is_union_list(start: Cursor<'_, '_>) -> bool {
    match start.at(0) {
        None | Some(Token::Comma | Token::Other | Token::Dot) => false,
        Some(Token::Quote(_)) => !matches!(start.at(1), None | Some(Token::Comma)),
        Some(Token::Word(word)) => {
            is(word, &["null", "case", "distinct"])
                || matches!(
                    start.at(1),
                    Some(Token::Comma | Token::Open | Token::Dot | Token::Cut | Token::Logic)
                )
                || start.word(1, &["from"])
        }
        Some(_) => true,
    }
}

/// Functions that attacks use to read or compare data.
fn is_function(word: &[u8]) -> bool {
    is(
        word,
        &[
            "ascii",
            "ord",
            "substr",
            "substring",
            "mid",
            "left",
            "right",
            "length",
            "len",
            "char",
            "chr",
            "concat",
            "concat_ws",
            "group_concat",
            "count",
            "sleep",
            "benchmark",
            "pg_sleep",
            "if",
            "ifnull",
            "isnull",
            "nullif",
            "coalesce",
            "cast",
            "convert",
            "hex",
            "unhex",
            "version",
            "user",
            "current_user",
            "session_user",
            "system_user",
            "database",
            "db_name",
            "schema",
            "load_file",
            "md5",
            "sha1",
            "row_count",
            "elt",
            "make_set",
            "extractvalue",
            "updatexml",
            "exp",
            "floor",
            "rand",
            "sqlite_version",
            "instr",
            "locate",
            "strcmp",
            "lower",
            "upper",
            "exists",
            "hostname",
            "xmlelement",
            "iif",
        ],
    )
}

const OPERATORS: [&str; 14] = [
    "$ne", "$gt", "$gte", "$lt", "$lte", "$in", "$nin", "$eq", "$or", "$and", "$not", "$regex",
    "$where", "$exists",
];

/// `user[$ne]=1` in a form, or `{"user": {"$ne": 1}}` in JSON.
fn has_operator_name(name: &str) -> bool {
    name.split(['.', '[', ']'])
        .any(|part| OPERATORS.iter().any(|item| part.eq_ignore_ascii_case(item)))
}

/// A MongoDB condition written out in a value, such as `{"$gt": ""}`.
fn has_operator_document(value: &[u8]) -> bool {
    memchr::memchr_iter(b'$', value).any(|index| {
        let length = 1 + word(&value[index + 1..]);
        let name = &value[index..index + length];
        let before = value[..index].trim_ascii_end();
        let before = before
            .strip_suffix(b"\"")
            .or(before.strip_suffix(b"'"))
            .unwrap_or(before);
        let after = value[index + length..].trim_ascii_start();
        let after = after
            .strip_prefix(b"\"")
            .or(after.strip_prefix(b"'"))
            .unwrap_or(after);
        is(name, &OPERATORS)
            && matches!(before.trim_ascii_end().last(), Some(b'{' | b','))
            && after.trim_ascii_start().first() == Some(&b':')
    })
}

#[cfg(test)]
mod tests {
    use rakitra_engine::Request;

    use super::*;
    use crate::testing::{check, request};

    #[test]
    fn detects_injection() {
        check(
            &SqlInjection,
            true,
            &[
                "' or 1=1--",
                "' or '1'='1",
                "' OR 'x'='x' #",
                "\" or \"\"=\"",
                "admin'--",
                "admin' #",
                "admin'/*",
                "1' or 1#",
                "') or ('a'='a",
                "1 or 1=1",
                "1or 1=1",
                "-1 or 2>1",
                "1) or (1=1",
                "1' and '1'='2",
                "1 AND ascii(substr((select user()),1,1))>64",
                "1' && 1=1 -- -",
                "' || 1=1 --",
                "x' and userid is null; --",
                "' and email like '%a%",
                "1 union select 1,2,3",
                "' UNION ALL SELECT null,null--",
                "1/**/union/**/select/**/password/**/from/**/users",
                "1 /*!50000union*/ /*!50000select*/ 1,2",
                "-1 union(select(1),2)",
                "1; drop table users--",
                "'; DROP TABLE users; --",
                "1; exec xp_cmdshell 'dir'",
                "'; exec master..xp_cmdshell 'ping 10.0.0.1'--",
                "1; waitfor delay '0:0:5'--",
                "1' waitfor delay '0:0:5'--",
                "1 and sleep(5)",
                "1' and (select * from (select(sleep(5)))a)-- -",
                "'+(select 1)+'",
                "1 and benchmark(1000000,md5(1))",
                "1; select pg_sleep(5)",
                "1' order by 10--",
                "1 order by 3",
                "1' group by 1 having 1=1--",
                "' and extractvalue(1,concat(0x7e,version()))--",
                "copy (select '') to program 'nslookup x'",
                "create or replace function f() returns void as $$ begin end $$",
                "' or 1 limit 1 --",
                "x' union select name || ':' || password from users",
                "(select password from users where id=1)",
                "1 and (select count(*) from information_schema.tables)>0",
                "' into outfile '/var/www/x.php'--",
                "'='",
                "'-'",
                "x' or name() = 'a' or 'x'='y",
                "case when 1=1 then 1 else 2 end",
                "1\u{a0}or\u{a0}1=1",
                "{\"$gt\": \"\"}",
                "{ $ne: 1 }",
                "' || 'a'=='a",
            ],
        );
    }

    #[test]
    fn accepts_ordinary_text() {
        check(
            &SqlInjection,
            false,
            &[
                "O'Brien",
                "select * from users",
                "select name, email from users where id = 1",
                "1 and 1=1 is a basic operation",
                "what does \u{201c}and 1=1\u{ff0c}and 1=2\u{201d} mean",
                "title=\"sql\" && product=\"x\" || author==\"y\"",
                "how to use union select",
                "[\"union select\",\"x\"]",
                "'left' / ascii (art)",
                "don't stop and think",
                "it's 5 or 6 o'clock",
                "rock 'n' roll and 'soul'",
                "\"cats\" or \"dogs\"",
                "'red' and 'blue'",
                "select a product from the list",
                "Please select one from below",
                "drop table reservations are open",
                "the student union select committee",
                "union square",
                "order by 5pm",
                "group by color",
                "black and white",
                "salt & pepper",
                "1 or 2 people",
                "2 and 3 bedroom houses",
                "size 10 or 12",
                "C# and F#",
                "title -- subtitle",
                "a--b",
                "-----",
                "price <= 100 and in stock",
                "you're #1",
                "color: '#fff'",
                "insert coin",
                "update your profile",
                "delete from my list please",
                "create user guide",
                "where are you from",
                "{\"name\":\"x\",\"items\":[1,2]}",
                "{\"$schema\":\"http://json-schema.org\"}",
                "price in $or",
                "a=1&b=2",
                "time.sleep(5)",
                "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko)",
                "\"Not/A)Brand\";v=\"8\", \"Chromium\";v=\"126\"",
                "text/html,application/xhtml+xml;q=0.9,*/*;q=0.8",
                "2024-01-01 10:00:00",
                "in case when needed",
                "<a href=\"/x\" class='y'>it's here</a>",
                "He said \"yes\" and \"no\"; then left",
                "(select all that apply)",
                "Jl. Ma'ruf No. 5, RT 1/RW 2",
            ],
        );
    }

    #[test]
    fn detects_operators_in_names() {
        let form = Request {
            path: b"/login",
            query: Some(b"user=a&password[$ne]=1"),
            ..Request::default()
        };
        assert!(request(&SqlInjection, &form));
        let json = Request {
            path: b"/login",
            body: br#"{"user":{"$gt":""}}"#,
            ..Request::default()
        };
        assert!(request(&SqlInjection, &json));
        let plain = Request {
            path: b"/login",
            query: Some(b"filter[in]=1&sort[$]=2"),
            ..Request::default()
        };
        assert!(!request(&SqlInjection, &plain));
    }
}
