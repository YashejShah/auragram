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

use super::{Client, ClientError};
use crate::mtproto::reliable::known_retry_policy;
use crate::mtproto::{RetryPolicy, SessionError};
use crate::tl::generated::{functions, types};
use crate::tl::{TlEntities, TlObject, TlRead, TlWrite};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio::sync::{Mutex, MutexGuard};
use tokio::time::{Instant, sleep_until};

struct FloodBudget {
    remaining: Duration,
    retries: u8,
}

impl FloodBudget {
    fn retry_delay(&mut self, err: &SessionError) -> Option<Duration> {
        if self.remaining.is_zero() || self.retries == 3 {
            return None;
        }
        let delay = err.flood_wait()?.max(Duration::from_secs(1));
        self.remaining = self.remaining.checked_sub(delay)?;
        self.retries += 1;
        Some(delay)
    }
}

async fn with_flood_wait<T, F: Future<Output = Result<T, SessionError>>>(
    limit: Duration,
    mut invoke: impl FnMut() -> F,
) -> Result<T, SessionError> {
    let mut budget = FloodBudget {
        remaining: limit,
        retries: 0,
    };
    loop {
        match invoke().await {
            Ok(result) => return Ok(result),
            Err(error) => {
                let Some(delay) = budget.retry_delay(&error) else {
                    return Err(error);
                };
                tokio::time::sleep(delay).await;
            }
        }
    }
}

const PHONE_LOOKUP_COOLDOWN: Duration = Duration::from_secs(3);

struct PhoneLookupAttempt<'a>(MutexGuard<'a, Option<Instant>>);

impl Drop for PhoneLookupAttempt<'_> {
    fn drop(&mut self) {
        *self.0 = Some(Instant::now() + PHONE_LOOKUP_COOLDOWN);
    }
}

async fn with_phone_lookup_cooldown<T>(
    cooldown: &Mutex<Option<Instant>>,
    lookup: impl Future<Output = T>,
) -> T {
    let slot = cooldown.lock().await;
    if let Some(until) = *slot {
        sleep_until(until).await;
    }
    let _attempt = PhoneLookupAttempt(slot);
    lookup.await
}

struct BorrowedQuery<'a, Q>(&'a Q);

impl<Q: TlObject> TlWrite for BorrowedQuery<'_, Q> {
    fn write_body(&self, out: &mut Vec<u8>) {
        self.0.write_body(out);
    }
}

impl<Q: TlObject> TlObject for BorrowedQuery<'_, Q> {
    const CONSTRUCTOR_ID: u32 = Q::CONSTRUCTOR_ID;
}

impl Client {
    /// Set the cumulative per-invocation flood-wait budget in seconds. Zero
    /// disables explicit flood-wait retries so every `FLOOD_WAIT` surfaces
    /// immediately; a nonzero budget permits at most three waits. The default
    /// is 10 seconds, matching PyroBlack's `SLEEP_THRESHOLD`, so porting apps
    /// see the same automatic sleep-and-retry behavior. Media transfers pace
    /// themselves through the session layer and are unaffected by this budget.
    pub fn set_flood_wait_threshold(&self, seconds: u64) {
        self.rpc_flood_wait_seconds
            .store(seconds, Ordering::Relaxed);
    }

    /// Return the configured cumulative per-invocation flood-wait budget in
    /// seconds.
    pub fn flood_wait_threshold(&self) -> u64 {
        self.rpc_flood_wait_seconds.load(Ordering::Relaxed)
    }

    async fn invoke_rpc_body(
        &self,
        body: Arc<[u8]>,
        content_related: bool,
        timeout: Duration,
        retry: RetryPolicy,
    ) -> Result<bytes::Bytes, ClientError> {
        let limit = Duration::from_secs(self.flood_wait_threshold());
        let primary = self.primary.clone();
        Ok(with_flood_wait(limit, || {
            let body = body.clone();
            let primary = primary.clone();
            async move {
                primary
                    .invoke_bytes_with_retry(body, content_related, timeout, retry)
                    .await
            }
        })
        .await?)
    }

    pub(crate) async fn resolve_phone_rpc(
        &self,
        phone: String,
    ) -> Result<types::ContactsResolvedPeer, ClientError> {
        let query = functions::ContactsResolvePhone { phone };
        // Automatic transport or flood retries could bypass the phone cooldown.
        Ok(with_phone_lookup_cooldown(&self.phone_lookup_until, async {
            self.primary
                .invoke_with_retry(&query, Duration::from_secs(20), RetryPolicy::Never)
                .await
        })
        .await?)
    }

    pub async fn invoke<Q, R>(&self, query: &Q, timeout: Duration) -> Result<R, ClientError>
    where
        Q: TlObject + Sync,
        R: TlRead + TlEntities,
    {
        self.invoke_with_retry(query, timeout, known_retry_policy(Q::CONSTRUCTOR_ID))
            .await
    }

    pub async fn invoke_with_retry<Q, R>(
        &self,
        query: &Q,
        timeout: Duration,
        retry: RetryPolicy,
    ) -> Result<R, ClientError>
    where
        Q: TlObject + Sync,
        R: TlRead + TlEntities,
    {
        let body: Arc<[u8]> = Arc::from(query.object_vec());
        let result = self.invoke_rpc_body(body, true, timeout, retry).await?;
        let mut cursor: &[u8] = result.as_ref();
        let parsed = R::read_body(&mut cursor).map_err(SessionError::from)?;
        // PyroBlack parity: every response is scanned for entities so peers
        // become resolvable without each method caching them by hand.
        let users = parsed.entity_users();
        if !users.is_empty() {
            self.cache_users(users);
        }
        let chats = parsed.entity_chats();
        if !chats.is_empty() {
            self.cache_chats(chats);
        }
        Ok(parsed)
    }

    pub async fn invoke_serialized(
        &self,
        body: &[u8],
        content_related: bool,
        timeout: Duration,
    ) -> Result<Vec<u8>, ClientError> {
        self.invoke_serialized_with_retry(body, content_related, timeout, RetryPolicy::Never)
            .await
    }

    pub async fn invoke_serialized_with_retry(
        &self,
        body: &[u8],
        content_related: bool,
        timeout: Duration,
        retry: RetryPolicy,
    ) -> Result<Vec<u8>, ClientError> {
        self.invoke_rpc_body(Arc::from(body), content_related, timeout, retry)
            .await
            .map(|body| body.to_vec())
    }

    /// Invoke one query with Telegram's per-request no-updates wrapper. This
    /// does not disable unsolicited updates for the session.
    pub async fn invoke_without_updates<Q, R>(
        &self,
        query: &Q,
        timeout: Duration,
    ) -> Result<R, ClientError>
    where
        Q: TlObject + Sync,
        R: TlRead + TlEntities,
    {
        let wrapped = functions::InvokeWithoutUpdates {
            query: BorrowedQuery(query),
        };
        self.invoke_with_retry(&wrapped, timeout, known_retry_policy(Q::CONSTRUCTOR_ID))
            .await
    }

    /// Start an explicit account takeout session. The caller owns the returned
    /// ID and must finish it; takeout is not enabled automatically for other
    /// helper calls.
    pub async fn begin_takeout(
        &self,
        options: &functions::AccountInitTakeoutSession,
    ) -> Result<i64, ClientError> {
        if self.stored().is_bot {
            return Err(ClientError::InvalidArgument(
                "takeout requires a user session",
            ));
        }
        if options.files != options.file_max_size.is_some()
            || options.file_max_size.is_some_and(|max_size| max_size <= 0)
        {
            return Err(ClientError::InvalidArgument(
                "takeout files require a positive file_max_size",
            ));
        }
        let response: types::AccountTakeout = self.invoke(options, Duration::from_secs(20)).await?;
        match response {
            types::AccountTakeout::AccountTakeout(inner) => Ok(inner.id),
        }
    }

    /// Invoke one query scoped to a business connection, exactly as if the
    /// connected business account performed it. The connection ID comes
    /// from a business connection update or `methods::business::get_business_connection`.
    /// The retry policy follows the inner query, matching [`Self::invoke`].
    pub async fn invoke_with_business_connection<Q, R>(
        &self,
        connection_id: &str,
        query: &Q,
        timeout: Duration,
    ) -> Result<R, ClientError>
    where
        Q: TlObject + Sync,
        R: TlRead + TlEntities,
    {
        self.invoke_with_business_connection_and_retry(
            connection_id,
            query,
            timeout,
            known_retry_policy(Q::CONSTRUCTOR_ID),
        )
        .await
    }

    /// [`Self::invoke_with_business_connection`] with an explicit retry
    /// policy. Mutating business operations should pass
    /// [`RetryPolicy::Never`].
    pub async fn invoke_with_business_connection_and_retry<Q, R>(
        &self,
        connection_id: &str,
        query: &Q,
        timeout: Duration,
        retry: RetryPolicy,
    ) -> Result<R, ClientError>
    where
        Q: TlObject + Sync,
        R: TlRead + TlEntities,
    {
        let wrapped = functions::InvokeWithBusinessConnection {
            connection_id: connection_id.to_string(),
            query: BorrowedQuery(query),
        };
        self.invoke_with_retry(&wrapped, timeout, retry).await
    }

    /// Invoke one query inside an explicit takeout session using the inner
    /// query's retry classification.
    pub async fn invoke_with_takeout<Q, R>(
        &self,
        takeout_id: i64,
        query: &Q,
        timeout: Duration,
    ) -> Result<R, ClientError>
    where
        Q: TlObject + Sync,
        R: TlRead + TlEntities,
    {
        let wrapped = functions::InvokeWithTakeout {
            takeout_id,
            query: BorrowedQuery(query),
        };
        self.invoke_with_retry(&wrapped, timeout, known_retry_policy(Q::CONSTRUCTOR_ID))
            .await
    }

    /// Finish an explicit takeout session. The ``success`` flag is passed to
    /// Telegram unchanged, and the returned boolean is Telegram's finish
    /// result.
    pub async fn finish_takeout(
        &self,
        takeout_id: i64,
        success: bool,
    ) -> Result<bool, ClientError> {
        self.invoke_with_takeout(
            takeout_id,
            &functions::AccountFinishTakeoutSession { success },
            Duration::from_secs(20),
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entity_scan_extracts_response_users_and_chats() {
        use crate::tl::generated::types::ctor;
        let user: types::User = ctor::UserEmpty { id: 42 }.into();
        let chat: types::Chat = ctor::ChatEmpty { id: 77 }.into();
        let updates: types::Updates = ctor::Updates {
            updates: vec![],
            users: vec![user],
            chats: vec![chat],
            date: 0,
            seq: 0,
        }
        .into();
        assert_eq!(updates.entity_users().len(), 1);
        assert_eq!(updates.entity_chats().len(), 1);
        // Variants without entity arrays scan as empty, as do non-container
        // responses and primitive results.
        let too_long: types::Updates = ctor::UpdatesTooLong {}.into();
        assert!(too_long.entity_users().is_empty());
        assert!(too_long.entity_chats().is_empty());
        assert!(true.entity_users().is_empty());
    }

    #[test]
    fn entity_scan_reaches_entities_nested_in_boxed_updates_fields() {
        use crate::tl::generated::types::ctor;
        // The createChat response shape: entities live one level down inside
        // a Box<types::Updates> field. Extraction through the top-level enum
        // must reach them; an empty blanket impl on Box<T> once shadowed the
        // delegating impl and silently emptied this exact path.
        let chat: types::Chat = ctor::ChatEmpty { id: 77 }.into();
        let inner: types::Updates = ctor::Updates {
            updates: vec![],
            users: vec![],
            chats: vec![chat],
            date: 0,
            seq: 0,
        }
        .into();
        let invited: types::MessagesInvitedUsers = ctor::MessagesInvitedUsers {
            updates: Box::new(inner),
            missing_invitees: vec![],
        }
        .into();
        assert_eq!(invited.entity_chats().len(), 1);
        assert!(invited.entity_users().is_empty());
    }

    #[test]
    fn business_connection_wrapper_serializes_inner_query_inline() {
        use crate::tl::TlObject;
        use crate::tl::generated::types::ctor;
        let inner = functions::PaymentsGetStarsStatus {
            peer: Box::new(ctor::InputPeerSelf {}.into()),
            ton: false,
        };
        let wrapped = functions::InvokeWithBusinessConnection {
            connection_id: "conn-1".to_string(),
            query: BorrowedQuery(&inner),
        };
        let bytes = wrapped.object_vec();
        // Layout: wrapper constructor, then the connection string, then the
        // inner query with its own constructor inline.
        let wrapper_id = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        assert_eq!(
            wrapper_id,
            functions::InvokeWithBusinessConnection::<
                BorrowedQuery<'_, functions::PaymentsGetStarsStatus>,
            >::CONSTRUCTOR_ID
        );
        let standalone = inner.object_vec();
        assert!(
            bytes
                .windows(standalone.len())
                .any(|w| w == standalone.as_slice())
        );
    }

    fn flood_wait(seconds: &str) -> SessionError {
        SessionError::Rpc {
            code: 420,
            message: format!("FLOOD_WAIT_{seconds}"),
        }
    }

    #[test]
    fn flood_budget_enforces_threshold_cumulative_limit_and_attempts() {
        let err = flood_wait("4");
        let mut disabled = FloodBudget {
            remaining: Duration::ZERO,
            retries: 0,
        };
        assert_eq!(disabled.retry_delay(&err), None);

        let mut over_budget = FloodBudget {
            remaining: Duration::from_secs(3),
            retries: 0,
        };
        assert_eq!(over_budget.retry_delay(&err), None);

        let mut cumulative = FloodBudget {
            remaining: Duration::from_secs(10),
            retries: 0,
        };
        assert_eq!(cumulative.retry_delay(&err), Some(Duration::from_secs(4)));
        assert_eq!(cumulative.retry_delay(&err), Some(Duration::from_secs(4)));
        assert_eq!(cumulative.retry_delay(&err), None);

        let one_second = flood_wait("1");
        let mut attempts = FloodBudget {
            remaining: Duration::from_secs(100),
            retries: 0,
        };
        for _ in 0..3 {
            assert_eq!(
                attempts.retry_delay(&one_second),
                Some(Duration::from_secs(1))
            );
        }
        assert_eq!(attempts.retry_delay(&one_second), None);
    }

    #[test]
    fn flood_budget_rejects_ambiguous_and_nonflood_errors() {
        let source = flood_wait("2");
        let wrapped = SessionError::OutcomeUnknown {
            source: Box::new(source),
        };
        let mut budget = FloodBudget {
            remaining: Duration::from_secs(10),
            retries: 0,
        };
        assert_eq!(budget.retry_delay(&wrapped), None);

        let wrong_code = SessionError::Rpc {
            code: 400,
            message: "FLOOD_WAIT_2".into(),
        };
        assert_eq!(budget.retry_delay(&wrong_code), None);
    }

    #[test]
    fn borrowed_query_wrapper_wire_bytes_keep_inner_constructor() {
        let query = functions::HelpGetConfig {};
        let wrapped = functions::InvokeWithoutUpdates {
            query: BorrowedQuery(&query),
        };
        let bytes = wrapped.object_vec();
        assert_eq!(&bytes[..4], &0xbf9459b7u32.to_le_bytes());
        assert_eq!(
            &bytes[4..8],
            &functions::HelpGetConfig::CONSTRUCTOR_ID.to_le_bytes()
        );
        assert_eq!(bytes.len(), 8);
    }

    #[test]
    fn takeout_wrapper_wire_bytes_use_schema_constructor_and_endianness() {
        let query = functions::HelpGetConfig {};
        let wrapped = functions::InvokeWithTakeout {
            takeout_id: 0x0102_0304_0506_0708,
            query: BorrowedQuery(&query),
        };
        let bytes = wrapped.object_vec();
        assert_eq!(&bytes[..4], &0xaca9fd2eu32.to_le_bytes());
        assert_eq!(&bytes[4..12], &0x0102_0304_0506_0708i64.to_le_bytes());
        assert_eq!(
            &bytes[12..16],
            &functions::HelpGetConfig::CONSTRUCTOR_ID.to_le_bytes()
        );
        assert_eq!(bytes.len(), 16);
    }

    #[tokio::test]
    async fn phone_lookup_holds_the_slot_and_cancellation_starts_cooldown() {
        let cooldown = Mutex::new(None);
        let mut active = Box::pin(with_phone_lookup_cooldown(
            &cooldown,
            std::future::pending::<()>(),
        ));
        assert!(futures::poll!(&mut active).is_pending());
        assert!(cooldown.try_lock().is_err());
        drop(active);
        assert!(cooldown.try_lock().unwrap().is_some());

        let mut waiter = Box::pin(with_phone_lookup_cooldown(&cooldown, async {
            panic!("lookup started during the cooldown");
        }));
        assert!(futures::poll!(&mut waiter).is_pending());
        drop(waiter);
        assert!(cooldown.try_lock().unwrap().is_some());
    }

    #[tokio::test]
    async fn completed_phone_lookup_sets_cooldown_even_on_error() {
        let cooldown = Mutex::new(None);
        let before = Instant::now();
        assert_eq!(
            with_phone_lookup_cooldown(&cooldown, std::future::ready(Err::<(), _>("error"))).await,
            Err("error")
        );
        let until = (*cooldown.try_lock().unwrap()).unwrap();
        assert!(until >= before + PHONE_LOOKUP_COOLDOWN);
    }
}
