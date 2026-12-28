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

use super::history::{cache_messages_response, history_request, messages_response_count};
use crate::storage::PeerKind;
use crate::tl::generated::{functions, types};
use crate::{Client, ClientError, RetryPolicy};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

pub(super) fn validate_saved_scope(
    is_bot: bool,
    parent: Option<&types::InputPeer>,
    peer: &types::InputPeer,
) -> Result<(), ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "saved dialogs require a user session",
        ));
    }
    if matches!(peer, types::InputPeer::InputPeerEmpty(_))
        || matches!(parent, Some(types::InputPeer::InputPeerEmpty(_)))
    {
        return Err(ClientError::InvalidArgument(
            "saved dialogs require concrete parent and topic peers when specified",
        ));
    }
    Ok(())
}

/// Mark messages in a channel direct-message topic read through `max_id` (inclusive).
/// Pass 0 to mark the whole topic read. `parent_peer` is the linked direct-message
/// group (monoforum), and `topic_peer` identifies the topic. Requires a user session.
pub async fn read_direct_message_topic(
    client: Arc<Client>,
    parent_peer: types::InputPeer,
    topic_peer: types::InputPeer,
    max_id: i32,
) -> Result<bool, ClientError> {
    let request =
        read_direct_message_topic_request(client.stored().is_bot, parent_peer, topic_peer, max_id)?;
    client.invoke(&request, Duration::from_secs(20)).await
}

fn read_direct_message_topic_request(
    is_bot: bool,
    parent_peer: types::InputPeer,
    topic_peer: types::InputPeer,
    max_id: i32,
) -> Result<functions::MessagesReadSavedHistory, ClientError> {
    validate_saved_scope(is_bot, Some(&parent_peer), &topic_peer)?;
    if max_id < 0 {
        return Err(ClientError::InvalidArgument(
            "direct-message read max_id must be nonnegative",
        ));
    }
    Ok(functions::MessagesReadSavedHistory {
        parent_peer: Box::new(parent_peer),
        peer: Box::new(topic_peer),
        max_id,
    })
}

/// Set or clear a channel direct-message topic's manual unread mark.
/// This does not advance the read position. Pass the linked direct-message group
/// as `parent_peer`, and the resolved topic as `topic_peer`. Requires a user session.
pub async fn mark_direct_message_topic_unread(
    client: Arc<Client>,
    parent_peer: types::InputPeer,
    topic_peer: types::InputPeer,
    unread: bool,
) -> Result<bool, ClientError> {
    validate_saved_scope(client.stored().is_bot, Some(&parent_peer), &topic_peer)?;
    let peer = types::ctor::InputDialogPeer {
        peer: Box::new(topic_peer),
    }
    .into();
    super::interactions::mark_dialog_unread(client, peer, unread, Some(parent_peer)).await
}

/// List manually unread-marked dialogs from a user session.
/// Pass `None` for ordinary dialogs or the linked direct-message group for its
/// topics. These marks are separate from unread message counts.
pub async fn get_dialog_unread_marks(
    client: Arc<Client>,
    parent_peer: Option<types::InputPeer>,
) -> Result<Vec<types::DialogPeer>, ClientError> {
    let request = dialog_unread_marks_request(client.stored().is_bot, parent_peer)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::RetrySafe)
        .await
}

fn dialog_unread_marks_request(
    is_bot: bool,
    parent_peer: Option<types::InputPeer>,
) -> Result<functions::MessagesGetDialogUnreadMarks, ClientError> {
    if is_bot || matches!(parent_peer, Some(types::InputPeer::InputPeerEmpty(_))) {
        return Err(ClientError::InvalidArgument(
            "unread marks require a user session and a concrete parent peer when specified",
        ));
    }
    Ok(functions::MessagesGetDialogUnreadMarks {
        parent_peer: parent_peer.map(Box::new),
    })
}

pub(super) fn saved_history_request(
    parent: Option<types::InputPeer>,
    request: functions::MessagesGetHistory,
) -> functions::MessagesGetSavedHistory {
    functions::MessagesGetSavedHistory {
        parent_peer: parent.map(Box::new),
        peer: request.peer,
        offset_id: request.offset_id,
        offset_date: request.offset_date,
        add_offset: request.add_offset,
        limit: request.limit,
        max_id: request.max_id,
        min_id: request.min_id,
        hash: request.hash,
    }
}

pub(super) async fn fetch_saved_history(
    client: &Client,
    request: functions::MessagesGetSavedHistory,
) -> Result<types::MessagesMessages, ClientError> {
    let response = client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::RetrySafe)
        .await?;
    cache_messages_response(client, &response);
    Ok(response)
}

/// Return Telegram's reported message count for a Saved Messages dialog or
/// channel direct-message topic. Requires a user session; counts can be inexact.
/// Pass the linked direct-message group as `parent_peer` for a channel topic,
/// or `None` for Saved Messages.
pub async fn get_saved_history_count(
    client: Arc<Client>,
    parent_peer: Option<types::InputPeer>,
    peer: types::InputPeer,
) -> Result<usize, ClientError> {
    validate_saved_scope(client.stored().is_bot, parent_peer.as_ref(), &peer)?;
    let response = fetch_saved_history(
        &client,
        saved_history_request(parent_peer, history_request(peer, 0, 1)),
    )
    .await?;
    messages_response_count(&response)
}

/// Fetch raw dialog metadata for selected Saved Messages peers or direct-message
/// topics, not an exhaustive list. Pass the linked direct-message group as
/// `parent_peer` for a channel, or `None` for Saved Messages. Returned entries
/// need not match the input count or order.
pub async fn get_saved_dialogs_by_id(
    client: Arc<Client>,
    parent_peer: Option<types::InputPeer>,
    peers: Vec<types::InputPeer>,
) -> Result<types::MessagesSavedDialogs, ClientError> {
    let request = saved_dialogs_request(client.stored().is_bot, parent_peer, peers)?;
    let response = client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::RetrySafe)
        .await?;
    if matches!(
        &response,
        types::MessagesSavedDialogs::MessagesSavedDialogsNotModified(_)
    ) {
        return Err(ClientError::UnexpectedResponse);
    }
    cache_saved_dialogs(&client, &response);
    Ok(response)
}

fn cache_saved_dialogs(client: &Client, response: &types::MessagesSavedDialogs) {
    match response {
        types::MessagesSavedDialogs::MessagesSavedDialogs(page) => {
            client.cache_chats(&page.chats);
            client.cache_users(&page.users);
        }
        types::MessagesSavedDialogs::MessagesSavedDialogsSlice(page) => {
            client.cache_chats(&page.chats);
            client.cache_users(&page.users);
        }
        types::MessagesSavedDialogs::MessagesSavedDialogsNotModified(_) => {}
    }
}

fn saved_dialogs_request(
    is_bot: bool,
    parent_peer: Option<types::InputPeer>,
    peers: Vec<types::InputPeer>,
) -> Result<functions::MessagesGetSavedDialogsByID, ClientError> {
    if peers.is_empty() {
        return Err(ClientError::InvalidArgument(
            "saved dialog lookup requires at least one peer",
        ));
    }
    for peer in &peers {
        validate_saved_scope(is_bot, parent_peer.as_ref(), peer)?;
    }
    Ok(functions::MessagesGetSavedDialogsByID {
        parent_peer: parent_peer.map(Box::new),
        ids: peers,
    })
}

struct SavedOffset {
    peer: types::InputPeer,
    id: i32,
    date: i32,
}

enum SavedCursor {
    First,
    UnpinnedStart,
    After(SavedOffset),
    Done,
    Stalled,
}

type SavedOffsetKey = (u8, i64, i32, i32);

fn saved_list_request(
    parent: Option<&types::InputPeer>,
    exclude_pinned: bool,
    offset: Option<&SavedOffset>,
    limit: i32,
) -> functions::MessagesGetSavedDialogs {
    let (peer, id, date) = match offset {
        Some(value) => (value.peer.clone(), value.id, value.date),
        None => (types::ctor::InputPeerEmpty {}.into(), 0, 0),
    };
    functions::MessagesGetSavedDialogs {
        exclude_pinned,
        parent_peer: parent.cloned().map(Box::new),
        offset_date: date,
        offset_id: id,
        offset_peer: Box::new(peer),
        limit,
        hash: 0,
    }
}

async fn fetch_saved_dialogs(
    client: &Client,
    request: functions::MessagesGetSavedDialogs,
) -> Result<types::MessagesSavedDialogs, ClientError> {
    let response = client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::RetrySafe)
        .await?;
    cache_saved_dialogs(client, &response);
    Ok(response)
}

/// Return Telegram's reported count of Saved Messages dialogs or channel
/// direct-message topics without walking the pages. Counts may be inexact.
/// Use the linked direct-message group as parent for channel topics.
pub async fn get_saved_dialogs_count(
    client: Arc<Client>,
    parent_peer: Option<types::InputPeer>,
) -> Result<usize, ClientError> {
    validate_saved_scope(
        client.stored().is_bot,
        parent_peer.as_ref(),
        &types::ctor::InputPeerSelf {}.into(),
    )?;
    let response = fetch_saved_dialogs(
        &client,
        saved_list_request(parent_peer.as_ref(), false, None, 1),
    )
    .await?;
    saved_dialog_count(&response)
}

fn saved_dialog_count(response: &types::MessagesSavedDialogs) -> Result<usize, ClientError> {
    let count = match response {
        types::MessagesSavedDialogs::MessagesSavedDialogs(page) => return Ok(page.dialogs.len()),
        types::MessagesSavedDialogs::MessagesSavedDialogsSlice(page) => page.count,
        types::MessagesSavedDialogs::MessagesSavedDialogsNotModified(page) => page.count,
    };
    usize::try_from(count).map_err(|_| ClientError::UnexpectedResponse)
}

/// Lazy, raw pages of Saved Messages dialogs or channel direct-message topics.
/// Entries can move or repeat between requests as the list changes.
pub struct SavedDialogPager {
    client: Arc<Client>,
    parent_peer: Option<types::InputPeer>,
    page_size: i32,
    cursor: SavedCursor,
    seen: HashSet<SavedOffsetKey>,
}

impl SavedDialogPager {
    /// Start a user-session listing. Use `None` for Saved Messages, or the
    /// linked direct-message group (not the broadcast channel) as the parent.
    /// The page size must be between 1 and 100. Construction is offline.
    pub fn new(
        client: Arc<Client>,
        parent_peer: Option<types::InputPeer>,
        page_size: i32,
    ) -> Result<Self, ClientError> {
        validate_saved_scope(
            client.stored().is_bot,
            parent_peer.as_ref(),
            &types::ctor::InputPeerSelf {}.into(),
        )?;
        if !(1..=100).contains(&page_size) {
            return Err(ClientError::InvalidArgument(
                "saved dialog page size must be between 1 and 100",
            ));
        }
        Ok(Self {
            client,
            parent_peer,
            page_size,
            cursor: SavedCursor::First,
            seen: HashSet::new(),
        })
    }

    /// Fetch the next result page. RPC failures leave the request retryable.
    /// A nonempty page without a usable cursor is returned, then the next call
    /// fails with `UnexpectedResponse` instead of silently truncating the list.
    pub async fn next_page(&mut self) -> Result<Option<types::MessagesSavedDialogs>, ClientError> {
        let (first, offset) = match &self.cursor {
            SavedCursor::First => (true, None),
            SavedCursor::UnpinnedStart => (false, None),
            SavedCursor::After(offset) => (false, Some(offset)),
            SavedCursor::Done => return Ok(None),
            SavedCursor::Stalled => return Err(ClientError::UnexpectedResponse),
        };
        let response = fetch_saved_dialogs(
            &self.client,
            saved_list_request(self.parent_peer.as_ref(), !first, offset, self.page_size),
        )
        .await?;
        let (dialogs, messages, full) = match &response {
            types::MessagesSavedDialogs::MessagesSavedDialogs(page) => {
                (&page.dialogs, &page.messages, true)
            }
            types::MessagesSavedDialogs::MessagesSavedDialogsSlice(page) => {
                (&page.dialogs, &page.messages, false)
            }
            types::MessagesSavedDialogs::MessagesSavedDialogsNotModified(_) => {
                self.cursor = SavedCursor::Stalled;
                return Err(ClientError::UnexpectedResponse);
            }
        };
        self.cursor = advance_saved_page(
            first,
            full,
            dialogs,
            messages,
            &mut self.seen,
            |kind, id| saved_cursor_peer(&self.client, kind, id),
        );
        if dialogs.is_empty() {
            return Ok(None);
        }
        Ok(Some(response))
    }
}

fn saved_cursor_peer(client: &Client, kind: PeerKind, id: i64) -> Option<types::InputPeer> {
    match kind {
        PeerKind::Group => Some(types::ctor::InputPeerChat { chat_id: id }.into()),
        PeerKind::User if u64::try_from(id) == Ok(client.stored().user_id) => {
            Some(types::ctor::InputPeerSelf {}.into())
        }
        _ => client.input_peer_of_kind(kind, id),
    }
}

fn advance_saved_page(
    first: bool,
    full: bool,
    dialogs: &[types::SavedDialog],
    messages: &[types::Message],
    seen: &mut HashSet<SavedOffsetKey>,
    resolve: impl FnOnce(PeerKind, i64) -> Option<types::InputPeer>,
) -> SavedCursor {
    if dialogs.is_empty() {
        return SavedCursor::Done;
    }
    let tail = dialogs.iter().rev().find_map(|dialog| match dialog {
        types::SavedDialog::SavedDialog(value) if !value.pinned => {
            Some((&*value.peer, value.top_message))
        }
        types::SavedDialog::MonoForumDialog(value) => Some((&*value.peer, value.top_message)),
        _ => None,
    });
    if first && tail.is_none() {
        return SavedCursor::UnpinnedStart;
    }
    if full {
        return SavedCursor::Done;
    }
    let Some((peer, id)) = tail else {
        return SavedCursor::Stalled;
    };
    let (kind, peer_id) = match peer {
        types::Peer::PeerUser(value) => (PeerKind::User, value.user_id),
        types::Peer::PeerChat(value) => (PeerKind::Group, value.chat_id),
        types::Peer::PeerChannel(value) => (PeerKind::Channel, value.channel_id),
    };
    if peer_id <= 0 || id <= 0 {
        return SavedCursor::Stalled;
    }
    // Message IDs belong to the shared Saved Messages or monoforum chat,
    // whereas the cursor peer is the source or topic peer.
    let Some(date) = messages.iter().find_map(|message| match message {
        types::Message::Message(value) if value.id == id && value.date > 0 => Some(value.date),
        types::Message::MessageService(value) if value.id == id && value.date > 0 => {
            Some(value.date)
        }
        _ => None,
    }) else {
        return SavedCursor::Stalled;
    };
    let Some(peer) = resolve(kind, peer_id) else {
        return SavedCursor::Stalled;
    };
    if !seen.insert((kind as u8, peer_id, id, date)) {
        return SavedCursor::Stalled;
    }
    SavedCursor::After(SavedOffset { peer, id, date })
}

/// Delete messages from a Saved Messages dialog or a channel
/// direct-message topic. With no parent peer this targets your own Saved
/// Messages; with the monoforum as parent it deletes a topic's history.
/// `max_id` is the inclusive upper bound and 0 deletes everything, with
/// optional date bounds narrowing the range. Deletion is destructive and
/// not retried. Requires a user session.
pub async fn delete_saved_history(
    client: Arc<Client>,
    parent_peer: Option<types::InputPeer>,
    peer: types::InputPeer,
    max_id: i32,
    min_date: Option<i32>,
    max_date: Option<i32>,
) -> Result<types::MessagesAffectedHistory, ClientError> {
    validate_saved_scope(client.stored().is_bot, parent_peer.as_ref(), &peer)?;
    if max_id < 0 {
        return Err(ClientError::InvalidArgument(
            "saved history deletion requires a nonnegative message bound",
        ));
    }
    let request = functions::MessagesDeleteSavedHistory {
        parent_peer: parent_peer.map(Box::new),
        peer: Box::new(peer),
        max_id,
        min_date,
        max_date,
    };
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use types::ctor;

    #[test]
    fn delete_saved_history_wire_round_trip() {
        use crate::tl::{TlRead, TlWrite};
        let peer: types::InputPeer = types::ctor::InputPeerSelf {}.into();
        let request = functions::MessagesDeleteSavedHistory {
            parent_peer: None,
            peer: Box::new(peer),
            max_id: 0,
            min_date: Some(10),
            max_date: Some(20),
        };
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesDeleteSavedHistory::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.max_id, 0);
        assert_eq!(decoded.min_date, Some(10));
        assert_eq!(decoded.max_date, Some(20));
        assert!(decoded.parent_peer.is_none());
    }

    #[test]
    fn direct_message_read_uses_distinct_parent_and_topic_and_validates_boundary() {
        let parent: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 99,
            access_hash: 8,
        }
        .into();
        let topic: types::InputPeer = ctor::InputPeerUser {
            user_id: 42,
            access_hash: 9,
        }
        .into();
        for max_id in [0, 73] {
            let request =
                read_direct_message_topic_request(false, parent.clone(), topic.clone(), max_id)
                    .unwrap();
            assert_eq!(*request.parent_peer, parent);
            assert_eq!(*request.peer, topic);
            assert_eq!(request.max_id, max_id);
        }
        assert!(
            read_direct_message_topic_request(false, parent.clone(), topic.clone(), -1).is_err()
        );
        assert!(
            read_direct_message_topic_request(true, parent.clone(), topic.clone(), 73).is_err()
        );
        assert!(
            read_direct_message_topic_request(false, ctor::InputPeerEmpty {}.into(), topic, 73)
                .is_err()
        );
        assert!(
            read_direct_message_topic_request(false, parent, ctor::InputPeerEmpty {}.into(), 73)
                .is_err()
        );
    }

    #[test]
    fn unread_mark_lookup_distinguishes_main_dialogs_from_topic_scope() {
        let parent: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 99,
            access_hash: 8,
        }
        .into();
        assert!(
            dialog_unread_marks_request(false, None)
                .unwrap()
                .parent_peer
                .is_none()
        );
        let scoped = dialog_unread_marks_request(false, Some(parent.clone())).unwrap();
        assert_eq!(scoped.parent_peer.as_deref(), Some(&parent));
        assert!(dialog_unread_marks_request(false, Some(ctor::InputPeerEmpty {}.into())).is_err());
        assert!(dialog_unread_marks_request(true, None).is_err());
    }

    fn message(peer: types::Peer, id: i32, date: i32) -> types::Message {
        ctor::MessageService {
            out: false,
            mentioned: false,
            media_unread: false,
            reactions_are_possible: false,
            silent: false,
            post: false,
            legacy: false,
            id,
            from_id: None,
            peer_id: Box::new(peer),
            saved_peer_id: None,
            reply_to: None,
            date,
            action: Box::new(ctor::MessageActionEmpty {}.into()),
            reactions: None,
            ttl_period: None,
        }
        .into()
    }

    #[test]
    fn saved_dialog_continuation_uses_topic_peer_and_shared_chat_message_id() {
        let topic: types::Peer = ctor::PeerUser { user_id: 42 }.into();
        let parent: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 99,
            access_hash: 8,
        }
        .into();
        let shared_chat: types::Peer = ctor::PeerChannel { channel_id: 99 }.into();
        let dialogs = [ctor::MonoForumDialog {
            unread_mark: false,
            nopaid_messages_exception: false,
            peer: Box::new(topic),
            top_message: 25,
            read_inbox_max_id: 0,
            read_outbox_max_id: 0,
            unread_count: 0,
            unread_reactions_count: 0,
            draft: None,
        }
        .into()];
        let messages = [
            message(shared_chat.clone(), 26, 555),
            message(shared_chat, 25, 444),
        ];
        let resolve = |kind, id| {
            assert_eq!((kind, id), (PeerKind::User, 42));
            Some(
                ctor::InputPeerUser {
                    user_id: id,
                    access_hash: 7,
                }
                .into(),
            )
        };
        let mut seen = HashSet::new();
        let SavedCursor::After(offset) =
            advance_saved_page(true, false, &dialogs, &messages, &mut seen, resolve)
        else {
            panic!("expected a continuation");
        };
        let request = saved_list_request(Some(&parent), true, Some(&offset), 50);
        assert_eq!(
            (
                request.offset_id,
                request.offset_date,
                request.limit,
                request.hash
            ),
            (25, 444, 50, 0)
        );
        assert_eq!(request.parent_peer.as_deref(), Some(&parent));
        assert_eq!(*request.offset_peer, offset.peer);
        assert!(request.exclude_pinned);
        assert!(matches!(
            advance_saved_page(false, false, &dialogs, &messages, &mut seen, resolve),
            SavedCursor::Stalled
        ));
        assert!(matches!(
            advance_saved_page(false, true, &dialogs, &[], &mut seen, |_, _| panic!()),
            SavedCursor::Done
        ));
    }

    #[test]
    fn pinned_only_first_page_restarts_without_a_cursor() {
        let peer = ctor::PeerUser { user_id: 42 }.into();
        let dialogs = [ctor::SavedDialog {
            pinned: true,
            peer: Box::new(peer),
            top_message: 5,
        }
        .into()];
        let mut seen = HashSet::new();
        assert!(matches!(
            advance_saved_page(true, true, &dialogs, &[], &mut seen, |_, _| panic!()),
            SavedCursor::UnpinnedStart
        ));
        assert!(matches!(
            advance_saved_page(false, false, &dialogs, &[], &mut seen, |_, _| panic!()),
            SavedCursor::Stalled
        ));
        let request = saved_list_request(None, true, None, 20);
        assert!(request.exclude_pinned && request.parent_peer.is_none());
        assert_eq!((request.offset_id, request.offset_date), (0, 0));
        assert!(matches!(
            request.offset_peer.as_ref(),
            types::InputPeer::InputPeerEmpty(_)
        ));
    }

    #[test]
    fn saved_history_preserves_offsets_and_only_adds_the_parent_scope() {
        let topic: types::InputPeer = ctor::InputPeerUser {
            user_id: 55,
            access_hash: 7,
        }
        .into();
        let parent: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 99,
            access_hash: 8,
        }
        .into();
        let request = functions::MessagesGetHistory {
            peer: Box::new(topic.clone()),
            offset_id: 25,
            offset_date: 600,
            add_offset: -4,
            limit: 4,
            max_id: 70,
            min_id: 12,
            hash: 0,
        };
        let saved = saved_history_request(None, request.clone());
        let direct = saved_history_request(Some(parent.clone()), request);
        assert!(saved.parent_peer.is_none());
        assert_eq!(direct.parent_peer.as_deref(), Some(&parent));
        for request in [saved, direct] {
            assert_eq!(*request.peer, topic);
            assert_eq!(
                (
                    request.offset_id,
                    request.offset_date,
                    request.add_offset,
                    request.limit,
                    request.max_id,
                    request.min_id,
                    request.hash
                ),
                (25, 600, -4, 4, 70, 12, 0)
            );
        }
    }

    #[test]
    fn saved_dialog_lookup_rejects_empty_peers_without_guessing_ids() {
        let peer: types::InputPeer = ctor::InputPeerSelf {}.into();
        let empty: types::InputPeer = ctor::InputPeerEmpty {}.into();
        let parent: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 99,
            access_hash: 8,
        }
        .into();
        assert!(saved_dialogs_request(false, None, vec![]).is_err());
        assert!(saved_dialogs_request(false, None, vec![peer.clone(), empty.clone()]).is_err());
        assert!(saved_dialogs_request(false, Some(empty), vec![peer.clone()]).is_err());
        assert!(saved_dialogs_request(true, None, vec![peer.clone()]).is_err());
        let request =
            saved_dialogs_request(false, Some(parent.clone()), vec![peer.clone()]).unwrap();
        assert_eq!(request.parent_peer.as_deref(), Some(&parent));
        assert_eq!(request.ids, vec![peer]);
    }
}
