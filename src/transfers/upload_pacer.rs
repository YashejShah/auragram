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

use std::time::Duration;
use tokio::sync::Mutex;
use tokio::time::{Instant, sleep};

const BOT_UPLOAD_BYTES_PER_SECOND: f64 = 20.0 * 1024.0 * 1024.0;

#[derive(Default)]
pub(crate) struct UploadPacer {
    next: Mutex<Option<(Instant, Duration)>>,
}

impl UploadPacer {
    pub(crate) async fn acquire(&self, payload_len: usize) {
        let interval = Duration::from_secs_f64(payload_len as f64 / BOT_UPLOAD_BYTES_PER_SECOND);
        loop {
            let remaining = {
                let mut next = self.next.lock().await;
                let now = Instant::now();
                let remaining = remaining_delay(*next, now);
                if remaining.is_zero() {
                    *next = Some((now, interval));
                    return;
                }
                remaining
            };
            // Re-check the shared deadline after waking in case another part got a flood wait.
            sleep(remaining.min(Duration::from_secs(60))).await;
        }
    }

    pub(crate) async fn back_off(&self, delay: Duration) {
        let mut next = self.next.lock().await;
        let now = Instant::now();
        if delay > remaining_delay(*next, now) {
            *next = Some((now, delay));
        }
    }
}

fn remaining_delay(next: Option<(Instant, Duration)>, now: Instant) -> Duration {
    next.map_or(Duration::ZERO, |(started, delay)| {
        delay.saturating_sub(now.saturating_duration_since(started))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn spaces_parts_by_payload_size_without_banking_idle_time() {
        let pacer = UploadPacer::default();
        let start = Instant::now();
        pacer.acquire(512 * 1024).await;
        assert_eq!(Instant::now(), start);
        pacer.acquire(256 * 1024).await;
        let second = Instant::now();
        assert!(
            (Duration::from_millis(25)..=Duration::from_millis(27)).contains(&(second - start))
        );
        pacer.acquire(512 * 1024).await;
        assert!(
            (Duration::from_micros(12_500)..=Duration::from_millis(15))
                .contains(&(Instant::now() - second))
        );

        tokio::time::advance(Duration::from_secs(10)).await;
        let resumed = Instant::now();
        pacer.acquire(512 * 1024).await;
        assert_eq!(Instant::now(), resumed);
        let mut following = std::pin::pin!(pacer.acquire(512 * 1024));
        assert!(futures::poll!(&mut following).is_pending());
    }

    #[tokio::test(start_paused = true)]
    async fn queued_part_rechecks_the_longest_shared_flood_wait() {
        let pacer = UploadPacer::default();
        pacer.acquire(512 * 1024).await;
        let mut queued = std::pin::pin!(pacer.acquire(512 * 1024));
        assert!(futures::poll!(&mut queued).is_pending());
        let started = Instant::now();
        pacer.back_off(Duration::from_secs(90)).await;
        pacer.back_off(Duration::from_secs(1)).await;
        tokio::time::advance(Duration::from_secs(89)).await;
        assert!(futures::poll!(&mut queued).is_pending());
        queued.await;
        assert!(
            (Duration::from_secs(90)..=Duration::from_millis(90_002))
                .contains(&(Instant::now() - started))
        );
    }
}
