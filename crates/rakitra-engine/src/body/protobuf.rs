// SPDX-License-Identifier: AGPL-3.0-only
//! Protocol Buffers messages, also the framed ones of gRPC. Without their definition a field
//! only has a number, which is enough to inspect every string in it (PX-08).

use std::borrow::Cow;

use crate::input::{Collector, Problem};

pub(super) fn parse(collector: &mut Collector<'_>, input: &[u8]) -> Result<(), Problem> {
    message(collector, input, "", 0)
}

fn message(
    collector: &mut Collector<'_>,
    mut input: &[u8],
    place: &str,
    depth: usize,
) -> Result<(), Problem> {
    if depth > collector.limits.depth {
        return Err(Problem::Limit("depth"));
    }
    while !input.is_empty() {
        let (key, value, rest) = field(input).ok_or(Problem::Malformed("protobuf"))?;
        input = rest;
        let Some(value) = value else { continue };
        let name = if place.is_empty() {
            key.to_string()
        } else {
            format!("{place}.{key}")
        };
        match std::str::from_utf8(value) {
            // Text and nested messages share one type. Text rarely parses as a message, and
            // bytes that are both are read as both.
            Ok(text) if !text.chars().any(|c| c.is_control() && !c.is_whitespace()) => {
                collector.node(&name, Cow::Borrowed(value))?;
            }
            _ if is_message(value) => message(collector, value, &name, depth + 1)?,
            _ => collector.node(&name, Cow::Borrowed(value))?,
        }
    }
    Ok(())
}

fn is_message(mut input: &[u8]) -> bool {
    while !input.is_empty() {
        match field(input) {
            Some((_, _, rest)) => input = rest,
            None => return false,
        }
    }
    true
}

/// A field number, its bytes if length-delimited, and the input after it.
type Field<'a> = (u64, Option<&'a [u8]>, &'a [u8]);

/// The number of the next field, its bytes when it is length-delimited, and what follows.
fn field(input: &[u8]) -> Option<Field<'_>> {
    let (key, rest) = varint(input)?;
    let number = key >> 3;
    if number == 0 {
        return None;
    }
    match key & 7 {
        0 => varint(rest).map(|(_, rest)| (number, None, rest)),
        1 => rest.get(8..).map(|rest| (number, None, rest)),
        2 => {
            let (length, rest) = varint(rest)?;
            let length = usize::try_from(length).ok()?;
            (length <= rest.len()).then(|| (number, Some(&rest[..length]), &rest[length..]))
        }
        5 => rest.get(4..).map(|rest| (number, None, rest)),
        _ => None,
    }
}

fn varint(input: &[u8]) -> Option<(u64, &[u8])> {
    let mut value = 0u64;
    for (at, byte) in input.iter().enumerate().take(10) {
        value |= u64::from(byte & 0x7f) << (at * 7);
        if byte & 0x80 == 0 {
            return Some((value, &input[at + 1..]));
        }
    }
    None
}
