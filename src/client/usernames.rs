//  auragram - Telegram MTProto API Client Library for Rust
//  Copyright (C) 2026-present irisXDR <https://github.com/irisXDR>
//
//  This file is part of auragram.
//
//  auragram is free software: you can redistribute it and/or modify
//  it under the terms of the GNU Affero General Public License v3.0 as published
//  by the Free Software Foundation, either version 3 of the License, or
//  (at your option) any later version.
//
//  auragram is distributed in the hope that it will be useful,
//  but WITHOUT ANY WARRANTY; without even the implied warranty of
//  MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//  GNU Affero General Public License v3.0 for more details.
//
//  auragram is inspired from Pyroblack <https://github.com/eymarv/pyroblack>
//
//  You should have received a copy of the GNU Affero General Public License v3.0
//  along with auragram.  If not, see <http://www.gnu.org/licenses/>.

//! Short-lived memory of which peer a public username pointed at.
//!
//! `contacts.resolveUsername` is one of the most tightly rate-limited calls,
//! and applications tend to resolve the same few names over and over. Users
//! and channels that pass through the client already carry their username, so
//! a recently seen name can be answered locally.
//!
//! Usernames can be released and taken by someone else, so an entry is only
//! trusted for a short time after it was last seen and is replaced whenever
//! the server shows a different owner.

use crate::storage::PeerKind;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long a username is trusted after it was last seen on a full user or
/// channel object. Kept short on purpose: within this window a name that
/// changed hands would still resolve to its previous owner.
pub(crate) const USERNAME_TTL: Duration = Duration::from_secs(10 * 60);

const USERNAME_CAP: usize = 4096;

#[derive(Clone, Copy)]
struct Entry {
    kind: PeerKind,
    id: i64,
    seen: Instant,
}

#[derive(Default)]
struct State {
    by_name: HashMap<String, Entry>,
    by_owner: HashMap<(u8, i64), String>,
}

#[derive(Default)]
pub(crate) struct UsernameCache {
    state: Mutex<State>,
}

fn normalize(username: &str) -> String {
    username.trim_start_matches('@').to_ascii_lowercase()
}

impl UsernameCache {
    /// Record the username a full user or channel object carries right now.
    /// `None` means the peer currently has no public username, which drops
    /// whatever name was remembered for it.
    pub(crate) fn observe(&self, kind: PeerKind, id: i64, username: Option<&str>, now: Instant) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        let owner = (kind as u8, id);
        let name = username.map(normalize).filter(|name| !name.is_empty());
        if let Some(previous) = state.by_owner.get(&owner) {
            if Some(previous) != name.as_ref() {
                let previous = previous.clone();
                state.by_name.remove(&previous);
                state.by_owner.remove(&owner);
            }
        }
        let Some(name) = name else {
            return;
        };
        // The name may have belonged to someone else until now.
        if let Some(old) = state.by_name.get(&name).copied() {
            let old_owner = (old.kind as u8, old.id);
            if old_owner != owner {
                state.by_owner.remove(&old_owner);
            }
        }
        state.by_owner.insert(owner, name.clone());
        state.by_name.insert(name, Entry { kind, id, seen: now });
        if state.by_name.len() > USERNAME_CAP {
            state.evict_oldest();
        }
    }

    /// The peer a username pointed at, if it was seen recently enough.
    pub(crate) fn lookup(&self, username: &str, now: Instant) -> Option<(PeerKind, i64)> {
        let mut state = self.state.lock().ok()?;
        let name = normalize(username);
        let entry = state.by_name.get(&name).copied()?;
        if now.saturating_duration_since(entry.seen) >= USERNAME_TTL {
            state.by_name.remove(&name);
            state.by_owner.remove(&(entry.kind as u8, entry.id));
            return None;
        }
        Some((entry.kind, entry.id))
    }

    /// Drop a name, for example after the server reports it as unoccupied.
    pub(crate) fn forget(&self, username: &str) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        if let Some(entry) = state.by_name.remove(&normalize(username)) {
            state.by_owner.remove(&(entry.kind as u8, entry.id));
        }
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.state.lock().unwrap().by_name.len()
    }
}

impl State {
    fn evict_oldest(&mut self) {
        let target = USERNAME_CAP * 3 / 4;
        let mut by_age: Vec<(String, Instant)> = self
            .by_name
            .iter()
            .map(|(name, entry)| (name.clone(), entry.seen))
            .collect();
        by_age.sort_unstable_by_key(|(_, seen)| *seen);
        let excess = self.by_name.len().saturating_sub(target);
        for (name, _) in by_age.into_iter().take(excess) {
            if let Some(entry) = self.by_name.remove(&name) {
                self.by_owner.remove(&(entry.kind as u8, entry.id));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_ignores_case_and_a_leading_at_sign() {
        let cache = UsernameCache::default();
        let now = Instant::now();
        cache.observe(PeerKind::User, 7, Some("Durov"), now);
        assert_eq!(cache.lookup("durov", now), Some((PeerKind::User, 7)));
        assert_eq!(cache.lookup("@DUROV", now), Some((PeerKind::User, 7)));
        assert_eq!(cache.lookup("someone_else", now), None);
    }

    #[test]
    fn entries_expire_and_are_refreshed_by_a_new_sighting() {
        let cache = UsernameCache::default();
        let start = Instant::now();
        cache.observe(PeerKind::Channel, 9, Some("news"), start);
        let almost = start + USERNAME_TTL - Duration::from_secs(1);
        assert_eq!(cache.lookup("news", almost), Some((PeerKind::Channel, 9)));

        // Seen again shortly before expiry: the clock restarts.
        cache.observe(PeerKind::Channel, 9, Some("news"), almost);
        let later = start + USERNAME_TTL + Duration::from_secs(30);
        assert_eq!(cache.lookup("news", later), Some((PeerKind::Channel, 9)));

        let expired = almost + USERNAME_TTL;
        assert_eq!(cache.lookup("news", expired), None);
        assert_eq!(cache.len(), 0);
    }

    #[test]
    fn a_name_that_changes_hands_points_at_its_new_owner_only() {
        let cache = UsernameCache::default();
        let now = Instant::now();
        cache.observe(PeerKind::User, 1, Some("shop"), now);
        cache.observe(PeerKind::Channel, 2, Some("shop"), now);
        assert_eq!(cache.lookup("shop", now), Some((PeerKind::Channel, 2)));

        // The first owner later shows up with a different name; that must not
        // disturb the entry now held by the channel.
        cache.observe(PeerKind::User, 1, Some("shop_old"), now);
        assert_eq!(cache.lookup("shop", now), Some((PeerKind::Channel, 2)));
        assert_eq!(cache.lookup("shop_old", now), Some((PeerKind::User, 1)));
    }

    #[test]
    fn a_peer_that_renames_or_drops_its_name_loses_the_old_one() {
        let cache = UsernameCache::default();
        let now = Instant::now();
        cache.observe(PeerKind::User, 5, Some("first"), now);
        cache.observe(PeerKind::User, 5, Some("second"), now);
        assert_eq!(cache.lookup("first", now), None);
        assert_eq!(cache.lookup("second", now), Some((PeerKind::User, 5)));

        cache.observe(PeerKind::User, 5, None, now);
        assert_eq!(cache.lookup("second", now), None);
        assert_eq!(cache.len(), 0);
    }

    #[test]
    fn user_and_channel_ids_do_not_collide() {
        let cache = UsernameCache::default();
        let now = Instant::now();
        cache.observe(PeerKind::User, 3, Some("person"), now);
        cache.observe(PeerKind::Channel, 3, Some("place"), now);
        assert_eq!(cache.lookup("person", now), Some((PeerKind::User, 3)));
        assert_eq!(cache.lookup("place", now), Some((PeerKind::Channel, 3)));
    }

    #[test]
    fn forget_removes_a_name_and_the_cache_stays_bounded() {
        let cache = UsernameCache::default();
        let start = Instant::now();
        cache.observe(PeerKind::User, 1, Some("gone"), start);
        cache.forget("@Gone");
        assert_eq!(cache.lookup("gone", start), None);

        for id in 0..(USERNAME_CAP as i64 + 10) {
            let seen = start + Duration::from_millis(id as u64);
            cache.observe(PeerKind::User, id, Some(&format!("user{id}")), seen);
        }
        assert!(cache.len() <= USERNAME_CAP);
        let now = start + Duration::from_secs(5);
        // The most recent names survive; the oldest were dropped.
        let newest = USERNAME_CAP as i64 + 9;
        assert_eq!(
            cache.lookup(&format!("user{newest}"), now),
            Some((PeerKind::User, newest))
        );
        assert_eq!(cache.lookup("user0", now), None);
    }
}
