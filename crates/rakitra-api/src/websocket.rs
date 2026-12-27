// SPDX-License-Identifier: AGPL-3.0-only
//! Reads the messages a WebSocket client sends (PX-09), from bytes that arrive in any pieces.
//! Compression must not be negotiated: the proxy removes the offer.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub binary: bool,
    pub content: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebSocketError {
    /// Longer than the application allows.
    TooLarge,
    /// Against the protocol, so that the two ends could read it differently.
    Invalid,
}

pub struct WebSocket {
    limit: usize,
    held: Vec<u8>,
    /// A message whose last fragment has not arrived.
    message: Option<Message>,
}

impl WebSocket {
    pub fn new(limit: usize) -> Self {
        Self {
            limit,
            held: Vec::new(),
            message: None,
        }
    }

    /// Adds bytes and returns the messages that are complete now.
    pub fn push(&mut self, bytes: &[u8]) -> Result<Vec<Message>, WebSocketError> {
        self.held.extend_from_slice(bytes);
        let mut messages = Vec::new();
        let mut at = 0;
        while let Some(used) = self.frame(at, &mut messages)? {
            at += used;
        }
        self.held.drain(..at);
        Ok(messages)
    }

    /// Reads the frame at `at`, and returns its size once all of it is there.
    fn frame(
        &mut self,
        at: usize,
        messages: &mut Vec<Message>,
    ) -> Result<Option<usize>, WebSocketError> {
        let input = &self.held[at..];
        let [first, second, ..] = *input else {
            return Ok(None);
        };
        // Reserved bits are for extensions, which were not agreed on. Clients must mask.
        if first & 0x70 != 0 || second & 0x80 == 0 {
            return Err(WebSocketError::Invalid);
        }
        let (length, head) = match second & 0x7f {
            126 => match input.get(2..4) {
                Some(&[a, b]) => (u64::from(u16::from_be_bytes([a, b])), 4),
                _ => return Ok(None),
            },
            127 => match input.get(2..10).and_then(|b| b.try_into().ok()) {
                Some(bytes) => (u64::from_be_bytes(bytes), 10),
                None => return Ok(None),
            },
            short => (u64::from(short), 2),
        };
        let length = usize::try_from(length).map_err(|_| WebSocketError::TooLarge)?;
        let held = self.message.as_ref().map_or(0, |m| m.content.len());
        if length > self.limit.saturating_sub(held) {
            return Err(WebSocketError::TooLarge);
        }
        let Some(mask) = input.get(head..head + 4) else {
            return Ok(None);
        };
        let Some(payload) = input.get(head + 4..head + 4 + length) else {
            return Ok(None);
        };
        let size = head + 4 + length;
        let kind = first & 0x0f;
        let last = first & 0x80 != 0;
        // Control frames carry nothing the application reads as data.
        if kind >= 8 {
            return Ok(Some(size));
        }
        let content: Vec<u8> = payload
            .iter()
            .zip(mask.iter().cycle())
            .map(|(byte, key)| byte ^ key)
            .collect();
        let message = match (kind, self.message.take()) {
            (0, Some(mut message)) => {
                message.content.extend(content);
                message
            }
            (1 | 2, None) => Message {
                binary: kind == 2,
                content,
            },
            _ => return Err(WebSocketError::Invalid),
        };
        if last {
            messages.push(message);
        } else {
            self.message = Some(message);
        }
        Ok(Some(size))
    }
}
