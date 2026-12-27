// SPDX-License-Identifier: AGPL-3.0-only
//! Learns what an application is asked for, from requests it answered successfully, and writes
//! it as an OpenAPI document that a person can check before it is enforced (EZ-10).
//!
//! Only names and types are kept, never values.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use serde_json::{Map, Value, json};

/// Beyond these, what is new is not learned.
const MOST_ROUTES: usize = 1000;
const MOST_NAMES: usize = 200;
const MOST_DEPTH: usize = 8;

#[derive(Default)]
struct Shape {
    kinds: BTreeSet<&'static str>,
    properties: BTreeMap<String, Shape>,
    items: Option<Box<Shape>>,
    /// How often an object was seen, and each property in it.
    objects: u64,
    seen: u64,
}

impl Shape {
    fn add(&mut self, value: &Value, depth: usize) {
        self.seen += 1;
        self.kinds.insert(kind(value));
        if depth >= MOST_DEPTH {
            return;
        }
        match value {
            Value::Object(map) => {
                self.objects += 1;
                for (name, value) in map {
                    if self.properties.len() < MOST_NAMES || self.properties.contains_key(name) {
                        self.properties
                            .entry(name.clone())
                            .or_default()
                            .add(value, depth + 1);
                    }
                }
            }
            Value::Array(list) => {
                let items = self.items.get_or_insert_default();
                for value in list.iter().take(MOST_NAMES) {
                    items.add(value, depth + 1);
                }
            }
            _ => {}
        }
    }

    fn schema(&self) -> Value {
        let mut schema = Map::new();
        let kinds: Vec<&str> = self
            .kinds
            .iter()
            .copied()
            .filter(|k| *k != "null")
            .collect();
        if self.kinds.contains("null") {
            schema.insert("nullable".into(), true.into());
        }
        // Mixed types are left open, except whole and other numbers.
        match kinds.as_slice() {
            [single] => {
                schema.insert("type".into(), (*single).into());
            }
            ["integer", "number"] => {
                schema.insert("type".into(), "number".into());
            }
            _ => {}
        }
        if !self.properties.is_empty() {
            let properties: Map<String, Value> = self
                .properties
                .iter()
                .map(|(name, shape)| (name.clone(), shape.schema()))
                .collect();
            schema.insert("properties".into(), properties.into());
            let required: Vec<&String> = self
                .properties
                .iter()
                .filter(|(_, shape)| shape.seen >= self.objects)
                .map(|(name, _)| name)
                .collect();
            if !required.is_empty() {
                schema.insert("required".into(), json!(required));
            }
        }
        if let Some(items) = &self.items {
            schema.insert("items".into(), items.schema());
        }
        schema.into()
    }
}

fn kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(number) if number.is_i64() || number.is_u64() => "integer",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

#[derive(Default)]
struct Operation {
    requests: u64,
    query: BTreeMap<String, Parameter>,
    body: Option<Shape>,
    bodies: u64,
}

#[derive(Default)]
struct Parameter {
    seen: u64,
    number: bool,
}

#[derive(Default)]
pub struct Learner {
    /// By path template, then method.
    routes: Mutex<BTreeMap<String, BTreeMap<String, Operation>>>,
}

impl Learner {
    /// Adds one request. `body` is empty unless it is JSON.
    pub fn observe(&self, method: &str, path: &str, query: &[u8], body: &[u8]) {
        let template = template(path);
        let Ok(mut routes) = self.routes.lock() else {
            return;
        };
        if routes.len() >= MOST_ROUTES && !routes.contains_key(&template) {
            return;
        }
        let operation = routes
            .entry(template)
            .or_default()
            .entry(method.to_ascii_lowercase())
            .or_default();
        operation.requests += 1;
        let mut names = BTreeSet::new();
        for pair in query.split(|byte| *byte == b'&').filter(|p| !p.is_empty()) {
            let text = String::from_utf8_lossy(pair);
            let (name, value) = text.split_once('=').unwrap_or((&text, ""));
            let fresh = !operation.query.contains_key(name);
            if (fresh && operation.query.len() >= MOST_NAMES) || !names.insert(name.to_owned()) {
                continue;
            }
            let parameter = operation.query.entry(name.to_owned()).or_default();
            let number = value.parse::<i64>().is_ok();
            parameter.number = number && (parameter.number || parameter.seen == 0);
            parameter.seen += 1;
        }
        if let Ok(value) = serde_json::from_slice::<Value>(body) {
            operation.bodies += 1;
            operation.body.get_or_insert_default().add(&value, 0);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.routes.lock().is_ok_and(|routes| routes.is_empty())
    }

    pub fn openapi(&self, title: &str) -> Value {
        let mut paths = Map::new();
        if let Ok(routes) = self.routes.lock() {
            for (template, operations) in routes.iter() {
                let names: Vec<&str> = template
                    .split('/')
                    .filter_map(|part| part.strip_prefix('{')?.strip_suffix('}'))
                    .collect();
                let mut item = Map::new();
                for (method, operation) in operations {
                    let mut parameters: Vec<Value> = names
                        .iter()
                        .map(|name| {
                            json!({"name": name, "in": "path", "required": true,
                                   "schema": {"type": "string"}})
                        })
                        .collect();
                    parameters.extend(operation.query.iter().map(|(name, parameter)| {
                        let kind = if parameter.number {
                            "integer"
                        } else {
                            "string"
                        };
                        json!({"name": name, "in": "query",
                               "required": parameter.seen >= operation.requests,
                               "schema": {"type": kind}})
                    }));
                    let mut described = json!({
                        "responses": {"default": {"description": ""}},
                        "x-observed-requests": operation.requests,
                    });
                    if !parameters.is_empty() {
                        described["parameters"] = parameters.into();
                    }
                    if let Some(body) = &operation.body {
                        described["requestBody"] = json!({
                            "required": operation.bodies >= operation.requests,
                            "content": {"application/json": {"schema": body.schema()}},
                        });
                    }
                    item.insert(method.clone(), described);
                }
                paths.insert(template.clone(), item.into());
            }
        }
        json!({
            "openapi": "3.0.3",
            "info": {"title": title, "version": "learned"},
            "paths": paths,
        })
    }
}

/// Replaces segments that look like identifiers, so that one path stands for all of them.
fn template(path: &str) -> String {
    let mut count = 0;
    let parts: Vec<String> = path
        .split('/')
        .map(|part| {
            let digits = part.chars().filter(char::is_ascii_digit).count();
            let hexadecimal =
                part.len() >= 16 && part.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
            let identifier = digits > 0 && (digits == part.len() || hexadecimal)
                || (part.len() >= 20 && digits * 4 >= part.len());
            if identifier {
                count += 1;
                format!("{{id{count}}}")
            } else {
                part.to_owned()
            }
        })
        .collect();
    parts.join("/")
}
