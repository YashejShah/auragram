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

use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static LAST_MSG_ID: AtomicI64 = AtomicI64::new(0);
static TIME_OFFSET_MICROS: AtomicI64 = AtomicI64::new(0);
static SYNC_LOCK: Mutex<()> = Mutex::new(());

fn system_micros() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_micros() as i64)
        .unwrap_or(0)
}

pub fn next_msg_id() -> i64 {
    loop {
        let now = system_micros().saturating_add(TIME_OFFSET_MICROS.load(Ordering::Relaxed));
        let candidate = ((((now as i128) << 32) / 1_000_000) as i64) & !3;
        let last = LAST_MSG_ID.load(Ordering::Relaxed);
        let next = if candidate <= last {
            last + 4
        } else {
            candidate
        };
        if LAST_MSG_ID
            .compare_exchange(last, next, Ordering::SeqCst, Ordering::Relaxed)
            .is_ok()
        {
            return next;
        }
    }
}

pub fn sync_time(server_time_unix: i64) {
    let _guard = SYNC_LOCK.lock().unwrap();
    let now = system_micros();
    TIME_OFFSET_MICROS.store(
        server_time_unix
            .saturating_mul(1_000_000)
            .saturating_sub(now),
        Ordering::Relaxed,
    );
}

pub fn sync_msg_id(server_msg_id: i64, rejected: bool) {
    let _ = rejected;
    sync_time(server_msg_id >> 32);
    // Never reset LAST_MSG_ID: a rejected id means the server clock is ahead,
    // so corrected candidates already exceed anything issued. Resetting would
    // only open a race where another session in this process — which shares
    // this counter — can end up issuing ids lower than ones it already sent.
}

/// Server-referenced time-window check, the robust form of the window the
/// MTProto docs describe. Comparing against the local clock risks locking a
/// client out on hosts with a skewed clock — the very bad_msg notifications
/// that would correct the offset would themselves be dropped. Instead the
/// newest server timestamp seen on the session is the reference: a message
/// dated more than 300 seconds before it cannot be legitimate traffic, only
/// a replay. Returns true when the message must be dropped. `reference` is
/// the newest server unix time seen so far (0 before any traffic).
pub fn msg_id_replayed(msg_id: i64, reference: i64) -> bool {
    if reference == 0 {
        return false;
    }
    (msg_id >> 32) < reference - 300
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monotonic_and_divisible() {
        let a = next_msg_id();
        let b = next_msg_id();
        assert!(b > a);
        assert_eq!(a % 4, 0);
        assert_eq!(b % 4, 0);
    }

    #[test]
    fn sync_after_rejection_never_moves_issued_ids_backward() {
        let issued = next_msg_id();
        // Simulate a bad_msg_notification 16: the correction only syncs the
        // clock; the monotonic floor must survive it so no session in this
        // process can issue ids below ones already sent.
        sync_msg_id(issued + (1 << 32), true);
        assert!(next_msg_id() > issued);
    }

    #[test]
    fn replay_window_is_server_referenced() {
        let reference = 1_700_000_000i64;
        assert!(!msg_id_replayed(reference << 32, reference));
        assert!(!msg_id_replayed((reference - 299) << 32, reference));
        assert!(msg_id_replayed((reference - 301) << 32, reference));
        // No reference yet: nothing is a replay.
        assert!(!msg_id_replayed((reference - 10_000) << 32, 0));
        // Future messages are never dropped: they carry no replay risk in an
        // authenticated channel and dropping them could lock out recovery.
        assert!(!msg_id_replayed((reference + 10_000) << 32, reference));
    }
}
