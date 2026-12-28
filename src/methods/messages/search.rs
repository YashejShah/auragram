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

use super::history::{cache_messages_response, history_message_id, messages_response_count};
use crate::storage::PeerKind;
use crate::tl::generated::{functions, types};
use crate::{Client, ClientError, RetryPolicy};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

/// Filters applied to both in-chat search and its server-reported count.
#[derive(Clone)]
pub struct ChatSearchOptions {
    pub query: String,
    pub filter: types::MessagesFilter,
    /// Restrict matches to this sender, if supported by the chat.
    pub from_peer: Option<types::InputPeer>,
    /// Restrict matches to the given thread or forum topic.
    pub thread_id: Option<i32>,
    /// Select a Saved Messages dialog. Use a Saved Messages target peer.
    pub saved_peer: Option<types::InputPeer>,
    /// Filter Saved Messages by reaction tags. An empty list omits this filter.
    pub saved_reactions: Vec<types::Reaction>,
    /// Exclusive lower Unix timestamp bound, or zero to omit it.
    pub min_date: i32,
    /// Exclusive upper Unix timestamp bound, or zero to omit it.
    pub max_date: i32,
    /// Exclusive lower message ID bound, or zero to omit it.
    pub min_id: i32,
    /// Exclusive upper message ID bound, or zero to omit it.
    pub max_id: i32,
}

impl Default for ChatSearchOptions {
    fn default() -> Self {
        Self {
            query: String::new(),
            filter: types::ctor::InputMessagesFilterEmpty {}.into(),
            from_peer: None,
            thread_id: None,
            saved_peer: None,
            saved_reactions: Vec::new(),
            min_date: 0,
            max_date: 0,
            min_id: 0,
            max_id: 0,
        }
    }
}

impl ChatSearchOptions {
    fn validate(&self, is_bot: bool, peer: &types::InputPeer) -> Result<(), ClientError> {
        if is_bot {
            return Err(ClientError::InvalidArgument(
                "in-chat message search requires a user session",
            ));
        }
        if matches!(peer, types::InputPeer::InputPeerEmpty(_)) {
            return Err(ClientError::InvalidArgument(
                "in-chat message search requires a concrete chat",
            ));
        }
        if self.thread_id.is_some_and(|id| id <= 0) {
            return Err(ClientError::InvalidArgument(
                "search thread ID must be positive",
            ));
        }
        if self.min_date < 0
            || self.max_date < 0
            || (self.max_date > 0 && self.min_date >= self.max_date)
        {
            return Err(ClientError::InvalidArgument(
                "invalid in-chat search date bounds",
            ));
        }
        if self.min_id < 0 || self.max_id < 0 || (self.max_id > 0 && self.min_id >= self.max_id) {
            return Err(ClientError::InvalidArgument(
                "invalid in-chat search ID bounds",
            ));
        }
        Ok(())
    }

    fn request(
        &self,
        peer: &types::InputPeer,
        offset_id: i32,
        add_offset: i32,
        limit: i32,
    ) -> functions::MessagesSearch {
        functions::MessagesSearch {
            peer: Box::new(peer.clone()),
            q: self.query.clone(),
            from_id: self.from_peer.clone().map(Box::new),
            saved_peer_id: self.saved_peer.clone().map(Box::new),
            saved_reaction: (!self.saved_reactions.is_empty())
                .then(|| self.saved_reactions.clone()),
            top_msg_id: self.thread_id,
            filter: Box::new(self.filter.clone()),
            min_date: self.min_date,
            max_date: self.max_date,
            offset_id,
            add_offset,
            limit,
            max_id: self.max_id,
            min_id: self.min_id,
            hash: 0,
        }
    }
}

async fn fetch_chat_search(
    client: &Client,
    request: functions::MessagesSearch,
) -> Result<types::MessagesMessages, ClientError> {
    let response = client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::RetrySafe)
        .await?;
    cache_messages_response(client, &response);
    Ok(response)
}

/// Return Telegram's reported count of matching messages with a one-item request.
/// The count can be inexact. Requires a user session and a concrete chat.
pub async fn search_messages_count(
    client: Arc<Client>,
    peer: types::InputPeer,
    options: ChatSearchOptions,
) -> Result<usize, ClientError> {
    options.validate(client.stored().is_bot, &peer)?;
    let response = fetch_chat_search(&client, options.request(&peer, 0, 0, 1)).await?;
    messages_response_count(&response)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ChatSearchCursor {
    First { id: i32, add_offset: i32 },
    After(i32),
    Done,
    Stalled,
}

impl ChatSearchCursor {
    fn offsets(self) -> Result<Option<(i32, i32)>, ClientError> {
        match self {
            Self::First { id, add_offset } => Ok(Some((id, add_offset))),
            Self::After(id) => Ok(Some((id, 0))),
            Self::Done => Ok(None),
            Self::Stalled => Err(ClientError::UnexpectedResponse),
        }
    }

    fn advance(self, messages: &[types::Message], more: bool) -> Self {
        if !more {
            return Self::Done;
        }
        let Some(last) = messages.last() else {
            return Self::Done;
        };
        let id = history_message_id(last);
        if id <= 0 || matches!(self, Self::After(previous) if id >= previous) {
            return Self::Stalled;
        }
        Self::After(id)
    }
}

/// Lazy message search within one chat, for user sessions.
/// Results are raw Telegram pages, not a snapshot or deduplicated list.
pub struct ChatSearchPager {
    client: Arc<Client>,
    peer: types::InputPeer,
    options: ChatSearchOptions,
    page_size: i32,
    cursor: ChatSearchCursor,
}

impl ChatSearchPager {
    /// Start at the newest matching message, using a page size of 1..=100.
    /// Construction does not make a request.
    pub fn new(
        client: Arc<Client>,
        peer: types::InputPeer,
        options: ChatSearchOptions,
        page_size: i32,
    ) -> Result<Self, ClientError> {
        Self::with_offset(client, peer, options, page_size, 0, 0)
    }

    /// Position the first request with a message ID and a relative offset.
    /// Later requests use the last message ID with no relative offset.
    pub fn with_offset(
        client: Arc<Client>,
        peer: types::InputPeer,
        options: ChatSearchOptions,
        page_size: i32,
        offset_id: i32,
        add_offset: i32,
    ) -> Result<Self, ClientError> {
        options.validate(client.stored().is_bot, &peer)?;
        if !(1..=100).contains(&page_size) || offset_id < 0 {
            return Err(ClientError::InvalidArgument(
                "in-chat search requires a page size from 1 to 100 and a nonnegative offset ID",
            ));
        }
        Ok(Self {
            client,
            peer,
            options,
            page_size,
            cursor: ChatSearchCursor::First {
                id: offset_id,
                add_offset,
            },
        })
    }

    /// Fetch one result page. An RPC failure leaves the cursor unchanged.
    /// A nonempty page with an unusable offset is returned, then the next
    /// call fails with `UnexpectedResponse` instead of silently stopping.
    pub async fn next_page(&mut self) -> Result<Option<types::MessagesMessages>, ClientError> {
        let Some((offset_id, add_offset)) = self.cursor.offsets()? else {
            return Ok(None);
        };
        let request = self
            .options
            .request(&self.peer, offset_id, add_offset, self.page_size);
        let response = fetch_chat_search(&self.client, request).await?;
        let (messages, more) = match &response {
            types::MessagesMessages::MessagesMessages(page) => (&page.messages, false),
            types::MessagesMessages::MessagesMessagesSlice(page) => (&page.messages, true),
            types::MessagesMessages::MessagesChannelMessages(page) => (&page.messages, true),
            types::MessagesMessages::MessagesMessagesNotModified(_) => {
                self.cursor = ChatSearchCursor::Stalled;
                return Err(ClientError::UnexpectedResponse);
            }
        };
        self.cursor = self.cursor.advance(messages, more);
        if messages.is_empty() {
            return Ok(None);
        }
        Ok(Some(response))
    }
}

/// Restrict global message search to one kind of chat.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum GlobalSearchChatType {
    #[default]
    Any,
    Private,
    Groups,
    Broadcasts,
}

/// Filters shared by global message search pagination and count.
#[derive(Clone, Debug)]
pub struct GlobalSearchOptions {
    pub query: String,
    pub filter: types::MessagesFilter,
    /// `Some(0)` for the main list, `Some(1)` for the archive, or `None` for no folder filter.
    pub folder_id: Option<i32>,
    pub chat_type: GlobalSearchChatType,
    /// Exclusive lower Unix timestamp bound, or zero to omit it.
    pub min_date: i32,
    /// Exclusive upper Unix timestamp bound, or zero to omit it.
    pub max_date: i32,
}

impl Default for GlobalSearchOptions {
    fn default() -> Self {
        Self {
            query: String::new(),
            filter: types::ctor::InputMessagesFilterEmpty {}.into(),
            folder_id: None,
            chat_type: GlobalSearchChatType::Any,
            min_date: 0,
            max_date: 0,
        }
    }
}

impl GlobalSearchOptions {
    fn validate(&self, is_bot: bool) -> Result<(), ClientError> {
        if is_bot {
            return Err(ClientError::InvalidArgument(
                "global message search requires a user session",
            ));
        }
        if !matches!(self.folder_id, None | Some(0 | 1)) {
            return Err(ClientError::InvalidArgument(
                "global search folder must be 0 or 1",
            ));
        }
        if self.min_date < 0
            || self.max_date < 0
            || (self.max_date != 0 && self.min_date >= self.max_date)
        {
            return Err(ClientError::InvalidArgument(
                "invalid global search date bounds",
            ));
        }
        Ok(())
    }

    fn request(
        &self,
        limit: i32,
        offset: Option<&SearchOffset>,
    ) -> functions::MessagesSearchGlobal {
        let (offset_peer, offset_id, offset_rate) = match offset {
            Some(offset) => (offset.peer.clone(), offset.id, offset.rate),
            None => (types::ctor::InputPeerEmpty {}.into(), 0, 0),
        };
        functions::MessagesSearchGlobal {
            broadcasts_only: self.chat_type == GlobalSearchChatType::Broadcasts,
            groups_only: self.chat_type == GlobalSearchChatType::Groups,
            users_only: self.chat_type == GlobalSearchChatType::Private,
            folder_id: self.folder_id,
            community: None,
            q: self.query.clone(),
            filter: Box::new(self.filter.clone()),
            min_date: self.min_date,
            max_date: self.max_date,
            offset_rate,
            offset_peer: Box::new(offset_peer),
            offset_id,
            limit,
        }
    }
}

async fn fetch_global_search(
    client: &Client,
    request: functions::MessagesSearchGlobal,
) -> Result<types::MessagesMessages, ClientError> {
    let response = client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::RetrySafe)
        .await?;
    cache_messages_response(client, &response);
    Ok(response)
}

/// Return Telegram's reported global search count from a one-item request.
/// The count can be inexact and is not the result of scanning all pages.
pub async fn search_global_count(
    client: Arc<Client>,
    options: GlobalSearchOptions,
) -> Result<usize, ClientError> {
    options.validate(client.stored().is_bot)?;
    let response = fetch_global_search(&client, options.request(1, None)).await?;
    messages_response_count(&response)
}

struct SearchOffset {
    peer: types::InputPeer,
    id: i32,
    rate: i32,
}

enum Cursor {
    First,
    After(SearchOffset),
    Done,
    Stalled,
}

type CursorKey = (u8, i64, i32, i32);

/// Lazy global message search over a user account's chats.
/// Pages preserve raw Telegram messages and related records. Live search
/// results can change between pages; the pager does not deduplicate results.
pub struct GlobalSearchPager {
    client: Arc<Client>,
    options: GlobalSearchOptions,
    page_size: i32,
    cursor: Cursor,
    seen_offsets: HashSet<CursorKey>,
}

impl GlobalSearchPager {
    /// Construct a search without making a request. The page size is 1..=100.
    pub fn new(
        client: Arc<Client>,
        options: GlobalSearchOptions,
        page_size: i32,
    ) -> Result<Self, ClientError> {
        options.validate(client.stored().is_bot)?;
        if !(1..=100).contains(&page_size) {
            return Err(ClientError::InvalidArgument(
                "global search page size must be between 1 and 100",
            ));
        }
        Ok(Self {
            client,
            options,
            page_size,
            cursor: Cursor::First,
            seen_offsets: HashSet::new(),
        })
    }

    /// Fetch a raw result page. An RPC failure leaves the cursor unchanged.
    /// A nonempty page with no usable continuation is returned, then the next
    /// call returns `UnexpectedResponse` rather than silently ending the search.
    pub async fn next_page(&mut self) -> Result<Option<types::MessagesMessages>, ClientError> {
        let offset = match &self.cursor {
            Cursor::First => None,
            Cursor::After(offset) => Some(offset),
            Cursor::Done => return Ok(None),
            Cursor::Stalled => return Err(ClientError::UnexpectedResponse),
        };
        let response =
            fetch_global_search(&self.client, self.options.request(self.page_size, offset)).await?;
        match &response {
            types::MessagesMessages::MessagesMessages(page) => {
                self.cursor = Cursor::Done;
                if page.messages.is_empty() {
                    return Ok(None);
                }
            }
            types::MessagesMessages::MessagesMessagesSlice(page) => {
                self.cursor = advance_slice(page, &mut self.seen_offsets, |kind, id| {
                    cursor_peer(&self.client, kind, id)
                });
                if matches!(self.cursor, Cursor::Done) {
                    return Ok(None);
                }
            }
            _ => {
                self.cursor = Cursor::Stalled;
                return Err(ClientError::UnexpectedResponse);
            }
        }
        Ok(Some(response))
    }
}

fn cursor_peer(client: &Client, kind: PeerKind, id: i64) -> Option<types::InputPeer> {
    match kind {
        PeerKind::Group => Some(types::ctor::InputPeerChat { chat_id: id }.into()),
        PeerKind::User if u64::try_from(id) == Ok(client.stored().user_id) => {
            Some(types::ctor::InputPeerSelf {}.into())
        }
        _ => client.input_peer_of_kind(kind, id),
    }
}

fn advance_slice(
    page: &types::ctor::MessagesMessagesSlice,
    seen_offsets: &mut HashSet<CursorKey>,
    resolve: impl FnOnce(PeerKind, i64) -> Option<types::InputPeer>,
) -> Cursor {
    let Some(last) = page.messages.last() else {
        return Cursor::Done;
    };
    let (peer, id, date) = match last {
        types::Message::Message(value) => (&*value.peer_id, value.id, Some(value.date)),
        types::Message::MessageService(value) => (&*value.peer_id, value.id, Some(value.date)),
        types::Message::MessageEmpty(value) => {
            let Some(peer) = value.peer_id.as_deref() else {
                return Cursor::Stalled;
            };
            (peer, value.id, None)
        }
    };
    let Some(rate) = page.next_rate.or_else(|| date.filter(|&date| date > 0)) else {
        return Cursor::Stalled;
    };
    let (kind, peer_id) = match peer {
        types::Peer::PeerUser(value) => (PeerKind::User, value.user_id),
        types::Peer::PeerChat(value) => (PeerKind::Group, value.chat_id),
        types::Peer::PeerChannel(value) => (PeerKind::Channel, value.channel_id),
    };
    if id <= 0 || peer_id <= 0 {
        return Cursor::Stalled;
    }
    let Some(peer) = resolve(kind, peer_id) else {
        return Cursor::Stalled;
    };
    if !seen_offsets.insert((kind as u8, peer_id, id, rate)) {
        return Cursor::Stalled;
    }
    Cursor::After(SearchOffset { peer, id, rate })
}

#[cfg(test)]
mod tests {
    use super::*;
    use types::ctor;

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

    fn slice(
        messages: Vec<types::Message>,
        next_rate: Option<i32>,
    ) -> types::ctor::MessagesMessagesSlice {
        types::ctor::MessagesMessagesSlice {
            inexact: false,
            count: 0,
            next_rate,
            offset_id_offset: None,
            search_flood: None,
            messages,
            topics: vec![],
            chats: vec![],
            users: vec![],
        }
    }

    #[test]
    fn global_search_requests_keep_filters_with_and_without_a_cursor() {
        let options = GlobalSearchOptions {
            query: "release".into(),
            folder_id: Some(1),
            chat_type: GlobalSearchChatType::Broadcasts,
            min_date: 100,
            max_date: 600,
            ..GlobalSearchOptions::default()
        };
        let first = options.request(1, None);
        assert_eq!((first.offset_rate, first.offset_id, first.limit), (0, 0, 1));
        assert!(matches!(
            first.offset_peer.as_ref(),
            types::InputPeer::InputPeerEmpty(_)
        ));
        let peer: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 5,
            access_hash: 9,
        }
        .into();
        let next = options.request(
            40,
            Some(&SearchOffset {
                peer: peer.clone(),
                id: 7,
                rate: 222,
            }),
        );
        assert_eq!((next.offset_rate, next.offset_id, next.limit), (222, 7, 40));
        assert_eq!(*next.offset_peer, peer);
        for request in [first, next] {
            assert_eq!(
                (
                    request.q.as_str(),
                    request.folder_id,
                    request.min_date,
                    request.max_date
                ),
                ("release", Some(1), 100, 600)
            );
            assert!(request.broadcasts_only && !request.groups_only && !request.users_only);
        }
        assert!(options.validate(false).is_ok());
        assert!(options.validate(true).is_err());
        assert!(
            GlobalSearchOptions {
                min_date: 601,
                ..options
            }
            .validate(false)
            .is_err()
        );
    }

    #[test]
    fn global_search_prefers_next_rate_and_rejects_repeated_tail() {
        let chat = |id| ctor::PeerChat { chat_id: id }.into();
        let page = slice(
            vec![message(chat(5), 9, 500), message(chat(6), 7, 400)],
            Some(222),
        );
        let mut seen = HashSet::new();
        let group = |kind, id| {
            assert_eq!((kind, id), (PeerKind::Group, 6));
            Some(ctor::InputPeerChat { chat_id: id }.into())
        };
        let Cursor::After(offset) = advance_slice(&page, &mut seen, group) else {
            panic!("expected a cursor");
        };
        assert_eq!((offset.rate, offset.id), (222, 7));
        let fallback = slice(vec![message(chat(6), 7, 400)], None);
        let Cursor::After(offset) = advance_slice(&fallback, &mut seen, group) else {
            panic!("expected a date fallback");
        };
        assert_eq!(offset.rate, 400);
        assert!(matches!(
            advance_slice(&page, &mut seen, group),
            Cursor::Stalled
        ));
    }

    #[test]
    fn global_search_never_guesses_an_unusable_tail() {
        let chat = ctor::PeerChat { chat_id: 6 }.into();
        let empty = ctor::MessageEmpty {
            id: 7,
            peer_id: None,
        }
        .into();
        let page = slice(vec![message(chat, 9, 500), empty], Some(222));
        let mut seen = HashSet::new();
        assert!(matches!(
            advance_slice(&page, &mut seen, |_, _| panic!("no exact peer")),
            Cursor::Stalled
        ));
        let unresolved = slice(
            vec![message(ctor::PeerChannel { channel_id: 6 }.into(), 7, 400)],
            Some(222),
        );
        assert!(matches!(
            advance_slice(&unresolved, &mut seen, |_, _| None),
            Cursor::Stalled
        ));
        assert!(matches!(
            advance_slice(&slice(vec![], None), &mut seen, |_, _| panic!("empty page")),
            Cursor::Done
        ));
        assert!(seen.is_empty());
    }

    #[test]
    fn chat_search_filters_are_shared_by_count_and_pages() {
        let peer = ctor::InputPeerSelf {}.into();
        let sender: types::InputPeer = ctor::InputPeerUser {
            user_id: 7,
            access_hash: 9,
        }
        .into();
        let saved: types::InputPeer = ctor::InputPeerChat { chat_id: 8 }.into();
        let filter: types::MessagesFilter = ctor::InputMessagesFilterPhotos {}.into();
        let tag: types::Reaction = ctor::ReactionEmoji {
            emoticon: "tag".into(),
        }
        .into();
        let options = ChatSearchOptions {
            query: "release".into(),
            filter: filter.clone(),
            from_peer: Some(sender.clone()),
            thread_id: Some(11),
            saved_peer: Some(saved.clone()),
            saved_reactions: vec![tag.clone()],
            min_date: 100,
            max_date: 600,
            min_id: 5,
            max_id: 50,
        };
        let count = options.request(&peer, 0, 0, 1);
        let page = options.request(&peer, 40, -2, 10);
        assert_eq!((count.offset_id, count.add_offset, count.limit), (0, 0, 1));
        assert_eq!((page.offset_id, page.add_offset, page.limit), (40, -2, 10));
        for request in [count, page] {
            assert_eq!(*request.peer, peer);
            assert_eq!(*request.filter, filter);
            assert_eq!(request.q, "release");
            assert_eq!(request.from_id.as_deref(), Some(&sender));
            assert_eq!(request.saved_peer_id.as_deref(), Some(&saved));
            assert_eq!(
                request.saved_reaction.as_deref(),
                Some(std::slice::from_ref(&tag))
            );
            assert_eq!(
                (
                    request.top_msg_id,
                    request.min_date,
                    request.max_date,
                    request.min_id,
                    request.max_id,
                    request.hash
                ),
                (Some(11), 100, 600, 5, 50, 0)
            );
        }
        assert!(
            ChatSearchOptions::default()
                .request(&peer, 0, 0, 1)
                .saved_reaction
                .is_none()
        );
    }

    #[test]
    fn chat_search_uses_last_id_and_never_carries_relative_offset() {
        let peer = ctor::PeerChat { chat_id: 42 }.into();
        let first = ChatSearchCursor::First {
            id: 20,
            add_offset: -1,
        };
        assert_eq!(first.offsets().unwrap(), Some((20, -1)));
        let after = first.advance(&[message(peer, 18, 500)], true);
        assert_eq!(after.offsets().unwrap(), Some((18, 0)));
        let duplicate = ctor::MessageEmpty {
            id: 18,
            peer_id: None,
        }
        .into();
        assert!(matches!(
            after
                .advance(std::slice::from_ref(&duplicate), true)
                .offsets(),
            Err(ClientError::UnexpectedResponse)
        ));
        assert_eq!(after.advance(&[duplicate], false).offsets().unwrap(), None);
        let older = ctor::MessageEmpty {
            id: 17,
            peer_id: None,
        }
        .into();
        assert_eq!(after.advance(&[older], false).offsets().unwrap(), None);
        assert_eq!(after.advance(&[], true).offsets().unwrap(), None);
    }

    #[test]
    fn chat_search_requires_valid_bounds_and_a_concrete_user_session_target() {
        let peer = ctor::InputPeerSelf {}.into();
        let empty = ctor::InputPeerEmpty {}.into();
        let options = ChatSearchOptions::default();
        assert!(options.validate(false, &peer).is_ok());
        assert!(options.validate(false, &empty).is_err());
        assert!(options.validate(true, &peer).is_err());
        assert!(
            ChatSearchOptions {
                thread_id: Some(0),
                ..Default::default()
            }
            .validate(false, &peer)
            .is_err()
        );
        assert!(
            ChatSearchOptions {
                min_id: 5,
                max_id: 5,
                ..Default::default()
            }
            .validate(false, &peer)
            .is_err()
        );
    }
}
