// SPDX-License-Identifier: AGPL-3.0-only
//! The waiting room (AB-06).

use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Visitors that wait at once.
const MOST_WAITING: usize = 100_000;
/// A visitor that waits asks again more often than this, or has left.
const PATIENCE: Duration = Duration::from_secs(30);

#[derive(Debug, Default)]
pub struct Rooms {
    rooms: Mutex<HashMap<String, Room>>,
}

#[derive(Debug, Default)]
struct Room {
    active: HashMap<String, Instant>,
    queue: VecDeque<String>,
    /// When each one in the queue asked last.
    asked: HashMap<String, Instant>,
    cleaned: Option<Instant>,
}

/// Who asks to come in.
#[derive(Debug, Clone, Copy)]
pub struct Visitor<'a> {
    /// From a cookie that this server signed. Absent on the first request.
    pub id: Option<&'a str>,
    /// Counted instead until the cookie comes back, so that clients without cookies take one
    /// place for each address.
    pub address: &'a str,
}

impl Rooms {
    /// Lets the visitor in, or returns their place in the queue.
    pub fn enter(
        &self,
        app: &str,
        visitor: Visitor<'_>,
        max: u32,
        session: Duration,
    ) -> Result<(), usize> {
        self.enter_at(app, visitor, max, session, Instant::now())
    }

    fn enter_at(
        &self,
        app: &str,
        visitor: Visitor<'_>,
        max: u32,
        session: Duration,
        at: Instant,
    ) -> Result<(), usize> {
        let mut rooms = self.rooms.lock().unwrap_or_else(PoisonError::into_inner);
        let room = rooms.entry(app.to_owned()).or_default();
        room.clean(session, at);
        let max = max as usize;
        let address = format!("a {}", visitor.address);
        let Some(id) = visitor.id else {
            if room.active.contains_key(&address) || room.active.len() < max {
                room.active.insert(address, at);
                return Ok(());
            }
            // Only those that keep cookies can hold a place in the queue.
            return Err(room.queue.len() + 1);
        };
        if let Some(seen) = room.active.get_mut(id) {
            *seen = at;
            return Ok(());
        }
        // The same visitor, who came in before the cookie came back.
        if room.active.remove(&address).is_some() {
            room.active.insert(id.to_owned(), at);
            return Ok(());
        }
        if !room.asked.contains_key(id) {
            if room.queue.len() >= MOST_WAITING {
                return Err(room.queue.len());
            }
            room.queue.push_back(id.to_owned());
        }
        room.asked.insert(id.to_owned(), at);
        let free = max.saturating_sub(room.active.len());
        let place = room.queue.iter().position(|item| item == id).unwrap_or(0);
        if place < free {
            room.queue.remove(place);
            room.asked.remove(id);
            room.active.insert(id.to_owned(), at);
            return Ok(());
        }
        Err(place + 1)
    }
}

impl Room {
    /// Frees the places of those that left, at most once a second.
    fn clean(&mut self, session: Duration, at: Instant) {
        let recent = self
            .cleaned
            .is_some_and(|then| at.saturating_duration_since(then) < Duration::from_secs(1));
        if recent {
            return;
        }
        self.cleaned = Some(at);
        self.active
            .retain(|_, seen| at.saturating_duration_since(*seen) < session);
        self.asked
            .retain(|_, asked| at.saturating_duration_since(*asked) < PATIENCE);
        let asked = &self.asked;
        self.queue.retain(|id| asked.contains_key(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lets_in_in_order_of_arrival() {
        let rooms = Rooms::default();
        let start = Instant::now();
        let enter = |id, address, seconds| {
            let visitor = Visitor { id, address };
            let at = start + Duration::from_secs(seconds);
            rooms.enter_at("shop", visitor, 1, Duration::from_secs(100), at)
        };
        assert_eq!(enter(None, "1", 0), Ok(()));
        assert_eq!(enter(Some("a"), "1", 1), Ok(()));
        assert_eq!(enter(Some("b"), "2", 2), Err(1));
        assert_eq!(enter(Some("c"), "3", 3), Err(2));
        assert_eq!(enter(None, "4", 4), Err(3));
        for seconds in [20, 40, 60, 80, 100] {
            assert_eq!(enter(Some("c"), "3", seconds), Err(2));
            assert_eq!(enter(Some("b"), "2", seconds), Err(1));
        }
        // `a` was silent for too long, and `b` came first.
        assert_eq!(enter(Some("c"), "3", 102), Err(2));
        assert_eq!(enter(Some("b"), "2", 103), Ok(()));
    }
}
