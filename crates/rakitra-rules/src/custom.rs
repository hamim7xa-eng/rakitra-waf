// SPDX-License-Identifier: AGPL-3.0-only
//! Rules written by administrators (DT-05), including manual virtual patches (DT-07).

use ipnet::IpNet;
use rakitra_engine::{Detector, Inspection, Location, Match, Source};
use regex::bytes::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Nested groups are for grouping, not for programs.
const MAX_NESTING: usize = 8;
/// Bounds the memory of one compiled pattern. The time is linear in the input anyway.
const PATTERN_BYTES: usize = 1024 * 1024;

/// Either a group (`all`, `any`, `not`) or a comparison of one field.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields, default)]
pub struct ConditionConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(no_recursion)]
    pub all: Option<Vec<ConditionConfig>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(no_recursion)]
    pub any: Option<Vec<ConditionConfig>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(no_recursion)]
    pub not: Option<Box<ConditionConfig>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ignore_case: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub equals: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contains: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub starts_with: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ends_with: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub regex: Option<String>,
    #[serde(rename = "in", skip_serializing_if = "Option::is_none")]
    pub one_of: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub greater_than: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub less_than: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exists: Option<bool>,
}

impl ConditionConfig {
    /// The comparisons in it, each with its place: `1`, `2.1`, and so on.
    pub(crate) fn comparisons(&self) -> Vec<(String, &Self)> {
        let groups = self.all.iter().chain(&self.any).flatten();
        let groups: Vec<_> = groups.chain(self.not.as_deref()).collect();
        if groups.is_empty() {
            return vec![("1".into(), self)];
        }
        // What `not` turns around has the place of `not` itself.
        let single = self.not.is_some();
        let numbered = groups.iter().zip(1..).flat_map(|(item, number)| {
            let inside = item.comparisons();
            let is_group = item.field.is_none() && item.not.is_none();
            inside.into_iter().map(move |(place, found)| {
                let place = match (single, is_group) {
                    (true, _) => place,
                    (false, true) => format!("{number}.{place}"),
                    (false, false) => number.to_string(),
                };
                (place, found)
            })
        });
        numbered.collect()
    }
}

pub(crate) struct CustomRule(Condition);

impl CustomRule {
    /// Compiles a condition, or explains in the user's language what is wrong with it.
    pub fn compile(config: &ConditionConfig) -> Result<Self, String> {
        condition(config, 0).map(Self)
    }
}

impl Detector for CustomRule {
    fn inspect(&self, input: &Inspection<'_>) -> Result<Option<Match>, String> {
        let mut location = None;
        let holds = self.0.holds(input, &mut location)?;
        Ok(holds.then(|| Match {
            location: location.unwrap_or_else(|| Location::new(Source::Request, "")),
        }))
    }
}

enum Condition {
    All(Vec<Condition>),
    Any(Vec<Condition>),
    Not(Box<Condition>),
    Compare { field: Field, operator: Operator },
}

enum Field {
    Method,
    Ip,
    Country,
    Asn,
    Path,
    /// Parameters of the query and the body, whatever they are called.
    Args,
    Query,
    Body,
    FileName,
    Header(String),
    Cookie(String),
    Param(String),
}

enum Operator {
    Text {
        kind: Comparison,
        value: Vec<u8>,
        ignore_case: bool,
    },
    OneOf {
        values: Vec<Vec<u8>>,
        ignore_case: bool,
    },
    Networks(Vec<IpNet>),
    Regex(Regex),
    Greater(f64),
    Less(f64),
    Exists(bool),
}

#[derive(Clone, Copy)]
enum Comparison {
    Equals,
    Contains,
    StartsWith,
    EndsWith,
}

impl Condition {
    fn holds(
        &self,
        input: &Inspection<'_>,
        location: &mut Option<Location>,
    ) -> Result<bool, String> {
        match self {
            Self::All(list) => {
                for item in list {
                    if !item.holds(input, location)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            Self::Any(list) => {
                for item in list {
                    if item.holds(input, location)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            Self::Not(item) => Ok(!item.holds(input, &mut None)?),
            Self::Compare { field, operator } => {
                let found = compare(field, operator, input)?;
                let holds = found.is_some();
                if let Some(Some(found)) = found {
                    *location = Some(found);
                }
                Ok(holds)
            }
        }
    }
}

/// `None` when no value fits, otherwise where the one that fits is, if it has a place.
fn compare(
    field: &Field,
    operator: &Operator,
    input: &Inspection<'_>,
) -> Result<Option<Option<Location>>, String> {
    let client = &input.request.client;
    let single = |value: Option<&[u8]>| {
        let holds = match operator {
            Operator::Exists(wanted) => value.is_some() == *wanted,
            _ => value.is_some_and(|value| operator.fits(value)),
        };
        Ok(holds.then_some(None))
    };
    let (sources, name): (&[Source], _) = match field {
        Field::Method => return single(Some(input.request.method.as_bytes())),
        Field::Country => return single(client.country.map(str::as_bytes)),
        Field::Asn => {
            let asn = client.asn.map(|asn| asn.to_string());
            return single(asn.as_ref().map(String::as_bytes));
        }
        Field::Ip => {
            if let Operator::Networks(networks) = operator {
                let ip = client.ip.map(|ip| ip.to_canonical());
                let holds = ip.is_some_and(|ip| networks.iter().any(|item| item.contains(&ip)));
                return Ok(holds.then_some(None));
            }
            let ip = client.ip.map(|ip| ip.to_canonical().to_string());
            return single(ip.as_ref().map(String::as_bytes));
        }
        Field::Header(name) => {
            // Read from the request itself, because not every header is split into fields.
            let mut values = input
                .request
                .headers
                .iter()
                .filter(|(found, _)| found.eq_ignore_ascii_case(name))
                .map(|(_, value)| *value)
                .peekable();
            let holds = match operator {
                Operator::Exists(wanted) => values.peek().is_some() == *wanted,
                _ => values.any(|value| operator.fits(value)),
            };
            return Ok(holds.then(|| Some(Location::new(Source::Header, name))));
        }
        Field::Path => (&[Source::Path], None),
        Field::Args => (&[Source::Query, Source::Body], None),
        Field::Query => (&[Source::Query], None),
        Field::Body => (&[Source::Body], None),
        Field::FileName => (&[Source::FileName], None),
        Field::Cookie(name) => (&[Source::Cookie], Some(name)),
        Field::Param(name) => (&[Source::Query, Source::Body], Some(name)),
    };
    let named = |found: &Location| name.is_none_or(|name| found.name == *name);
    if let Operator::Exists(wanted) = operator {
        let found = input.find(sources, |field, _| named(&field.location))?;
        return Ok((found.is_some() == *wanted).then(|| found.map(|found| found.location)));
    }
    let found = input.find(sources, |field, value| {
        named(&field.location) && operator.fits(value)
    })?;
    Ok(found.map(|found| Some(found.location)))
}

impl Operator {
    fn fits(&self, value: &[u8]) -> bool {
        match self {
            Self::Text {
                kind,
                value: wanted,
                ignore_case,
            } => {
                let lower;
                let value = if *ignore_case {
                    lower = value.to_ascii_lowercase();
                    &lower
                } else {
                    value
                };
                match kind {
                    Comparison::Equals => value == wanted,
                    Comparison::Contains => memchr::memmem::find(value, wanted).is_some(),
                    Comparison::StartsWith => value.starts_with(wanted),
                    Comparison::EndsWith => value.ends_with(wanted),
                }
            }
            Self::OneOf {
                values,
                ignore_case,
            } => values
                .iter()
                .any(|item| item == value || (*ignore_case && item.eq_ignore_ascii_case(value))),
            Self::Regex(regex) => regex.is_match(value),
            Self::Greater(limit) => number(value).is_some_and(|value| value > *limit),
            Self::Less(limit) => number(value).is_some_and(|value| value < *limit),
            // Decided by the caller, which knows whether there is a value.
            Self::Networks(_) | Self::Exists(_) => false,
        }
    }
}

fn number(value: &[u8]) -> Option<f64> {
    std::str::from_utf8(value).ok()?.trim().parse().ok()
}

fn condition(config: &ConditionConfig, depth: usize) -> Result<Condition, String> {
    if depth > MAX_NESTING {
        return Err(format!(
            "conditions are nested more than {MAX_NESTING} levels"
        ));
    }
    let groups = [
        config.all.is_some(),
        config.any.is_some(),
        config.not.is_some(),
        config.field.is_some(),
    ];
    if groups.iter().filter(|present| **present).count() != 1 {
        return Err("each condition has exactly one of all, any, not, or field".into());
    }
    let operators = operators(config);
    let list = |items: &[ConditionConfig]| {
        if items.is_empty() {
            return Err("all and any must not be empty".to_owned());
        }
        items
            .iter()
            .map(|item| condition(item, depth + 1))
            .collect()
    };
    let Some(name) = &config.field else {
        if operators > 0 || config.ignore_case {
            return Err("an operator needs a field".into());
        }
        return match (&config.all, &config.any, &config.not) {
            (Some(items), _, _) => list(items).map(Condition::All),
            (_, Some(items), _) => list(items).map(Condition::Any),
            (_, _, Some(item)) => {
                condition(item, depth + 1).map(|item| Condition::Not(item.into()))
            }
            _ => Err("empty condition".into()),
        };
    };
    if operators != 1 {
        return Err(format!("field {name}: write exactly one operator"));
    }
    let field = field(name)?;
    let operator = operator(config, &field).map_err(|error| format!("field {name}: {error}"))?;
    Ok(Condition::Compare { field, operator })
}

fn operators(config: &ConditionConfig) -> usize {
    [
        config.equals.is_some(),
        config.contains.is_some(),
        config.starts_with.is_some(),
        config.ends_with.is_some(),
        config.regex.is_some(),
        config.one_of.is_some(),
        config.greater_than.is_some(),
        config.less_than.is_some(),
        config.exists.is_some(),
    ]
    .iter()
    .filter(|present| **present)
    .count()
}

fn field(name: &str) -> Result<Field, String> {
    let field = match name.split_once(':') {
        Some((_, "")) => None,
        Some(("header", name)) => Some(Field::Header(name.to_owned())),
        Some(("cookie", name)) => Some(Field::Cookie(name.to_owned())),
        Some(("param", name)) => Some(Field::Param(name.to_owned())),
        Some(_) => None,
        None => match name {
            "method" => Some(Field::Method),
            "ip" => Some(Field::Ip),
            "country" => Some(Field::Country),
            "asn" => Some(Field::Asn),
            "path" => Some(Field::Path),
            "args" => Some(Field::Args),
            "query" => Some(Field::Query),
            "body" => Some(Field::Body),
            "filename" => Some(Field::FileName),
            _ => None,
        },
    };
    field.ok_or_else(|| {
        format!(
            "unknown field \"{name}\", use method, ip, country, asn, path, args, query, \
             body, filename, header:name, cookie:name, or param:name"
        )
    })
}

fn operator(config: &ConditionConfig, field: &Field) -> Result<Operator, String> {
    let ignore_case = config.ignore_case;
    let bytes = |text: &str| {
        if ignore_case {
            text.to_ascii_lowercase().into_bytes()
        } else {
            text.as_bytes().to_vec()
        }
    };
    let texts = [
        (&config.equals, Comparison::Equals),
        (&config.contains, Comparison::Contains),
        (&config.starts_with, Comparison::StartsWith),
        (&config.ends_with, Comparison::EndsWith),
    ];
    let text = texts
        .into_iter()
        .find_map(|(value, kind)| Some((value.as_ref()?, kind)));
    if let Some((value, kind)) = text {
        if value.is_empty() && !matches!(kind, Comparison::Equals) {
            return Err("the text to compare is empty, so it would always match".into());
        }
        if let (Field::Ip, Comparison::Equals) = (field, kind) {
            return networks(std::slice::from_ref(value));
        }
        return Ok(Operator::Text {
            kind,
            value: bytes(value),
            ignore_case,
        });
    }
    if let Some(values) = &config.one_of {
        if values.is_empty() {
            return Err("in must not be empty".into());
        }
        if matches!(field, Field::Ip) {
            return networks(values);
        }
        return Ok(Operator::OneOf {
            values: values.iter().map(|value| bytes(value)).collect(),
            ignore_case,
        });
    }
    if let Some(pattern) = &config.regex {
        return RegexBuilder::new(pattern)
            .case_insensitive(ignore_case)
            .size_limit(PATTERN_BYTES)
            .dfa_size_limit(PATTERN_BYTES)
            .build()
            .map(Operator::Regex)
            .map_err(|error| format!("invalid regex: {error}"));
    }
    match (config.greater_than, config.less_than, config.exists) {
        (Some(limit), _, _) => Ok(Operator::Greater(limit)),
        (_, Some(limit), _) => Ok(Operator::Less(limit)),
        (_, _, Some(exists)) => Ok(Operator::Exists(exists)),
        _ => Err("no operator given".into()),
    }
}

fn networks(values: &[String]) -> Result<Operator, String> {
    values
        .iter()
        .map(|value| parse_network(value).ok_or(format!("\"{value}\" is not an IP or CIDR")))
        .collect::<Result<_, _>>()
        .map(Operator::Networks)
}

/// Reads `10.0.0.0/8`, or a single address.
pub fn parse_network(text: &str) -> Option<IpNet> {
    text.parse()
        .ok()
        .or_else(|| text.parse::<std::net::IpAddr>().ok().map(IpNet::from))
}
