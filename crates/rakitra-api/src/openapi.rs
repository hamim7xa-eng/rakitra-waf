// SPDX-License-Identifier: AGPL-3.0-only
//! Refuses requests an OpenAPI 3 document does not describe (EZ-11).
//!
//! Checked: the path and method, parameters in the path, query and headers, and JSON bodies
//! against `type`, `properties`, `required`, `additionalProperties`, `items`, `enum`, `pattern`,
//! lengths, bounds, `$ref` within the document, and `allOf`, `anyOf`, `oneOf`.

use std::collections::HashMap;

use rakitra_engine::{Detector, Inspection, Match, Source, decode};
use regex::Regex;
use serde_json::{Map, Value};

use crate::found;

/// `$ref` and nesting are followed this deep.
const MOST_DEPTH: usize = 32;
const METHODS: [&str; 8] = [
    "get", "put", "post", "delete", "options", "head", "patch", "trace",
];

pub struct OpenApi {
    document: Value,
    paths: Vec<Route>,
    patterns: HashMap<String, Regex>,
}

struct Route {
    /// `None` stands for a parameter.
    segments: Vec<Option<String>>,
    template: String,
}

impl OpenApi {
    /// Reads a document in JSON or YAML.
    pub fn parse(text: &str) -> Result<Self, String> {
        let document: Value = match serde_json::from_str(text) {
            Ok(value) => value,
            Err(_) => serde_saphyr::from_str(text)
                .map_err(|error| format!("not valid JSON or YAML: {error}"))?,
        };
        let paths = document
            .get("paths")
            .and_then(Value::as_object)
            .ok_or("the OpenAPI document has no paths section")?;
        // `servers` may put all paths under a prefix.
        let prefix = document
            .pointer("/servers/0/url")
            .and_then(Value::as_str)
            .map(|url| {
                let path = url
                    .split_once("://")
                    .map_or(url, |(_, rest)| rest.find('/').map_or("", |at| &rest[at..]));
                path.trim_end_matches('/').to_owned()
            })
            .unwrap_or_default();
        let mut routes: Vec<Route> = paths
            .keys()
            .map(|template| Route {
                segments: format!("{prefix}{template}")
                    .split('/')
                    .map(|part| (!part.starts_with('{')).then(|| part.to_owned()))
                    .collect(),
                template: template.clone(),
            })
            .collect();
        // A path without parameters wins over one with.
        routes.sort_by_key(|route| route.segments.iter().filter(|s| s.is_none()).count());
        let mut patterns = HashMap::new();
        collect_patterns(&document, &mut patterns)?;
        Ok(Self {
            document,
            paths: routes,
            patterns,
        })
    }

    pub fn document(&self) -> &Value {
        &self.document
    }

    fn resolve<'a>(&'a self, mut value: &'a Value) -> &'a Value {
        for _ in 0..MOST_DEPTH {
            let Some(target) = value
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|pointer| pointer.strip_prefix('#'))
                .and_then(|pointer| self.document.pointer(pointer))
            else {
                break;
            };
            value = target;
        }
        value
    }

    /// Where a value breaks its schema. `text` values come from the URL or headers, and are
    /// read as the type the schema names.
    fn check(
        &self,
        value: &Value,
        schema: &Value,
        place: &str,
        text: bool,
        depth: usize,
    ) -> Option<String> {
        if depth > MOST_DEPTH {
            return Some(place.to_owned());
        }
        let schema = self.resolve(schema);
        let wrong = || Some(place.to_owned());
        for part in schema
            .get("allOf")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let Some(found) = self.check(value, part, place, text, depth + 1) {
                return Some(found);
            }
        }
        for key in ["anyOf", "oneOf"] {
            if let Some(list) = schema.get(key).and_then(Value::as_array)
                && !list
                    .iter()
                    .any(|part| self.check(value, part, place, text, depth + 1).is_none())
            {
                return wrong();
            }
        }
        let kind = schema.get("type").and_then(Value::as_str);
        let converted;
        let value = match (text, value.as_str(), kind) {
            (true, Some(raw), Some("integer" | "number" | "boolean")) => {
                converted = serde_json::from_str(raw).unwrap_or_else(|_| value.clone());
                &converted
            }
            _ => value,
        };
        if value.is_null() && schema.get("nullable") == Some(&Value::Bool(true)) {
            return None;
        }
        let fits = match kind {
            Some("string") => value.is_string(),
            Some("integer") => value.is_i64() || value.is_u64(),
            Some("number") => value.is_number(),
            Some("boolean") => value.is_boolean(),
            Some("array") => value.is_array(),
            Some("object") => value.is_object(),
            _ => true,
        };
        if !fits {
            return wrong();
        }
        if let Some(allowed) = schema.get("enum").and_then(Value::as_array)
            && !allowed.contains(value)
        {
            return wrong();
        }
        let limit = |name: &str| schema.get(name).and_then(Value::as_u64);
        match value {
            Value::String(string) => {
                let length = string.chars().count() as u64;
                let short = limit("minLength").is_some_and(|least| length < least);
                let long = limit("maxLength").is_some_and(|most| length > most);
                let unlike = schema
                    .get("pattern")
                    .and_then(Value::as_str)
                    .and_then(|pattern| self.patterns.get(pattern))
                    .is_some_and(|pattern| !pattern.is_match(string));
                (short || long || unlike).then(|| place.to_owned())
            }
            Value::Number(number) => {
                let number = number.as_f64().unwrap_or_default();
                let bound = |name: &str| schema.get(name).and_then(Value::as_f64);
                let below = bound("minimum").is_some_and(|least| number < least);
                let above = bound("maximum").is_some_and(|most| number > most);
                (below || above).then(|| place.to_owned())
            }
            Value::Array(list) => {
                let count = list.len() as u64;
                if limit("minItems").is_some_and(|least| count < least)
                    || limit("maxItems").is_some_and(|most| count > most)
                {
                    return wrong();
                }
                let items = schema.get("items")?;
                list.iter()
                    .find_map(|item| self.check(item, items, place, text, depth + 1))
            }
            Value::Object(object) => self.check_object(object, schema, place, depth),
            _ => None,
        }
    }

    fn check_object(
        &self,
        object: &Map<String, Value>,
        schema: &Value,
        place: &str,
        depth: usize,
    ) -> Option<String> {
        let dot = |name: &str| format!("{place}.{name}");
        let required = schema.get("required").and_then(Value::as_array);
        for name in required.into_iter().flatten().filter_map(Value::as_str) {
            if !object.contains_key(name) {
                return Some(dot(name));
            }
        }
        let properties = schema.get("properties").and_then(Value::as_object);
        let others = schema.get("additionalProperties");
        for (name, value) in object {
            match properties.and_then(|known| known.get(name)) {
                Some(schema) => {
                    if let Some(found) = self.check(value, schema, &dot(name), false, depth + 1) {
                        return Some(found);
                    }
                }
                None => match others {
                    Some(Value::Bool(false)) => return Some(dot(name)),
                    Some(schema @ Value::Object(_)) => {
                        if let Some(found) = self.check(value, schema, &dot(name), false, depth + 1)
                        {
                            return Some(found);
                        }
                    }
                    _ => {}
                },
            }
        }
        None
    }

    fn route(&self, segments: &[&str]) -> Option<(&Route, Vec<String>)> {
        self.paths.iter().find_map(|route| {
            if route.segments.len() != segments.len() {
                return None;
            }
            let mut values = Vec::new();
            for (wanted, segment) in route.segments.iter().zip(segments) {
                match wanted {
                    Some(wanted) if wanted == segment => {}
                    None if !segment.is_empty() => values.push((*segment).to_owned()),
                    _ => return None,
                }
            }
            Some((route, values))
        })
    }
}

fn collect_patterns(value: &Value, into: &mut HashMap<String, Regex>) -> Result<(), String> {
    match value {
        Value::Object(map) => {
            if let Some(Value::String(pattern)) = map.get("pattern") {
                let regex = Regex::new(pattern)
                    .map_err(|_| format!("the pattern \"{pattern}\" cannot be used"))?;
                into.insert(pattern.clone(), regex);
            }
            map.values().try_for_each(|v| collect_patterns(v, into))
        }
        Value::Array(list) => list.iter().try_for_each(|v| collect_patterns(v, into)),
        _ => Ok(()),
    }
}

impl Detector for OpenApi {
    fn inspect(&self, input: &Inspection<'_>) -> Result<Option<Match>, String> {
        let request = input.request;
        let path = decode::normalize(request.path, false);
        let path = String::from_utf8_lossy(&path.value);
        let segments: Vec<&str> = path.split('/').collect();
        let Some((route, values)) = self.route(&segments) else {
            return Ok(found(Source::Path, "path"));
        };
        let item = self.resolve(&self.document["paths"][route.template.as_str()]);
        let method = request.method.to_ascii_lowercase();
        let Some(operation) = item
            .get(&method)
            .filter(|_| METHODS.contains(&method.as_str()))
        else {
            // Browsers send these by themselves.
            return Ok(if method == "options" || method == "head" {
                None
            } else {
                found(Source::Path, "method")
            });
        };
        let names = route.template.split('/').filter_map(|part| {
            part.strip_prefix('{')
                .and_then(|part| part.strip_suffix('}'))
        });
        let path_values: HashMap<&str, &String> = names.zip(&values).collect();
        let parameters = [item.get("parameters"), operation.get("parameters")];
        for parameter in parameters
            .into_iter()
            .flatten()
            .filter_map(Value::as_array)
            .flatten()
        {
            let parameter = self.resolve(parameter);
            let Some(name) = parameter.get("name").and_then(Value::as_str) else {
                continue;
            };
            let (source, value) = match parameter.get("in").and_then(Value::as_str) {
                Some("path") => (Source::Path, path_values.get(name).map(|v| (*v).clone())),
                Some("query") => (
                    Source::Query,
                    input
                        .fields
                        .iter()
                        .find(|f| f.location.source == Source::Query && f.location.name == name)
                        .map(|f| String::from_utf8_lossy(f.value()).into_owned()),
                ),
                Some("header") => (
                    Source::Header,
                    request
                        .header(name)
                        .map(|v| String::from_utf8_lossy(v).into_owned()),
                ),
                _ => continue,
            };
            match value {
                Some(value) => {
                    if let Some(schema) = parameter.get("schema") {
                        let value = if schema.get("type").and_then(Value::as_str) == Some("array") {
                            Value::Array(value.split(',').map(Value::from).collect())
                        } else {
                            Value::String(value)
                        };
                        if self.check(&value, schema, name, true, 0).is_some() {
                            return Ok(found(source, name));
                        }
                    }
                }
                None if parameter.get("required") == Some(&Value::Bool(true)) => {
                    return Ok(found(source, name));
                }
                None => {}
            }
        }
        let Some(body) = operation.get("requestBody") else {
            return Ok(None);
        };
        let body = self.resolve(body);
        if request.body.is_empty() {
            // The proxy asks before the body has arrived, too. Only a declared empty one counts.
            let empty = request.header("content-length") == Some(b"0");
            let required = body.get("required") == Some(&Value::Bool(true));
            return Ok(if empty && required {
                found(Source::Body, "")
            } else {
                None
            });
        }
        let kind = request
            .header("content-type")
            .map(String::from_utf8_lossy)
            .unwrap_or_default();
        let media = kind
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        let Some(content) = body.get("content").and_then(Value::as_object) else {
            return Ok(None);
        };
        let described = content.get(&media).or_else(|| content.get("*/*"));
        let Some(described) = described else {
            return Ok(found(Source::Header, "content-type"));
        };
        let Some(schema) = described.get("schema").filter(|_| media.ends_with("json")) else {
            return Ok(None);
        };
        let Ok(value) = serde_json::from_slice::<Value>(request.body) else {
            return Ok(found(Source::Body, ""));
        };
        Ok(self
            .check(&value, schema, "json", false, 0)
            .and_then(|place| found(Source::Body, &place)))
    }
}
