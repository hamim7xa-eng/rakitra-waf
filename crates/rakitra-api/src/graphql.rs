// SPDX-License-Identifier: AGPL-3.0-only
//! Limits on GraphQL queries (EZ-12): depth, complexity, batches and introspection.

use std::collections::HashMap;

use rakitra_engine::{Detector, Inspection, Match, Source};
use serde_json::Value;

use crate::found;

/// Queries longer than this many tokens are refused without being read further.
const MOST_TOKENS: usize = 50_000;

#[derive(Debug, Clone, Copy)]
pub struct GraphQlLimits {
    pub depth: u32,
    pub complexity: u64,
    pub batch: u32,
    pub introspection: bool,
}

pub struct GraphQl {
    /// A path, or the start of one when it ends with `*`.
    pub path: String,
    pub limits: GraphQlLimits,
}

impl Detector for GraphQl {
    fn inspect(&self, input: &Inspection<'_>) -> Result<Option<Match>, String> {
        let request = input.request;
        let fits = match self.path.strip_suffix('*') {
            Some(start) => request.path.starts_with(start.as_bytes()),
            None => request.path == self.path.as_bytes(),
        };
        if !fits {
            return Ok(None);
        }
        let mut operations = Vec::new();
        // Page sizes may be given as variables, beside the query.
        let mut variables = Variables::new();
        for field in input.fields.iter().filter(|field| {
            field.location.source == Source::Query && field.location.name == "variables"
        }) {
            if let Ok(value) = serde_json::from_slice(field.value()) {
                sizes(&value, &mut variables);
            }
        }
        // Servers also take the query from the address of a POST, so it is read for any method,
        // and every time it is given.
        operations.extend(
            input
                .fields
                .iter()
                .filter(|field| {
                    field.location.source == Source::Query && field.location.name == "query"
                })
                .map(|field| String::from_utf8_lossy(field.value()).into_owned()),
        );
        if request.method != "GET" && !request.body.is_empty() {
            let graphql = request.header("content-type").is_some_and(|kind| {
                // Not `application/graphql+json`, which is JSON.
                let kind = kind.split(|b| *b == b';').next().unwrap_or_default();
                kind.trim_ascii()
                    .eq_ignore_ascii_case(b"application/graphql")
            });
            if graphql {
                operations.push(String::from_utf8_lossy(request.body).into_owned());
            } else {
                let Ok(body) = serde_json::from_slice::<Value>(request.body) else {
                    return Ok(found(Source::Body, "format"));
                };
                let list = match body {
                    Value::Array(list) => list,
                    single => vec![single],
                };
                if list.len() > self.limits.batch as usize {
                    return Ok(found(Source::Body, "batch"));
                }
                for item in &list {
                    if let Some(value) = item.get("variables") {
                        sizes(value, &mut variables);
                    }
                }
                operations.extend(
                    list.iter()
                        .filter_map(|item| item.get("query")?.as_str().map(str::to_owned)),
                );
            }
        }
        for query in operations {
            input.check_time()?;
            if let Some(problem) = self.check(&query, &variables) {
                return Ok(found(Source::Body, problem));
            }
        }
        Ok(None)
    }
}

impl GraphQl {
    /// What is too much about a query.
    fn check(&self, query: &str, variables: &Variables) -> Option<&'static str> {
        let tokens = tokens(query);
        if tokens.len() > MOST_TOKENS {
            return Some("complexity");
        }
        let document = Parser {
            tokens: &tokens,
            at: 0,
            nesting: 0,
            // What is given with the request, or else what the query itself defaults to.
            variables: variables.clone(),
        }
        .document();
        let Some(document) = document else {
            return Some("format");
        };
        if !self.limits.introspection
            && tokens
                .iter()
                .any(|token| matches!(token, Token::Name("__schema" | "__type")))
        {
            return Some("introspection");
        }
        let mut measured = HashMap::new();
        for operation in &document.operations {
            let Some((depth, cost)) = measure(
                operation,
                &document.fragments,
                &mut measured,
                &mut Vec::new(),
            ) else {
                return Some("cycle");
            };
            if depth > self.limits.depth {
                return Some("depth");
            }
            if cost > self.limits.complexity {
                return Some("complexity");
            }
        }
        None
    }
}

/// The largest number each variable may stand for.
type Variables = HashMap<String, u64>;

fn sizes(value: &Value, into: &mut Variables) {
    // Some clients send the variables as text holding JSON.
    let parsed;
    let value = match value.as_str() {
        Some(text) => {
            parsed = serde_json::from_str(text).unwrap_or(Value::Null);
            &parsed
        }
        None => value,
    };
    for (name, value) in value.as_object().into_iter().flatten() {
        let number = value
            .as_u64()
            .or_else(|| value.as_f64().map(|number| number as u64))
            .or_else(|| value.as_str()?.parse().ok());
        if let Some(number) = number {
            let known = into.entry(name.clone()).or_default();
            *known = (*known).max(number);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Token<'a> {
    Name(&'a str),
    Number(u64),
    Spread,
    Punct(u8),
    Text,
}

fn tokens(query: &str) -> Vec<Token<'_>> {
    let bytes = query.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() && found.len() <= MOST_TOKENS {
        let byte = bytes[at];
        let start = at;
        at += 1;
        match byte {
            b'#' => {
                while at < bytes.len() && bytes[at] != b'\n' {
                    at += 1;
                }
            }
            b'"' => {
                let block = bytes[start..].starts_with(b"\"\"\"");
                if block {
                    at = start + 3;
                    while at < bytes.len() && !bytes[at..].starts_with(b"\"\"\"") {
                        at += 1;
                    }
                    at += 3;
                } else {
                    while at < bytes.len() && bytes[at] != b'"' {
                        at += 1 + usize::from(bytes[at] == b'\\');
                    }
                    at += 1;
                }
                found.push(Token::Text);
            }
            b'.' if bytes[start..].starts_with(b"...") => {
                at = start + 3;
                found.push(Token::Spread);
            }
            _ if byte.is_ascii_alphabetic() || byte == b'_' => {
                while at < bytes.len() && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'_') {
                    at += 1;
                }
                found.push(Token::Name(&query[start..at]));
            }
            _ if byte.is_ascii_digit() || byte == b'-' => {
                while at < bytes.len()
                    && (bytes[at].is_ascii_digit() || b".eE+-".contains(&bytes[at]))
                {
                    at += 1;
                }
                found.push(Token::Number(query[start..at].parse().unwrap_or(1)));
            }
            b'{' | b'}' | b'(' | b')' | b'[' | b']' | b':' | b'@' | b'$' | b'!' | b'=' | b'|'
            | b'&' => found.push(Token::Punct(byte)),
            _ => {}
        }
    }
    found
}

enum Selection<'a> {
    Field {
        /// The largest of `first`, `last` and `limit`.
        many: u64,
        inside: Vec<Selection<'a>>,
    },
    Inline(Vec<Selection<'a>>),
    Spread(&'a str),
}

struct Document<'a> {
    operations: Vec<Vec<Selection<'a>>>,
    fragments: HashMap<&'a str, Vec<Selection<'a>>>,
}

struct Parser<'t, 'a> {
    tokens: &'t [Token<'a>],
    at: usize,
    nesting: u32,
    variables: Variables,
}

/// Deeper queries are not read at all.
const MOST_NESTING: u32 = 100;

impl<'a> Parser<'_, 'a> {
    fn next(&mut self) -> Option<Token<'a>> {
        let token = self.tokens.get(self.at).copied();
        self.at += 1;
        token
    }

    fn peek(&self) -> Option<Token<'a>> {
        self.tokens.get(self.at).copied()
    }

    fn eat(&mut self, punct: u8) -> bool {
        let fits = self.peek() == Some(Token::Punct(punct));
        self.at += usize::from(fits);
        fits
    }

    fn document(mut self) -> Option<Document<'a>> {
        let mut document = Document {
            operations: Vec::new(),
            fragments: HashMap::new(),
        };
        while let Some(token) = self.peek() {
            if token == Token::Name("fragment") {
                self.at += 1;
                let Some(Token::Name(name)) = self.next() else {
                    return None;
                };
                self.skip_to_selections()?;
                document.fragments.insert(name, self.selections()?);
            } else {
                self.skip_to_selections()?;
                document.operations.push(self.selections()?);
            }
        }
        Some(document)
    }

    /// Skips names, variable definitions and directives before `{`.
    fn skip_to_selections(&mut self) -> Option<()> {
        let mut round = 0u32;
        let mut declared = None;
        loop {
            match self.peek()? {
                Token::Punct(b'$') => {
                    if let Some(Token::Name(name)) = self.tokens.get(self.at + 1) {
                        declared = Some(*name);
                    }
                }
                Token::Punct(b'=') => {
                    if let (Some(name), Some(Token::Number(number))) =
                        (declared, self.tokens.get(self.at + 1))
                    {
                        self.variables.entry(name.to_owned()).or_insert(*number);
                    }
                }
                Token::Punct(b'{') if round == 0 => return Some(()),
                Token::Punct(b'(') => round += 1,
                Token::Punct(b')') => round = round.checked_sub(1)?,
                _ => {}
            }
            self.at += 1;
        }
    }

    fn selections(&mut self) -> Option<Vec<Selection<'a>>> {
        self.nesting += 1;
        if self.nesting > MOST_NESTING || !self.eat(b'{') {
            return None;
        }
        let mut list = Vec::new();
        while !self.eat(b'}') {
            match self.next()? {
                Token::Spread => match self.peek()? {
                    Token::Name(name) if name != "on" => {
                        self.at += 1;
                        self.directives()?;
                        list.push(Selection::Spread(name));
                    }
                    _ => {
                        self.skip_to_selections()?;
                        list.push(Selection::Inline(self.selections()?));
                    }
                },
                Token::Name(_) => {
                    if self.eat(b':') {
                        self.next()?;
                    }
                    let many = self.arguments()?;
                    self.directives()?;
                    let inside = if self.peek() == Some(Token::Punct(b'{')) {
                        self.selections()?
                    } else {
                        Vec::new()
                    };
                    list.push(Selection::Field { many, inside });
                }
                _ => return None,
            }
        }
        self.nesting -= 1;
        Some(list)
    }

    fn arguments(&mut self) -> Option<u64> {
        let mut many = 1;
        if !self.eat(b'(') {
            return Some(many);
        }
        let mut round = 1u32;
        let mut paging = false;
        while round > 0 {
            match self.next()? {
                Token::Punct(b'(') => round += 1,
                Token::Punct(b')') => round -= 1,
                Token::Name(name) => {
                    paging = matches!(name, "first" | "last" | "limit") || paging;
                }
                Token::Number(number) if paging => {
                    many = many.max(number);
                    paging = false;
                }
                Token::Punct(b':') => {}
                Token::Punct(b'$') => {
                    let Some(Token::Name(name)) = self.next() else {
                        return None;
                    };
                    if paging {
                        many = many.max(self.variables.get(name).copied().unwrap_or(1));
                        paging = false;
                    }
                }
                _ => paging = false,
            }
        }
        Some(many)
    }

    fn directives(&mut self) -> Option<()> {
        while self.eat(b'@') {
            self.next()?;
            self.arguments()?;
        }
        Some(())
    }
}

/// Depth and cost of a selection. A fragment that includes itself fails.
fn measure<'a>(
    selections: &[Selection<'a>],
    fragments: &HashMap<&'a str, Vec<Selection<'a>>>,
    measured: &mut HashMap<&'a str, (u32, u64)>,
    open: &mut Vec<&'a str>,
) -> Option<(u32, u64)> {
    let mut depth = 0;
    let mut cost = 0u64;
    for selection in selections {
        let (inner_depth, inner_cost) = match selection {
            Selection::Field { many, inside } => {
                let (inner_depth, inner_cost) = measure(inside, fragments, measured, open)?;
                let cost = many.saturating_mul(inner_cost).saturating_add(1);
                (inner_depth + 1, cost)
            }
            Selection::Inline(inside) => measure(inside, fragments, measured, open)?,
            Selection::Spread(name) => match measured.get(name) {
                Some(known) => *known,
                None => {
                    if open.contains(name) || open.len() >= MOST_NESTING as usize {
                        return None;
                    }
                    open.push(name);
                    let empty = Vec::new();
                    let inside = fragments.get(name).unwrap_or(&empty);
                    let known = measure(inside, fragments, measured, open)?;
                    open.pop();
                    measured.insert(name, known);
                    known
                }
            },
        };
        depth = depth.max(inner_depth);
        cost = cost.saturating_add(inner_cost);
    }
    Some((depth, cost))
}
