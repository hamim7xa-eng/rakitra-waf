// SPDX-License-Identifier: AGPL-3.0-only
//! gRPC: the methods a descriptor set defines, and the frames messages travel in (PX-08).

use std::collections::HashSet;

use rakitra_engine::{Detector, Inspection, Match, Source};

use crate::found;

/// Refuses calls of methods the descriptor set does not define.
pub struct Grpc {
    /// `/package.Service/Method`.
    methods: HashSet<String>,
}

impl Grpc {
    /// Reads a `FileDescriptorSet`, as `protoc --descriptor_set_out` writes it.
    pub fn from_descriptor(bytes: &[u8]) -> Result<Self, String> {
        let broken = || "not a protobuf descriptor (FileDescriptorSet)".to_owned();
        let mut methods = HashSet::new();
        for file in fields(bytes, 1).ok_or_else(broken)? {
            let package = text(file, 2).ok_or_else(broken)?;
            for service in fields(file, 6).ok_or_else(broken)? {
                let name = text(service, 1).ok_or_else(broken)?;
                for method in fields(service, 2).ok_or_else(broken)? {
                    let method = text(method, 1).ok_or_else(broken)?;
                    let dot = if package.is_empty() { "" } else { "." };
                    methods.insert(format!("/{package}{dot}{name}/{method}"));
                }
            }
        }
        if methods.is_empty() {
            return Err("the descriptor does not contain any service".into());
        }
        Ok(Self { methods })
    }

    pub fn methods(&self) -> impl Iterator<Item = &str> {
        self.methods.iter().map(String::as_str)
    }
}

impl Detector for Grpc {
    fn inspect(&self, input: &Inspection<'_>) -> Result<Option<Match>, String> {
        let request = input.request;
        let grpc = request
            .header("content-type")
            .is_some_and(|kind| kind.starts_with(b"application/grpc"));
        let known = std::str::from_utf8(request.path).is_ok_and(|path| self.methods.contains(path));
        Ok(if grpc && !known {
            found(Source::Path, "method")
        } else {
            None
        })
    }
}

/// The values of one length-delimited field of a protobuf message.
fn fields(mut input: &[u8], wanted: u64) -> Option<Vec<&[u8]>> {
    let mut found = Vec::new();
    while !input.is_empty() {
        let (key, rest) = varint(input)?;
        input = match key & 7 {
            0 => varint(rest)?.1,
            1 => rest.get(8..)?,
            2 => {
                let (length, rest) = varint(rest)?;
                let length = usize::try_from(length).ok()?;
                let value = rest.get(..length)?;
                if key >> 3 == wanted {
                    found.push(value);
                }
                &rest[length..]
            }
            5 => rest.get(4..)?,
            _ => return None,
        };
    }
    Some(found)
}

fn text(input: &[u8], field: u64) -> Option<&str> {
    let value = fields(input, field)?.first().copied().unwrap_or_default();
    std::str::from_utf8(value).ok()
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

/// A message longer than allowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooLong;

/// Cuts a gRPC stream into its messages as the bytes arrive.
#[derive(Default)]
pub struct Frames {
    held: Vec<u8>,
}

impl Frames {
    /// Adds bytes and returns the messages that are complete now, each with whether it is
    /// compressed. Fails for a message longer than `limit`.
    pub fn push(&mut self, bytes: &[u8], limit: usize) -> Result<Vec<(bool, Vec<u8>)>, TooLong> {
        self.held.extend_from_slice(bytes);
        let mut messages = Vec::new();
        let mut at = 0;
        while let Some(head) = self.held.get(at..at + 5) {
            let length = u32::from_be_bytes([head[1], head[2], head[3], head[4]]) as usize;
            if length > limit {
                return Err(TooLong);
            }
            let Some(message) = self.held.get(at + 5..at + 5 + length) else {
                break;
            };
            messages.push((head[0] == 1, message.to_vec()));
            at += 5 + length;
        }
        self.held.drain(..at);
        Ok(messages)
    }
}
