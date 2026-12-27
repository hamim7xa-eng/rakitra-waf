// SPDX-License-Identifier: AGPL-3.0-only
//! The two messages of an LDAP login (AB-07): a simple bind and its answer (RFC 4511).

/// A value within a distinguished name (RFC 4514).
pub fn escape_dn(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    let last = value.chars().count().saturating_sub(1);
    for (index, character) in value.chars().enumerate() {
        let special = matches!(character, '\\' | ',' | '+' | '"' | '<' | '>' | ';' | '=')
            || (index == 0 && matches!(character, ' ' | '#'))
            || (index == last && character == ' ');
        if character == '\0' {
            escaped.push_str("\\00");
        } else {
            if special {
                escaped.push('\\');
            }
            escaped.push(character);
        }
    }
    escaped
}

fn element(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut element = vec![tag];
    let length = content.len();
    if length < 128 {
        element.push(u8::try_from(length).unwrap_or_default());
    } else {
        let bytes = length.to_be_bytes();
        let skip = bytes.iter().take_while(|byte| **byte == 0).count();
        element.push(0x80 | u8::try_from(bytes.len() - skip).unwrap_or_default());
        element.extend_from_slice(&bytes[skip..]);
    }
    element.extend_from_slice(content);
    element
}

/// A simple bind. `None` for an empty password, which servers accept without checking it.
pub fn bind_request(name: &str, password: &str) -> Option<Vec<u8>> {
    if name.is_empty() || password.is_empty() {
        return None;
    }
    let bind = [
        element(0x02, &[3]),
        element(0x04, name.as_bytes()),
        element(0x80, password.as_bytes()),
    ]
    .concat();
    let message = [element(0x02, &[1]), element(0x60, &bind)].concat();
    Some(element(0x30, &message))
}

/// The tag and content of the first element, and what follows it.
fn take(bytes: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = bytes.split_first()?;
    let (&first, mut rest) = rest.split_first()?;
    let mut length = usize::from(first);
    if first >= 128 {
        let count = usize::from(first & 0x7f);
        if count == 0 || count > 4 || rest.len() < count {
            return None;
        }
        length = rest[..count]
            .iter()
            .fold(0, |sum, byte| sum << 8 | usize::from(*byte));
        rest = &rest[count..];
    }
    (rest.len() >= length).then(|| (tag, &rest[..length], &rest[length..]))
}

/// Whether the answer says that the bind succeeded. `None` while it is not complete.
pub fn bind_succeeded(answer: &[u8]) -> Option<bool> {
    let (tag, message, _) = take(answer)?;
    if tag != 0x30 {
        return Some(false);
    }
    let read = || {
        let (_, _, rest) = take(message)?;
        let (operation, response, _) = take(rest)?;
        let (kind, code, _) = take(response)?;
        Some(operation == 0x61 && kind == 0x0a && code == [0])
    };
    Some(read().unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speaks_enough_ldap_to_log_in() {
        assert_eq!(escape_dn(" a,b="), "\\ a\\,b\\=");
        assert_eq!(bind_request("cn=a", ""), None);
        let request = bind_request("cn=a", "p").unwrap();
        assert_eq!(&request[..2], [0x30, 17]);
        let accepted = [0x30, 12, 2, 1, 1, 0x61, 7, 0x0a, 1, 0, 4, 0, 4, 0];
        assert_eq!(bind_succeeded(&accepted), Some(true));
        let mut refused = accepted;
        refused[9] = 49;
        assert_eq!(bind_succeeded(&refused), Some(false));
        assert_eq!(bind_succeeded(&accepted[..6]), None);
    }
}
