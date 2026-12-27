// SPDX-License-Identifier: AGPL-3.0-only
//! Proof of work (AB-03): the browser looks for a number whose hash starts with zero bits.

use openssl::sha::sha256;

use crate::once::Once;
use crate::token::{Tokens, random};

/// How long a browser has to solve a challenge.
const SOLVING: u64 = 300;

/// A challenge for one visitor. The difficulty is signed with it.
pub fn issue(tokens: &Tokens, binding: &str, bits: u32, at: u64) -> Option<String> {
    let payload = format!("{bits} {}", random().ok()?);
    tokens.sign("challenge", binding, at + SOLVING, &payload)
}

/// The difficulty of a challenge, to show it in the page.
pub fn bits_of(tokens: &Tokens, binding: &str, challenge: &str, at: u64) -> Option<u32> {
    let (payload, _) = tokens.read("challenge", binding, challenge, at)?;
    payload.split(' ').next()?.parse().ok()
}

fn zero_bits(hash: &[u8]) -> u32 {
    let mut bits = 0;
    for byte in hash {
        bits += byte.leading_zeros();
        if *byte != 0 {
            break;
        }
    }
    bits
}

/// Whether the solution is right, and the challenge was not solved before. `required` keeps an
/// easier challenge from counting after the difficulty was raised.
pub fn verify(
    tokens: &Tokens,
    used: &Once,
    binding: &str,
    challenge: &str,
    solution: &str,
    required: u32,
    at: u64,
) -> bool {
    let Some(bits) = bits_of(tokens, binding, challenge, at) else {
        return false;
    };
    if bits < required || solution.is_empty() || solution.len() > 20 {
        return false;
    }
    let hash = sha256(format!("{challenge}:{solution}").as_bytes());
    zero_bits(&hash) >= bits && used.first(challenge, at + SOLVING, at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solve(challenge: &str, bits: u32) -> String {
        (0_u64..)
            .map(|number| number.to_string())
            .find(|number| zero_bits(&sha256(format!("{challenge}:{number}").as_bytes())) >= bits)
            .unwrap()
    }

    /// The bypasses of the M5 acceptance criteria.
    #[test]
    fn cannot_be_bypassed() {
        let (tokens, used) = (Tokens::new().unwrap(), Once::default());
        let challenge = issue(&tokens, "a", 8, 1000).unwrap();
        let solution = solve(&challenge, 8);
        let check = |binding, required, at| {
            verify(&tokens, &used, binding, &challenge, &solution, required, at)
        };
        // Of another address, too late, too easy, and twice.
        assert!(!check("b", 8, 1001));
        assert!(!check("a", 8, 1000 + SOLVING));
        assert!(!check("a", 9, 1001));
        assert!(check("a", 8, 1001));
        assert!(!check("a", 8, 1002));
        assert!(!verify(&tokens, &used, "a", "fake", "1", 8, 1001));
    }
}
