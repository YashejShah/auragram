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

use super::saved::{fetch_saved_history, saved_history_request, validate_saved_scope};
use crate::methods::channels::input_channel_from_peer;
use crate::mtproto::RetryPolicy;
use crate::storage::PeerKind;
use crate::tl::generated::{functions, types};
use crate::{Client, ClientError};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

pub async fn get_scheduled_history(
    client: Arc<Client>,
    peer: types::InputPeer,
) -> Result<Vec<types::Message>, ClientError> {
    let response: types::MessagesMessages = client
        .invoke(
            &functions::MessagesGetScheduledHistory {
                peer: Box::new(peer),
                hash: 0,
            },
            Duration::from_secs(20),
        )
        .await?;
    cache_messages_response(&client, &response);
    Ok(messages_from_response(response))
}

/// Fetch specific scheduled messages by scheduled ID from a user session.
/// The IDs belong to this chat's scheduled queue, not its sent history. Returns
/// the raw response entries in server order, without promising one entry per ID.
pub async fn get_scheduled_messages(
    client: Arc<Client>,
    peer: types::InputPeer,
    ids: Vec<i32>,
) -> Result<Vec<types::Message>, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "scheduled messages require a user session",
        ));
    }
    let request = scheduled_messages_request(peer, ids)?;
    let response = client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::RetrySafe)
        .await?;
    cache_messages_response(&client, &response);
    Ok(messages_from_response(response))
}

fn scheduled_messages_request(
    peer: types::InputPeer,
    ids: Vec<i32>,
) -> Result<functions::MessagesGetScheduledMessages, ClientError> {
    if ids.is_empty() || ids.iter().any(|&id| id <= 0) {
        return Err(ClientError::InvalidArgument(
            "scheduled lookup requires positive message IDs",
        ));
    }
    Ok(functions::MessagesGetScheduledMessages {
        peer: Box::new(peer),
        id: ids,
    })
}

pub(super) fn cache_messages_response(client: &Client, response: &types::MessagesMessages) {
    match response {
        types::MessagesMessages::MessagesMessages(value) => {
            client.cache_chats(&value.chats);
            client.cache_users(&value.users);
        }
        types::MessagesMessages::MessagesMessagesSlice(value) => {
            client.cache_chats(&value.chats);
            client.cache_users(&value.users);
        }
        types::MessagesMessages::MessagesChannelMessages(value) => {
            client.cache_chats(&value.chats);
            client.cache_users(&value.users);
        }
        types::MessagesMessages::MessagesMessagesNotModified(_) => {}
    }
}

pub fn messages_from_response(response: types::MessagesMessages) -> Vec<types::Message> {
    match response {
        types::MessagesMessages::MessagesMessages(value) => value.messages,
        types::MessagesMessages::MessagesMessagesSlice(value) => value.messages,
        types::MessagesMessages::MessagesChannelMessages(value) => value.messages,
        types::MessagesMessages::MessagesMessagesNotModified(_) => Vec::new(),
    }
}

pub async fn get_history(
    client: Arc<Client>,
    peer: types::InputPeer,
    offset_id: i32,
    limit: i32,
) -> Result<Vec<types::Message>, ClientError> {
    let response = fetch_history(&client, history_request(peer, offset_id, limit)).await?;
    Ok(messages_from_response(response))
}

/// Return Telegram's reported chat history count from a single one-item request.
/// This user-only method is not an exact enumeration: Telegram may report an
/// approximate count or undercount, especially for private and basic group chats.
pub async fn get_history_count(
    client: Arc<Client>,
    peer: types::InputPeer,
) -> Result<usize, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "history counts require a user session",
        ));
    }
    let response = fetch_history(&client, history_request(peer, 0, 1)).await?;
    messages_response_count(&response)
}

pub(super) fn history_request(
    peer: types::InputPeer,
    offset_id: i32,
    limit: i32,
) -> functions::MessagesGetHistory {
    functions::MessagesGetHistory {
        peer: Box::new(peer),
        offset_id,
        offset_date: 0,
        add_offset: 0,
        limit,
        max_id: 0,
        min_id: 0,
        hash: 0,
    }
}

pub(super) fn messages_response_count(response: &types::MessagesMessages) -> Result<usize, ClientError> {
    let count = match response {
        types::MessagesMessages::MessagesMessages(value) => return Ok(value.messages.len()),
        types::MessagesMessages::MessagesMessagesSlice(value) => value.count,
        types::MessagesMessages::MessagesChannelMessages(value) => value.count,
        types::MessagesMessages::MessagesMessagesNotModified(value) => value.count,
    };
    usize::try_from(count).map_err(|_| ClientError::UnexpectedResponse)
}

async fn fetch_history(
    client: &Client,
    request: functions::MessagesGetHistory,
) -> Result<types::MessagesMessages, ClientError> {
    let response = client.invoke(&request, Duration::from_secs(20)).await?;
    cache_messages_response(client, &response);
    Ok(response)
}

pub async fn get_messages(
    client: Arc<Client>,
    ids: Vec<i32>,
) -> Result<Vec<types::Message>, ClientError> {
    let input_ids = ids
        .into_iter()
        .map(|id| types::InputMessage::InputMessageID(types::ctor::InputMessageID { id }))
        .collect();
    let response: types::MessagesMessages = client
        .invoke(
            &functions::MessagesGetMessages { id: input_ids },
            Duration::from_secs(20),
        )
        .await?;
    cache_messages_response(&client, &response);
    Ok(messages_from_response(response))
}

pub async fn mark_read(
    client: Arc<Client>,
    peer: types::InputPeer,
    max_id: i32,
) -> Result<bool, ClientError> {
    if let Some(channel) = input_channel_from_peer(&peer) {
        return client
            .invoke(
                &functions::ChannelsReadHistory {
                    channel: Box::new(channel),
                    max_id,
                },
                Duration::from_secs(15),
            )
            .await;
    }
    let response: types::MessagesAffectedMessages = client
        .invoke(
            &functions::MessagesReadHistory {
                peer: Box::new(peer),
                max_id,
            },
            Duration::from_secs(15),
        )
        .await?;
    Ok(matches!(
        response,
        types::MessagesAffectedMessages::MessagesAffectedMessages(_)
    ))
}

pub async fn search_messages(
    client: Arc<Client>,
    peer: types::InputPeer,
    query: String,
    filter: Option<types::MessagesFilter>,
    offset_id: i32,
    limit: i32,
) -> Result<Vec<types::Message>, ClientError> {
    let response: types::MessagesMessages = client
        .invoke(
            &functions::MessagesSearch {
                peer: Box::new(peer),
                q: query,
                from_id: None,
                saved_peer_id: None,
                saved_reaction: None,
                top_msg_id: None,
                filter: Box::new(filter.unwrap_or(
                    types::MessagesFilter::InputMessagesFilterEmpty(
                        types::ctor::InputMessagesFilterEmpty {},
                    ),
                )),
                min_date: 0,
                max_date: 0,
                offset_id,
                add_offset: 0,
                limit,
                max_id: 0,
                min_id: 0,
                hash: 0,
            },
            Duration::from_secs(20),
        )
        .await?;
    cache_messages_response(&client, &response);
    Ok(messages_from_response(response))
}

/// The order in which a chat history traversal yields messages.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HistoryOrder {
    /// Yield the latest message first (the default for `ChatHistory`).
    NewestFirst,
    /// Yield the oldest message first.
    OldestFirst,
}

/// Options for a chat history traversal. Zero ID bounds mean unbounded.
#[derive(Clone, Copy, Debug)]
pub struct HistoryOptions {
    /// Maximum messages requested at once, between 1 and 100.
    pub page_size: i32,
    /// Total entries to yield; `None` means unlimited, `Some(0)` means none.
    pub total_limit: Option<usize>,
    /// First request's message ID offset. Zero omits an explicit ID anchor.
    pub offset_id: i32,
    /// First request's Unix timestamp anchor, or zero to omit it.
    pub offset_date: i32,
    /// Relative offset for the first request only; negative values move newer.
    pub add_offset: i32,
    /// Exclusive lower message ID bound, or zero to omit it.
    pub min_id: i32,
    /// Exclusive upper message ID bound, or zero to omit it.
    pub max_id: i32,
}

impl Default for HistoryOptions {
    fn default() -> Self {
        Self {
            page_size: 100,
            total_limit: None,
            offset_id: 0,
            offset_date: 0,
            add_offset: 0,
            min_id: 0,
            max_id: 0,
        }
    }
}

struct HistoryCursor {
    options: HistoryOptions,
    order: HistoryOrder,
    offset_id: i32,
    remaining: Option<usize>,
    first: bool,
    exhausted: bool,
}

impl HistoryCursor {
    fn new(options: HistoryOptions, order: HistoryOrder) -> Result<Self, ClientError> {
        if !(1..=100).contains(&options.page_size) {
            return Err(ClientError::InvalidArgument(
                "history page size must be between 1 and 100",
            ));
        }
        if options.offset_id < 0
            || options.offset_date < 0
            || options.min_id < 0
            || options.max_id < 0
        {
            return Err(ClientError::InvalidArgument(
                "history IDs and date must be nonnegative",
            ));
        }
        if options.max_id > 0 && options.min_id >= options.max_id {
            return Err(ClientError::InvalidArgument(
                "history min_id must be smaller than max_id",
            ));
        }
        let (offset_id, exhausted) = match order {
            HistoryOrder::NewestFirst => (
                if options.offset_id == 0 && options.offset_date == 0 {
                    options.max_id
                } else {
                    options.offset_id
                },
                false,
            ),
            HistoryOrder::OldestFirst => {
                let limit = history_page_limit(options.page_size, options.total_limit);
                if options.add_offset.checked_sub(limit).is_none() {
                    return Err(ClientError::InvalidArgument(
                        "reverse history offset is too small",
                    ));
                }
                let anchor = options.offset_id.max(options.min_id);
                let use_id = options.offset_id != 0 || options.offset_date == 0;
                let exhausted = options.min_id == i32::MAX
                    || (use_id && options.add_offset == 0 && anchor == i32::MAX);
                (if use_id { anchor.saturating_add(1) } else { 0 }, exhausted)
            }
        };
        Ok(Self {
            options,
            order,
            offset_id,
            remaining: options.total_limit,
            first: true,
            exhausted,
        })
    }

    fn request(&self, peer: &types::InputPeer) -> Option<functions::MessagesGetHistory> {
        if self.exhausted || self.remaining == Some(0) {
            return None;
        }
        let limit = history_page_limit(self.options.page_size, self.remaining);
        let initial_offset = if self.first {
            self.options.add_offset
        } else {
            0
        };
        let (add_offset, min_id) = match self.order {
            HistoryOrder::NewestFirst => (initial_offset, self.options.min_id),
            HistoryOrder::OldestFirst => {
                // Telegram sends descending pages; shift the window to the newer side.
                let min_id = if self.first {
                    self.options.min_id
                } else {
                    self.options.min_id.max(self.offset_id - 1)
                };
                (initial_offset - limit, min_id)
            }
        };
        Some(functions::MessagesGetHistory {
            peer: Box::new(peer.clone()),
            offset_id: self.offset_id,
            offset_date: if self.first {
                self.options.offset_date
            } else {
                0
            },
            add_offset,
            limit,
            min_id,
            max_id: self.options.max_id,
            hash: 0,
        })
    }

    fn accept_page(
        &mut self,
        mut page: Vec<types::Message>,
    ) -> Result<Vec<types::Message>, ClientError> {
        if page.is_empty() {
            self.exhausted = true;
            return Ok(page);
        }
        if page.iter().any(|message| history_message_id(message) <= 0) {
            return Err(ClientError::UnexpectedResponse);
        }
        let next_offset = match self.order {
            HistoryOrder::NewestFirst => {
                if !self.first {
                    page.retain(|message| history_message_id(message) < self.offset_id);
                }
                page.iter()
                    .map(history_message_id)
                    .min()
                    .ok_or(ClientError::UnexpectedResponse)?
            }
            HistoryOrder::OldestFirst => {
                if !self.first || self.options.add_offset == 0 {
                    page.retain(|message| history_message_id(message) >= self.offset_id);
                }
                let last = page
                    .iter()
                    .map(history_message_id)
                    .max()
                    .ok_or(ClientError::UnexpectedResponse)?;
                let next = last.saturating_add(1);
                self.exhausted =
                    last == i32::MAX || (self.options.max_id > 0 && next >= self.options.max_id);
                page.reverse();
                next
            }
        };
        self.first = false;
        self.offset_id = next_offset;
        if let Some(remaining) = &mut self.remaining {
            page.truncate(*remaining);
            *remaining -= page.len();
        }
        Ok(page)
    }
}

fn history_page_limit(page_size: i32, remaining: Option<usize>) -> i32 {
    remaining.map_or(page_size, |left| left.min(page_size as usize) as i32)
}

pub(super) fn history_message_id(message: &types::Message) -> i32 {
    match message {
        types::Message::Message(value) => value.id,
        types::Message::MessageService(value) => value.id,
        types::Message::MessageEmpty(value) => value.id,
    }
}

enum HistorySource {
    Chat,
    Replies {
        message_id: i32,
    },
    Saved {
        parent_peer: Option<types::InputPeer>,
    },
}

/// A chat history traversal that fetches only one page at a time.
pub struct ChatHistory {
    client: Arc<Client>,
    peer: types::InputPeer,
    source: HistorySource,
    cursor: HistoryCursor,
    batch: VecDeque<types::Message>,
}

impl ChatHistory {
    /// Start at the newest message; `limit` is the request size (clamped to
    /// 1..=100), not a cap on the total entries returned.
    pub fn new(client: Arc<Client>, peer: types::InputPeer, limit: i32) -> Self {
        Self::with_options(
            client,
            peer,
            HistoryOptions {
                page_size: limit.clamp(1, 100),
                ..HistoryOptions::default()
            },
        )
        .expect("clamped default history configuration is valid")
    }

    /// Construct a newest-first traversal with bounds, a starting offset, or a total cap.
    pub fn with_options(
        client: Arc<Client>,
        peer: types::InputPeer,
        options: HistoryOptions,
    ) -> Result<Self, ClientError> {
        Self::with_order(client, peer, options, HistoryOrder::NewestFirst)
    }

    /// Construct a traversal in the requested order, without fetching a page.
    /// For oldest-first traversal, a nonzero `offset_id` is an exclusive
    /// lower anchor before applying `add_offset`. With no ID anchor, an
    /// `offset_date` positions the first window on the newer side of the date.
    pub fn with_order(
        client: Arc<Client>,
        peer: types::InputPeer,
        options: HistoryOptions,
        order: HistoryOrder,
    ) -> Result<Self, ClientError> {
        Ok(Self {
            client,
            peer,
            source: HistorySource::Chat,
            cursor: HistoryCursor::new(options, order)?,
            batch: VecDeque::new(),
        })
    }

    /// Read a Saved Messages dialog, or a channel direct-message topic when
    /// `parent_peer` is the channel's linked direct-message group (monoforum).
    /// `peer` is the saved dialog's peer or the direct-message topic's peer.
    /// This constructor is lazy and requires a user session.
    pub fn saved(
        client: Arc<Client>,
        parent_peer: Option<types::InputPeer>,
        peer: types::InputPeer,
        options: HistoryOptions,
        order: HistoryOrder,
    ) -> Result<Self, ClientError> {
        validate_saved_scope(client.stored().is_bot, parent_peer.as_ref(), &peer)?;
        let mut history = Self::with_order(client, peer, options, order)?;
        history.source = HistorySource::Saved { parent_peer };
        Ok(history)
    }

    /// Traverse replies to a thread root or channel post, newest first.
    /// Pass the peer containing `message_id`. Offsets and bounds apply to the
    /// returned reply IDs, which can belong to a linked discussion group.
    /// This constructor is lazy and requires a user session.
    pub fn replies(
        client: Arc<Client>,
        peer: types::InputPeer,
        message_id: i32,
        options: HistoryOptions,
    ) -> Result<Self, ClientError> {
        validate_reply_history(client.stored().is_bot, &peer, message_id)?;
        let mut history = Self::with_options(client, peer, options)?;
        history.source = HistorySource::Replies { message_id };
        Ok(history)
    }

    /// Return the next raw message. A non-advancing page is an error, not EOF.
    pub async fn next(&mut self) -> Result<Option<types::Message>, ClientError> {
        if let Some(message) = self.batch.pop_front() {
            return Ok(Some(message));
        }
        let Some(request) = self.cursor.request(&self.peer) else {
            return Ok(None);
        };
        let response = match &self.source {
            HistorySource::Chat => fetch_history(&self.client, request).await?,
            HistorySource::Replies { message_id } => {
                fetch_replies(&self.client, replies_request(request, *message_id)).await?
            }
            HistorySource::Saved { parent_peer } => {
                fetch_saved_history(
                    &self.client,
                    saved_history_request(parent_peer.clone(), request),
                )
                .await?
            }
        };
        if matches!(
            &response,
            types::MessagesMessages::MessagesMessagesNotModified(_)
        ) {
            return Err(ClientError::UnexpectedResponse);
        }
        self.batch
            .extend(self.cursor.accept_page(messages_from_response(response))?);
        Ok(self.batch.pop_front())
    }
}

/// Traverse a chat newest first; `limit` is the size of each request, not a total.
pub fn history(client: Arc<Client>, peer: types::InputPeer, limit: i32) -> ChatHistory {
    ChatHistory::new(client, peer, limit)
}

pub async fn get_replies(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    offset_id: i32,
    limit: i32,
) -> Result<Vec<types::Message>, ClientError> {
    let response = fetch_replies(
        &client,
        replies_request(history_request(peer, offset_id, limit), message_id),
    )
    .await?;
    Ok(messages_from_response(response))
}

/// Return Telegram's reported reply count for a discussion thread from a
/// single one-item request. Requires a user session.
pub async fn get_replies_count(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
) -> Result<usize, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "reply counts require a user session",
        ));
    }
    if message_id <= 0 {
        return Err(ClientError::InvalidArgument(
            "reply counts require a positive thread message ID",
        ));
    }
    let response = fetch_replies(
        &client,
        replies_request(history_request(peer, 0, 1), message_id),
    )
    .await?;
    messages_response_count(&response)
}

fn validate_reply_history(
    is_bot: bool,
    peer: &types::InputPeer,
    message_id: i32,
) -> Result<(), ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "reply history requires a user session",
        ));
    }
    if message_id <= 0 || matches!(peer, types::InputPeer::InputPeerEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "reply history requires a concrete peer and a positive thread message ID",
        ));
    }
    Ok(())
}

fn replies_request(
    request: functions::MessagesGetHistory,
    message_id: i32,
) -> functions::MessagesGetReplies {
    functions::MessagesGetReplies {
        peer: request.peer,
        msg_id: message_id,
        offset_id: request.offset_id,
        offset_date: request.offset_date,
        add_offset: request.add_offset,
        limit: request.limit,
        max_id: request.max_id,
        min_id: request.min_id,
        hash: request.hash,
    }
}

async fn fetch_replies(
    client: &Client,
    request: functions::MessagesGetReplies,
) -> Result<types::MessagesMessages, ClientError> {
    let response = client.invoke(&request, Duration::from_secs(20)).await?;
    cache_messages_response(client, &response);
    Ok(response)
}

/// Fetch the raw thread-start response and cache its associated users and chats.
pub async fn get_discussion_message(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
) -> Result<types::MessagesDiscussionMessage, ClientError> {
    let response = client
        .invoke(
            &functions::MessagesGetDiscussionMessage {
                peer: Box::new(peer),
                msg_id: message_id,
            },
            Duration::from_secs(20),
        )
        .await?;
    let types::MessagesDiscussionMessage::MessagesDiscussionMessage(page) = &response;
    client.cache_chats(&page.chats);
    client.cache_users(&page.users);
    Ok(response)
}

/// The message that starts a discussion thread and its actual reply destination.
#[derive(Clone, Debug)]
pub struct DiscussionRoot {
    /// Destination peer, which may be the linked group rather than the channel.
    pub peer: types::InputPeer,
    /// Message ID in the destination peer, not the original channel post ID.
    pub message_id: i32,
    /// The raw thread starter returned by Telegram.
    pub message: types::Message,
}

/// Resolve a channel post or discussion thread to its actual thread starter.
/// Requires a user session. This does not join a group or grant permission to post.
pub async fn get_discussion_root(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
) -> Result<DiscussionRoot, ClientError> {
    validate_reply_history(client.stored().is_bot, &peer, message_id)?;
    let response = get_discussion_message(client.clone(), peer, message_id).await?;
    discussion_root(response, |id| {
        client.input_peer_of_kind(PeerKind::Channel, id)
    })
}

fn discussion_root(
    response: types::MessagesDiscussionMessage,
    cached_channel: impl FnOnce(i64) -> Option<types::InputPeer>,
) -> Result<DiscussionRoot, ClientError> {
    let types::MessagesDiscussionMessage::MessagesDiscussionMessage(mut page) = response;
    // Telegram returns thread starters in decreasing ID order. The last
    // message, not the first, is the root (including for grouped media).
    let message = page.messages.pop().ok_or(ClientError::UnexpectedResponse)?;
    let (id, peer) = match &message {
        types::Message::Message(value) => (value.id, value.peer_id.as_ref()),
        types::Message::MessageService(value) => (value.id, value.peer_id.as_ref()),
        types::Message::MessageEmpty(_) => return Err(ClientError::UnexpectedResponse),
    };
    if id <= 0 {
        return Err(ClientError::UnexpectedResponse);
    }
    let peer = match peer {
        types::Peer::PeerChat(value) if value.chat_id > 0 => types::ctor::InputPeerChat {
            chat_id: value.chat_id,
        }
        .into(),
        types::Peer::PeerChannel(value) if value.channel_id > 0 => {
            let channel_id = value.channel_id;
            let from_response = page.chats.iter().find_map(|chat| match chat {
                types::Chat::Channel(channel) if channel.id == channel_id && !channel.min => {
                    let access_hash = channel.access_hash.filter(|hash| *hash != 0)?;
                    Some(
                        types::ctor::InputPeerChannel {
                            channel_id,
                            access_hash,
                        }
                        .into(),
                    )
                }
                _ => None,
            });
            from_response
                .or_else(|| {
                    cached_channel(channel_id).filter(|peer| {
                        matches!(peer, types::InputPeer::InputPeerChannel(channel) if channel.channel_id == channel_id && channel.access_hash != 0)
                    })
                })
                .ok_or(ClientError::UnknownPeer(channel_id))?
        }
        _ => return Err(ClientError::UnexpectedResponse),
    };
    Ok(DiscussionRoot {
        peer,
        message_id: id,
        message,
    })
}

pub async fn get_unread_mentions(
    client: Arc<Client>,
    peer: types::InputPeer,
    limit: i32,
) -> Result<Vec<types::Message>, ClientError> {
    let response: types::MessagesMessages = client
        .invoke(
            &functions::MessagesGetUnreadMentions {
                peer: Box::new(peer),
                top_msg_id: None,
                offset_id: 0,
                add_offset: 0,
                limit,
                max_id: 0,
                min_id: 0,
            },
            Duration::from_secs(20),
        )
        .await?;
    cache_messages_response(&client, &response);
    Ok(messages_from_response(response))
}

pub async fn read_mentions(
    client: Arc<Client>,
    peer: types::InputPeer,
    top_msg_id: Option<i32>,
) -> Result<types::MessagesAffectedHistory, ClientError> {
    client
        .invoke(
            &functions::MessagesReadMentions {
                peer: Box::new(peer),
                top_msg_id,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn read_history(
    client: Arc<Client>,
    peer: types::InputPeer,
    max_id: i32,
) -> Result<types::MessagesAffectedMessages, ClientError> {
    client
        .invoke(
            &functions::MessagesReadHistory {
                peer: Box::new(peer),
                max_id,
            },
            Duration::from_secs(15),
        )
        .await
}

pub async fn search_global(
    client: Arc<Client>,
    query: impl Into<String>,
    filter: types::MessagesFilter,
    offset_peer: types::InputPeer,
    offset_id: i32,
    limit: i32,
) -> Result<Vec<types::Message>, ClientError> {
    let response: types::MessagesMessages = client
        .invoke(
            &functions::MessagesSearchGlobal {
                broadcasts_only: false,
                groups_only: false,
                users_only: false,
                folder_id: None,
                community: None,
                q: query.into(),
                filter: Box::new(filter),
                min_date: 0,
                max_date: 0,
                offset_rate: 0,
                offset_peer: Box::new(offset_peer),
                offset_id,
                limit,
            },
            Duration::from_secs(20),
        )
        .await?;
    cache_messages_response(&client, &response);
    Ok(messages_from_response(response))
}

/// Fetch messages by id using the correct endpoint for the peer type.
/// `messages.getMessages` does not resolve channel messages, so channel peers
/// must go through `channels.getMessages`; this helper mirrors Pyroblack's
/// peer-aware `get_messages`.
pub async fn get_messages_for_peer(
    client: Arc<Client>,
    peer: types::InputPeer,
    ids: Vec<i32>,
) -> Result<Vec<types::Message>, ClientError> {
    let input_ids: Vec<types::InputMessage> = ids
        .into_iter()
        .map(|id| types::InputMessage::InputMessageID(types::ctor::InputMessageID { id }))
        .collect();
    if let Some(channel) = input_channel_from_peer(&peer) {
        let response: types::MessagesMessages = client
            .invoke(
                &functions::ChannelsGetMessages {
                    channel: Box::new(channel),
                    id: input_ids,
                },
                Duration::from_secs(20),
            )
            .await?;
        cache_messages_response(&client, &response);
        return Ok(messages_from_response(response));
    }
    let response: types::MessagesMessages = client
        .invoke(
            &functions::MessagesGetMessages { id: input_ids },
            Duration::from_secs(20),
        )
        .await?;
    cache_messages_response(&client, &response);
    Ok(messages_from_response(response))
}

/// Options for [`delete_chat_history`]. Date bounds apply only to private
/// chats and basic groups; channel history deletion supports neither them
/// nor `just_clear`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeleteChatHistoryOptions {
    /// Maximum message ID to delete; 0 deletes everything.
    pub max_id: i32,
    /// Delete for all chat members where Telegram allows it.
    pub revoke: bool,
    /// Only clear the current user's view without removing the history for
    /// others. Private chats and basic groups only.
    pub just_clear: bool,
    /// Delete only messages newer than this Unix time.
    pub min_date: Option<i32>,
    /// Delete only messages older than this Unix time.
    pub max_date: Option<i32>,
}

/// Raw result of [`delete_chat_history`]; the wire shape depends on the
/// chat type.
#[derive(Clone, Debug, PartialEq)]
pub enum DeletedChatHistory {
    Channel(types::Updates),
    Peer(types::MessagesAffectedHistory),
}

enum DeleteHistoryRequest {
    Channel(functions::ChannelsDeleteHistory),
    Peer(functions::MessagesDeleteHistory),
}

fn delete_chat_history_request(
    is_bot: bool,
    peer: types::InputPeer,
    options: &DeleteChatHistoryOptions,
) -> Result<DeleteHistoryRequest, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "deleting chat history requires a user session",
        ));
    }
    if options.max_id < 0 {
        return Err(ClientError::InvalidArgument(
            "the history deletion cutoff cannot be negative",
        ));
    }
    if let Some(channel) = input_channel_from_peer(&peer) {
        if options.just_clear || options.min_date.is_some() || options.max_date.is_some() {
            return Err(ClientError::InvalidArgument(
                "channel history deletion supports neither just_clear nor date bounds",
            ));
        }
        return Ok(DeleteHistoryRequest::Channel(
            functions::ChannelsDeleteHistory {
                for_everyone: options.revoke,
                channel: Box::new(channel),
                max_id: options.max_id,
            },
        ));
    }
    let valid = match &peer {
        types::InputPeer::InputPeerSelf(_) => true,
        types::InputPeer::InputPeerUser(value) => value.user_id > 0,
        types::InputPeer::InputPeerUserFromMessage(value) => value.user_id > 0,
        types::InputPeer::InputPeerChat(value) => value.chat_id > 0,
        _ => false,
    };
    if !valid {
        return Err(ClientError::InvalidArgument(
            "deleting chat history requires a concrete user or basic group peer",
        ));
    }
    Ok(DeleteHistoryRequest::Peer(
        functions::MessagesDeleteHistory {
            just_clear: options.just_clear,
            revoke: options.revoke,
            peer: Box::new(peer),
            max_id: options.max_id,
            min_date: options.min_date,
            max_date: options.max_date,
        },
    ))
}

/// Delete chat history up to `max_id`, routing channels and supergroups to
/// their native method. Private chats and basic groups support `just_clear`
/// and date bounds; passing those for a channel is rejected locally instead
/// of silently dropping them. The mutation is not retried.
pub async fn delete_chat_history(
    client: Arc<Client>,
    peer: types::InputPeer,
    options: DeleteChatHistoryOptions,
) -> Result<DeletedChatHistory, ClientError> {
    match delete_chat_history_request(client.stored().is_bot, peer, &options)? {
        DeleteHistoryRequest::Channel(request) => {
            let updates: types::Updates = client
                .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
                .await?;
            Ok(DeletedChatHistory::Channel(updates))
        }
        DeleteHistoryRequest::Peer(request) => {
            let affected: types::MessagesAffectedHistory = client
                .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
                .await?;
            Ok(DeletedChatHistory::Peer(affected))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delete_chat_history_routes_peer_kinds_and_validates_options() {
        use types::ctor;
        let channel: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 9_000_000_020,
            access_hash: 4,
        }
        .into();
        let options = DeleteChatHistoryOptions {
            max_id: 500,
            revoke: true,
            ..Default::default()
        };
        let DeleteHistoryRequest::Channel(request) =
            delete_chat_history_request(false, channel.clone(), &options).unwrap()
        else {
            panic!("expected channel request");
        };
        assert!(request.for_everyone);
        assert_eq!(request.max_id, 500);
        use crate::tl::{TlRead, TlWrite};
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ChannelsDeleteHistory::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert!(decoded.for_everyone);

        let user: types::InputPeer = ctor::InputPeerUser {
            user_id: 4_000_000_020,
            access_hash: 1,
        }
        .into();
        let peer_options = DeleteChatHistoryOptions {
            max_id: 0,
            just_clear: true,
            min_date: Some(1_600_000_000),
            ..Default::default()
        };
        let DeleteHistoryRequest::Peer(request) =
            delete_chat_history_request(false, user.clone(), &peer_options).unwrap()
        else {
            panic!("expected peer request");
        };
        assert!(request.just_clear);
        assert!(!request.revoke);
        assert_eq!(request.min_date, Some(1_600_000_000));
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesDeleteHistory::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert!(decoded.just_clear);

        let with_dates = DeleteChatHistoryOptions {
            min_date: Some(1),
            ..Default::default()
        };
        assert!(delete_chat_history_request(false, channel.clone(), &with_dates).is_err());
        assert!(delete_chat_history_request(true, user.clone(), &options).is_err());
        let negative = DeleteChatHistoryOptions {
            max_id: -1,
            ..Default::default()
        };
        assert!(delete_chat_history_request(false, user, &negative).is_err());
    }

    #[test]
    fn input_channel_from_peer_preserves_direct_and_from_message_shapes() {
        let direct_peer = types::InputPeer::InputPeerChannel(types::ctor::InputPeerChannel {
            channel_id: 42,
            access_hash: 99,
        });
        let direct = input_channel_from_peer(&direct_peer).expect("direct channel");
        let types::InputChannel::InputChannel(direct) = direct else {
            panic!("direct input peer must map to direct input channel");
        };
        assert_eq!(direct.channel_id, 42);
        assert_eq!(direct.access_hash, 99);

        let nested_peer = types::InputPeer::InputPeerEmpty(types::ctor::InputPeerEmpty {});
        let from_message_peer = types::InputPeer::InputPeerChannelFromMessage(
            types::ctor::InputPeerChannelFromMessage {
                peer: Box::new(nested_peer),
                msg_id: 7,
                channel_id: 42,
            },
        );
        let from_message = input_channel_from_peer(&from_message_peer).expect("from-message channel");
        let types::InputChannel::InputChannelFromMessage(from_message) = from_message else {
            panic!("from-message input peer must map to from-message input channel");
        };
        assert_eq!(from_message.channel_id, 42);
        assert_eq!(from_message.msg_id, 7);
    }

    #[test]
    fn input_channel_from_peer_rejects_nonchannel_peers() {
        let user = types::InputPeer::InputPeerUser(types::ctor::InputPeerUser {
            user_id: 7,
            access_hash: 11,
        });
        assert!(input_channel_from_peer(&user).is_none());
    }
    fn history_peer() -> types::InputPeer {
        types::ctor::InputPeerChat { chat_id: 42 }.into()
    }

    fn history_page(ids: &[i32]) -> Vec<types::Message> {
        ids.iter()
            .map(|&id| types::ctor::MessageEmpty { id, peer_id: None }.into())
            .collect()
    }

    fn discussion_message(id: i32, peer: types::Peer) -> types::Message {
        types::ctor::MessageService {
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
            date: 1,
            action: Box::new(types::ctor::MessageActionEmpty {}.into()),
            reactions: None,
            ttl_period: None,
        }
        .into()
    }

    fn discussion_response(
        messages: Vec<types::Message>,
        chats: Vec<types::Chat>,
    ) -> types::MessagesDiscussionMessage {
        types::ctor::MessagesDiscussionMessage {
            messages,
            max_id: None,
            read_inbox_max_id: None,
            read_outbox_max_id: None,
            unread_count: 0,
            chats,
            users: vec![],
        }
        .into()
    }

    fn discussion_channel(id: i64, hash: i64, min: bool) -> types::Chat {
        use crate::tl::{TlRead, TlWrite};
        let mut body = Vec::new();
        ((1u32 << 13) | (u32::from(min) << 12)).write_body(&mut body);
        0u32.write_body(&mut body);
        id.write_body(&mut body);
        hash.write_body(&mut body);
        "test".to_owned().write_body(&mut body);
        types::ChatPhoto::from(types::ctor::ChatPhotoEmpty {}).write_body(&mut body);
        0i32.write_body(&mut body);
        types::ctor::Channel::read_body(&mut body.as_slice())
            .unwrap()
            .into()
    }

    #[test]
    fn discussion_root_uses_last_message_and_echoed_destination_not_original_channel() {
        let first = discussion_message(900, types::ctor::PeerChannel { channel_id: 42 }.into());
        let last = discussion_message(71, types::ctor::PeerChannel { channel_id: 99 }.into());
        let reply = discussion_response(
            vec![first, last.clone()],
            vec![
                discussion_channel(42, 123, false),
                discussion_channel(99, 5, true),
                discussion_channel(99, 456, false),
            ],
        );
        let root = discussion_root(reply, |_| panic!("full channel in response")).unwrap();
        assert_eq!(root.message, last);
        assert_eq!(root.message_id, 71);
        assert_eq!(
            root.peer,
            types::ctor::InputPeerChannel {
                channel_id: 99,
                access_hash: 456,
            }
            .into()
        );
    }

    #[test]
    fn discussion_root_never_substitutes_an_earlier_message_for_an_empty_tail() {
        let root = discussion_message(7, types::ctor::PeerChat { chat_id: 15 }.into());
        let result = discussion_root(discussion_response(vec![root.clone()], vec![]), |_| {
            panic!("basic groups need no lookup")
        })
        .unwrap();
        assert_eq!(
            result.peer,
            types::ctor::InputPeerChat { chat_id: 15 }.into()
        );
        assert!(matches!(
            discussion_root(
                discussion_response(
                    vec![
                        root,
                        types::ctor::MessageEmpty {
                            id: 6,
                            peer_id: None,
                        }
                        .into()
                    ],
                    vec![]
                ),
                |_| None
            ),
            Err(ClientError::UnexpectedResponse)
        ));
        assert!(matches!(
            discussion_root(discussion_response(vec![], vec![]), |_| None),
            Err(ClientError::UnexpectedResponse)
        ));
    }

    #[test]
    fn discussion_root_needs_a_full_or_cached_hash() {
        let message = discussion_message(7, types::ctor::PeerChannel { channel_id: 15 }.into());
        let reply = discussion_response(vec![message], vec![discussion_channel(15, 42, true)]);
        let root = discussion_root(reply.clone(), |id| {
            assert_eq!(id, 15);
            Some(
                types::ctor::InputPeerChannel {
                    channel_id: id,
                    access_hash: 8,
                }
                .into(),
            )
        })
        .unwrap();
        assert_eq!(
            root.peer,
            types::ctor::InputPeerChannel {
                channel_id: 15,
                access_hash: 8,
            }
            .into()
        );
        assert!(matches!(
            discussion_root(reply, |_| None),
            Err(ClientError::UnknownPeer(15))
        ));
    }

    #[test]
    fn reply_history_keeps_the_root_and_continues_using_reply_ids() {
        let peer: types::InputPeer = types::ctor::InputPeerChannel {
            channel_id: 42,
            access_hash: 100,
        }
        .into();
        let options = HistoryOptions {
            page_size: 3,
            total_limit: Some(4),
            offset_id: 90,
            offset_date: 500,
            add_offset: -1,
            min_id: 5,
            max_id: 95,
        };
        let mut cursor = HistoryCursor::new(options, HistoryOrder::NewestFirst).unwrap();
        let first = replies_request(cursor.request(&peer).unwrap(), 150);
        assert_eq!(*first.peer, peer);
        assert_eq!(
            (
                first.msg_id,
                first.offset_id,
                first.offset_date,
                first.add_offset,
                first.limit
            ),
            (150, 90, 500, -1, 3)
        );
        assert_eq!((first.min_id, first.max_id, first.hash), (5, 95, 0));
        assert_eq!(
            cursor.accept_page(history_page(&[89, 88, 87])).unwrap(),
            history_page(&[89, 88, 87])
        );
        let second = replies_request(cursor.request(&peer).unwrap(), 150);
        assert_eq!(*second.peer, peer);
        assert_eq!(
            (
                second.msg_id,
                second.offset_id,
                second.offset_date,
                second.add_offset,
                second.limit
            ),
            (150, 87, 0, 0, 1)
        );
        assert_eq!((second.min_id, second.max_id, second.hash), (5, 95, 0));
        assert_eq!(
            cursor.accept_page(history_page(&[87, 83, 81])).unwrap(),
            history_page(&[83])
        );
        assert!(cursor.request(&peer).is_none());
    }

    #[test]
    fn reply_history_validates_thread_and_session_without_a_request() {
        let peer = history_peer();
        assert!(validate_reply_history(false, &peer, 1).is_ok());
        assert!(validate_reply_history(true, &peer, 1).is_err());
        assert!(validate_reply_history(false, &peer, 0).is_err());
        assert!(validate_reply_history(false, &types::ctor::InputPeerEmpty {}.into(), 1).is_err());
    }

    #[test]
    fn history_limits_results_and_uses_starting_offsets_only_once() {
        let options = HistoryOptions {
            page_size: 3,
            total_limit: Some(4),
            offset_id: 30,
            offset_date: 500,
            add_offset: -2,
            min_id: 5,
            max_id: 50,
        };
        let mut cursor = HistoryCursor::new(options, HistoryOrder::NewestFirst).unwrap();
        let first = cursor.request(&history_peer()).unwrap();
        assert_eq!(
            (
                first.offset_id,
                first.offset_date,
                first.add_offset,
                first.limit
            ),
            (30, 500, -2, 3)
        );
        assert_eq!((first.min_id, first.max_id, first.hash), (5, 50, 0));
        let page = cursor.accept_page(history_page(&[32, 31, 30])).unwrap();
        assert_eq!(page, history_page(&[32, 31, 30]));
        let second = cursor.request(&history_peer()).unwrap();
        assert_eq!(
            (
                second.offset_id,
                second.offset_date,
                second.add_offset,
                second.limit
            ),
            (30, 0, 0, 1)
        );
        assert_eq!((second.min_id, second.max_id), (5, 50));
        assert_eq!(
            cursor.accept_page(history_page(&[29, 28])).unwrap(),
            history_page(&[29])
        );
        assert!(cursor.request(&history_peer()).is_none());
    }

    #[test]
    fn history_accepts_short_pages_and_rejects_a_stalled_cursor() {
        let options = HistoryOptions {
            max_id: 50,
            ..HistoryOptions::default()
        };
        let mut cursor = HistoryCursor::new(options, HistoryOrder::NewestFirst).unwrap();
        assert_eq!(cursor.request(&history_peer()).unwrap().offset_id, 50);
        cursor.accept_page(history_page(&[49, 48])).unwrap();
        assert_eq!(cursor.request(&history_peer()).unwrap().offset_id, 48);
        assert!(matches!(
            cursor.accept_page(history_page(&[49, 48])),
            Err(ClientError::UnexpectedResponse)
        ));
        assert_eq!(cursor.request(&history_peer()).unwrap().offset_id, 48);
        assert_eq!(
            cursor.accept_page(history_page(&[48, 47])).unwrap(),
            history_page(&[47])
        );
        assert!(cursor.accept_page(vec![]).unwrap().is_empty());
        assert!(cursor.request(&history_peer()).is_none());
    }

    #[test]
    fn history_rejects_invalid_bounds_and_skips_zero_total() {
        assert!(
            HistoryCursor::new(
                HistoryOptions {
                    page_size: 101,
                    ..HistoryOptions::default()
                },
                HistoryOrder::NewestFirst
            )
            .is_err()
        );
        assert!(
            HistoryCursor::new(
                HistoryOptions {
                    min_id: 10,
                    max_id: 9,
                    ..HistoryOptions::default()
                },
                HistoryOrder::NewestFirst
            )
            .is_err()
        );
        let cursor = HistoryCursor::new(
            HistoryOptions {
                total_limit: Some(0),
                ..HistoryOptions::default()
            },
            HistoryOrder::NewestFirst,
        )
        .unwrap();
        assert!(cursor.request(&history_peer()).is_none());
    }
    #[test]
    fn messages_response_count_handles_full_slice_channel_and_not_modified() {
        let full = types::ctor::MessagesMessages {
            messages: history_page(&[42]),
            topics: vec![],
            chats: vec![],
            users: vec![],
        }
        .into();
        assert_eq!(messages_response_count(&full).unwrap(), 1);
        let slice = types::ctor::MessagesMessagesSlice {
            inexact: true,
            count: 203,
            next_rate: None,
            offset_id_offset: None,
            search_flood: None,
            messages: history_page(&[42]),
            topics: vec![],
            chats: vec![],
            users: vec![],
        }
        .into();
        assert_eq!(messages_response_count(&slice).unwrap(), 203);
        let channel = types::ctor::MessagesChannelMessages {
            inexact: false,
            pts: 12,
            count: 77,
            offset_id_offset: None,
            messages: history_page(&[42]),
            topics: vec![],
            chats: vec![],
            users: vec![],
        }
        .into();
        assert_eq!(messages_response_count(&channel).unwrap(), 77);
        let not_modified = types::ctor::MessagesMessagesNotModified { count: 14 }.into();
        assert_eq!(messages_response_count(&not_modified).unwrap(), 14);
        let negative = types::ctor::MessagesMessagesNotModified { count: -1 }.into();
        assert!(matches!(
            messages_response_count(&negative),
            Err(ClientError::UnexpectedResponse)
        ));
    }

    #[test]
    fn scheduled_lookup_requires_positive_ids_and_keeps_the_chat() {
        let peer = history_peer();
        assert!(scheduled_messages_request(peer.clone(), vec![]).is_err());
        assert!(scheduled_messages_request(peer.clone(), vec![42, 0]).is_err());
        let request = scheduled_messages_request(peer.clone(), vec![42, 7]).unwrap();
        assert_eq!(*request.peer, peer);
        assert_eq!(request.id, vec![42, 7]);
    }

    #[test]
    fn oldest_first_advances_past_last_id_and_adjusts_the_final_window() {
        let options = HistoryOptions {
            page_size: 3,
            total_limit: Some(4),
            min_id: 5,
            max_id: 50,
            ..HistoryOptions::default()
        };
        let mut cursor = HistoryCursor::new(options, HistoryOrder::OldestFirst).unwrap();
        let peer = history_peer();
        let first = cursor.request(&peer).unwrap();
        assert_eq!(
            (
                first.offset_id,
                first.add_offset,
                first.limit,
                first.min_id,
                first.max_id
            ),
            (6, -3, 3, 5, 50)
        );
        assert_eq!(
            cursor.accept_page(history_page(&[12, 10, 6])).unwrap(),
            history_page(&[6, 10, 12])
        );
        let next = cursor.request(&peer).unwrap();
        assert_eq!(
            (
                next.offset_id,
                next.add_offset,
                next.limit,
                next.min_id,
                next.max_id
            ),
            (13, -1, 1, 12, 50)
        );
        assert!(matches!(
            cursor.accept_page(history_page(&[12, 10])),
            Err(ClientError::UnexpectedResponse)
        ));
        assert_eq!(cursor.request(&peer).unwrap(), next);
        assert_eq!(
            cursor.accept_page(history_page(&[20, 15, 12])).unwrap(),
            history_page(&[15])
        );
        assert!(cursor.request(&peer).is_none());
    }

    #[test]
    fn oldest_first_can_start_at_a_date_and_end_on_an_empty_page() {
        let options = HistoryOptions {
            offset_date: 500,
            add_offset: 1,
            page_size: 3,
            ..HistoryOptions::default()
        };
        let mut cursor = HistoryCursor::new(options, HistoryOrder::OldestFirst).unwrap();
        let peer = history_peer();
        let request = cursor.request(&peer).unwrap();
        assert_eq!(
            (request.offset_id, request.offset_date, request.add_offset),
            (0, 500, -2)
        );
        cursor.accept_page(history_page(&[21])).unwrap();
        let request = cursor.request(&peer).unwrap();
        assert_eq!(
            (
                request.offset_id,
                request.offset_date,
                request.add_offset,
                request.min_id
            ),
            (22, 0, -3, 21)
        );
        assert!(cursor.accept_page(vec![]).unwrap().is_empty());
        assert!(cursor.request(&peer).is_none());
    }

    #[test]
    fn oldest_first_stops_at_the_exclusive_upper_bound_without_overflow() {
        let options = HistoryOptions {
            offset_id: i32::MAX - 2,
            max_id: i32::MAX,
            ..HistoryOptions::default()
        };
        let mut cursor = HistoryCursor::new(options, HistoryOrder::OldestFirst).unwrap();
        let peer = history_peer();
        assert_eq!(cursor.request(&peer).unwrap().offset_id, i32::MAX - 1);
        assert_eq!(
            cursor.accept_page(history_page(&[i32::MAX - 1])).unwrap(),
            history_page(&[i32::MAX - 1])
        );
        assert!(cursor.request(&peer).is_none());
        let mut unbounded =
            HistoryCursor::new(HistoryOptions::default(), HistoryOrder::OldestFirst).unwrap();
        unbounded.accept_page(history_page(&[i32::MAX])).unwrap();
        assert!(unbounded.request(&peer).is_none());
        assert!(
            HistoryCursor::new(
                HistoryOptions {
                    add_offset: i32::MIN,
                    ..HistoryOptions::default()
                },
                HistoryOrder::OldestFirst
            )
            .is_err()
        );
    }
}
