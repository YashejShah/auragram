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

use crate::RetryPolicy;
use crate::client::{Client, ClientError};
use crate::tl::generated::{functions, types};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

/// Desired forum mode for a supergroup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForumMode {
    Disabled,
    Enabled {
        /// Enable Telegram's tabbed forum display.
        tabs: bool,
        /// Request the bundled Telegram layer's sidebar setting.
        sidebar: bool,
    },
}

/// Set a supergroup's forum mode from a user session. Telegram validates
/// ownership and whether the group can use forums. This changes group
/// settings, not the state of an individual topic.
pub async fn toggle_forum_topics(
    client: Arc<Client>,
    channel: types::InputChannel,
    mode: ForumMode,
) -> Result<types::Updates, ClientError> {
    let request = toggle_forum_request(client.stored().is_bot, channel, mode)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

fn toggle_forum_request(
    is_bot: bool,
    channel: types::InputChannel,
    mode: ForumMode,
) -> Result<functions::ChannelsToggleForum, ClientError> {
    if is_bot || matches!(channel, types::InputChannel::InputChannelEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "changing forum mode requires a user session and a concrete supergroup",
        ));
    }
    let (enabled, tabs, sidebar) = match mode {
        ForumMode::Disabled => (false, false, false),
        ForumMode::Enabled { tabs, sidebar } => (true, tabs, sidebar),
    };
    Ok(functions::ChannelsToggleForum {
        channel: Box::new(channel),
        enabled,
        tabs,
        sidebar,
    })
}

/// Fetch Telegram's default forum topic icon stickerset as a user or bot.
/// Pass 0 for the full set, or reuse its sticker set hash. A `NotModified`
/// response leaves the caller's cached set current. No files are downloaded.
pub async fn get_forum_topic_icon_stickers(
    client: Arc<Client>,
    hash: i32,
) -> Result<types::MessagesStickerSet, ClientError> {
    client
        .invoke_with_retry(
            &forum_topic_icons_request(hash),
            Duration::from_secs(20),
            RetryPolicy::RetrySafe,
        )
        .await
}

fn forum_topic_icons_request(hash: i32) -> functions::MessagesGetStickerSet {
    functions::MessagesGetStickerSet {
        stickerset: Box::new(types::ctor::InputStickerSetEmojiDefaultTopicIcons {}.into()),
        hash,
    }
}

/// Telegram's fixed topic ID for the built-in "General" forum topic.
pub const GENERAL_TOPIC_ID: i32 = 1;

fn validate_general_topic_peer(peer: &types::InputPeer) -> Result<(), ClientError> {
    let valid = match peer {
        types::InputPeer::InputPeerChannel(value) => value.channel_id > 0,
        types::InputPeer::InputPeerChannelFromMessage(value) => value.channel_id > 0,
        _ => false,
    };
    if valid {
        Ok(())
    } else {
        Err(ClientError::InvalidArgument(
            "General topic operations require a supergroup reference",
        ))
    }
}

fn edit_forum_topic_request(
    peer: &types::InputPeer,
    topic_id: i32,
    title: Option<String>,
    icon_emoji_id: Option<i64>,
    closed: Option<bool>,
    hidden: Option<bool>,
) -> functions::MessagesEditForumTopic {
    functions::MessagesEditForumTopic {
        peer: Box::new(peer.clone()),
        topic_id,
        title,
        icon_emoji_id,
        closed,
        hidden,
    }
}

fn general_topic_request(
    peer: &types::InputPeer,
    title: Option<String>,
    closed: Option<bool>,
    hidden: Option<bool>,
) -> Result<functions::MessagesEditForumTopic, ClientError> {
    validate_general_topic_peer(peer)?;
    Ok(edit_forum_topic_request(
        peer,
        GENERAL_TOPIC_ID,
        title,
        None,
        closed,
        hidden,
    ))
}

async fn edit_general_topic_parts(
    client: Arc<Client>,
    peer: types::InputPeer,
    title: Option<String>,
    closed: Option<bool>,
    hidden: Option<bool>,
) -> Result<types::Updates, ClientError> {
    let request = general_topic_request(&peer, title, closed, hidden)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

/// Rename the built-in "General" topic in a forum supergroup. Users and bots
/// can use this operation; Telegram enforces administrator rights and title
/// limits. The raw update envelope is returned.
pub async fn edit_general_topic(
    client: Arc<Client>,
    peer: types::InputPeer,
    title: impl Into<String>,
) -> Result<types::Updates, ClientError> {
    edit_general_topic_parts(client, peer, Some(title.into()), None, None).await
}

/// Close the built-in "General" topic to new messages. This does not close
/// any other forum topic or change forum mode.
pub async fn close_general_topic(
    client: Arc<Client>,
    peer: types::InputPeer,
) -> Result<types::Updates, ClientError> {
    edit_general_topic_parts(client, peer, None, Some(true), None).await
}

/// Reopen the built-in "General" topic to new messages.
pub async fn reopen_general_topic(
    client: Arc<Client>,
    peer: types::InputPeer,
) -> Result<types::Updates, ClientError> {
    edit_general_topic_parts(client, peer, None, Some(false), None).await
}

/// Hide the built-in "General" topic in the forum topic list. Hiding is only
/// meaningful for the General topic and does not delete its messages.
pub async fn hide_general_topic(
    client: Arc<Client>,
    peer: types::InputPeer,
) -> Result<types::Updates, ClientError> {
    edit_general_topic_parts(client, peer, None, None, Some(true)).await
}

/// Show the built-in "General" topic in the forum topic list again.
pub async fn unhide_general_topic(
    client: Arc<Client>,
    peer: types::InputPeer,
) -> Result<types::Updates, ClientError> {
    edit_general_topic_parts(client, peer, None, None, Some(false)).await
}

pub async fn create_forum_topic(
    client: Arc<Client>,
    peer: types::InputPeer,
    title: String,
    icon_color: Option<i32>,
    icon_emoji_id: Option<i64>,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::MessagesCreateForumTopic {
                title_missing: false,
                peer: Box::new(peer),
                title,
                icon_color,
                icon_emoji_id,
                random_id: rand::random(),
                send_as: None,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn edit_forum_topic(
    client: Arc<Client>,
    peer: types::InputPeer,
    topic_id: i32,
    title: Option<String>,
    icon_emoji_id: Option<i64>,
    closed: Option<bool>,
    hidden: Option<bool>,
) -> Result<types::Updates, ClientError> {
    let request = edit_forum_topic_request(&peer, topic_id, title, icon_emoji_id, closed, hidden);
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

pub async fn delete_forum_topic(
    client: Arc<Client>,
    peer: types::InputPeer,
    topic_id: i32,
) -> Result<types::MessagesAffectedHistory, ClientError> {
    client
        .invoke(
            &functions::MessagesDeleteTopicHistory {
                peer: Box::new(peer),
                top_msg_id: topic_id,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_forum_topics(
    client: Arc<Client>,
    peer: types::InputPeer,
    query: Option<String>,
    offset_topic: i32,
    limit: i32,
) -> Result<types::MessagesForumTopics, ClientError> {
    let response = client
        .invoke(
            &functions::MessagesGetForumTopics {
                peer: Box::new(peer),
                q: query,
                icon_emoji_id: None,
                closed: None,
                offset_date: 0,
                offset_id: 0,
                offset_topic,
                limit,
            },
            Duration::from_secs(20),
        )
        .await?;
    cache_forum_topics(&client, &response);
    Ok(response)
}

fn cache_forum_topics(client: &Client, response: &types::MessagesForumTopics) {
    let types::MessagesForumTopics::MessagesForumTopics(page) = response;
    client.cache_chats(&page.chats);
    client.cache_users(&page.users);
}

/// Filters for listing or counting topics within a forum.
#[derive(Clone, Debug, Default)]
pub struct ForumTopicFilters {
    /// Search topic titles by text.
    pub query: Option<String>,
    /// Match topics with the given custom emoji icon.
    pub icon_emoji_id: Option<i64>,
    /// `Some(true)` selects closed topics; `Some(false)` selects open ones.
    pub closed: Option<bool>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
struct ForumOffset {
    date: i32,
    message_id: i32,
    topic_id: i32,
}

impl ForumTopicFilters {
    fn request(
        &self,
        peer: &types::InputPeer,
        offset: ForumOffset,
        limit: i32,
    ) -> functions::MessagesGetForumTopics {
        functions::MessagesGetForumTopics {
            peer: Box::new(peer.clone()),
            q: self.query.clone(),
            icon_emoji_id: self.icon_emoji_id,
            closed: self.closed,
            offset_date: offset.date,
            offset_id: offset.message_id,
            offset_topic: offset.topic_id,
            limit,
        }
    }
}

fn validate_forum_target(is_bot: bool, peer: &types::InputPeer) -> Result<(), ClientError> {
    if is_bot || matches!(peer, types::InputPeer::InputPeerEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "forum topic listing requires a user session and a concrete forum peer",
        ));
    }
    Ok(())
}

async fn fetch_forum_topics(
    client: &Client,
    request: functions::MessagesGetForumTopics,
) -> Result<types::MessagesForumTopics, ClientError> {
    let response = client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::RetrySafe)
        .await?;
    cache_forum_topics(client, &response);
    Ok(response)
}

/// Return Telegram's reported count of matching topics with a one-item request.
pub async fn get_forum_topics_count(
    client: Arc<Client>,
    peer: types::InputPeer,
    filters: ForumTopicFilters,
) -> Result<usize, ClientError> {
    validate_forum_target(client.stored().is_bot, &peer)?;
    let types::MessagesForumTopics::MessagesForumTopics(page) =
        fetch_forum_topics(&client, filters.request(&peer, ForumOffset::default(), 1)).await?;
    usize::try_from(page.count).map_err(|_| ClientError::UnexpectedResponse)
}

enum ForumCursor {
    Fetch(ForumOffset),
    Done,
    Stalled,
}

/// Lazy forum topic listing for user sessions, preserving raw Telegram pages.
/// Topics can move between requests; this pager is not a snapshot or a deduplicated list.
pub struct ForumTopicPager {
    client: Arc<Client>,
    peer: types::InputPeer,
    filters: ForumTopicFilters,
    page_size: i32,
    cursor: ForumCursor,
    seen: HashSet<ForumOffset>,
}

impl ForumTopicPager {
    /// Start listing at the first page. Construction does not make a request.
    /// `page_size` must be between 1 and 100.
    pub fn new(
        client: Arc<Client>,
        peer: types::InputPeer,
        filters: ForumTopicFilters,
        page_size: i32,
    ) -> Result<Self, ClientError> {
        validate_forum_target(client.stored().is_bot, &peer)?;
        if !(1..=100).contains(&page_size) {
            return Err(ClientError::InvalidArgument(
                "forum topic page size must be between 1 and 100",
            ));
        }
        Ok(Self {
            client,
            peer,
            filters,
            page_size,
            cursor: ForumCursor::Fetch(ForumOffset::default()),
            seen: HashSet::new(),
        })
    }

    /// Fetch one page; errors from the request leave the offset unchanged.
    /// If the page has no usable continuation or repeats an offset, return the
    /// page but report `UnexpectedResponse` on the next call.
    pub async fn next_page(&mut self) -> Result<Option<types::MessagesForumTopics>, ClientError> {
        let offset = match self.cursor {
            ForumCursor::Fetch(offset) => offset,
            ForumCursor::Done => return Ok(None),
            ForumCursor::Stalled => return Err(ClientError::UnexpectedResponse),
        };
        let response = fetch_forum_topics(
            &self.client,
            self.filters.request(&self.peer, offset, self.page_size),
        )
        .await?;
        let types::MessagesForumTopics::MessagesForumTopics(page) = &response;
        self.cursor = advance_forum_page(page, &mut self.seen);
        if page.topics.is_empty() {
            return Ok(None);
        }
        Ok(Some(response))
    }
}

fn advance_forum_page(
    page: &types::ctor::MessagesForumTopics,
    seen: &mut HashSet<ForumOffset>,
) -> ForumCursor {
    let Some(last) = page.topics.last() else {
        return ForumCursor::Done;
    };
    let offset = match last {
        types::ForumTopic::ForumTopicDeleted(topic) => ForumOffset {
            topic_id: topic.id,
            ..Default::default()
        },
        types::ForumTopic::ForumTopic(topic) => {
            let top = (!topic.short && topic.top_message > 0)
                .then(|| {
                    page.messages.iter().find_map(|message| {
                        let (peer, id, date) = match message {
                            types::Message::Message(value) => {
                                (&value.peer_id, value.id, value.date)
                            }
                            types::Message::MessageService(value) => {
                                (&value.peer_id, value.id, value.date)
                            }
                            types::Message::MessageEmpty(_) => return None,
                        };
                        (peer == &topic.peer && id == topic.top_message && date > 0)
                            .then_some((id, date))
                    })
                })
                .flatten();
            // With no usable top message, fall back to the topic's creation date and ID.
            ForumOffset {
                date: if page.order_by_create_date {
                    topic.date
                } else {
                    top.map_or(topic.date, |(_, date)| date)
                }
                .max(0),
                message_id: top.map_or(0, |(id, _)| id),
                topic_id: topic.id,
            }
        }
    };
    if offset.topic_id <= 0 || !seen.insert(offset) {
        return ForumCursor::Stalled;
    }
    ForumCursor::Fetch(offset)
}

pub async fn close_forum_topic(
    client: Arc<Client>,
    peer: types::InputPeer,
    topic_id: i32,
) -> Result<types::Updates, ClientError> {
    edit_forum_topic(client, peer, topic_id, None, None, Some(true), None).await
}

pub async fn reopen_forum_topic(
    client: Arc<Client>,
    peer: types::InputPeer,
    topic_id: i32,
) -> Result<types::Updates, ClientError> {
    edit_forum_topic(client, peer, topic_id, None, None, Some(false), None).await
}

pub async fn hide_forum_topic(
    client: Arc<Client>,
    peer: types::InputPeer,
    topic_id: i32,
) -> Result<types::Updates, ClientError> {
    edit_forum_topic(client, peer, topic_id, None, None, None, Some(true)).await
}

pub async fn unhide_forum_topic(
    client: Arc<Client>,
    peer: types::InputPeer,
    topic_id: i32,
) -> Result<types::Updates, ClientError> {
    edit_forum_topic(client, peer, topic_id, None, None, None, Some(false)).await
}

pub async fn set_forum_topic_pinned(
    client: Arc<Client>,
    peer: types::InputPeer,
    topic_id: i32,
    pinned: bool,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::MessagesUpdatePinnedForumTopic {
                peer: Box::new(peer),
                topic_id,
                pinned,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn pin_forum_topic(
    client: Arc<Client>,
    peer: types::InputPeer,
    topic_id: i32,
) -> Result<types::Updates, ClientError> {
    set_forum_topic_pinned(client, peer, topic_id, true).await
}

pub async fn unpin_forum_topic(
    client: Arc<Client>,
    peer: types::InputPeer,
    topic_id: i32,
) -> Result<types::Updates, ClientError> {
    set_forum_topic_pinned(client, peer, topic_id, false).await
}

pub async fn reorder_pinned_forum_topics(
    client: Arc<Client>,
    peer: types::InputPeer,
    order: Vec<i32>,
    force: bool,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::MessagesReorderPinnedForumTopics {
                force,
                peer: Box::new(peer),
                order,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_forum_topics_by_id(
    client: Arc<Client>,
    peer: types::InputPeer,
    topics: Vec<i32>,
) -> Result<types::MessagesForumTopics, ClientError> {
    let response = client
        .invoke(
            &functions::MessagesGetForumTopicsByID {
                peer: Box::new(peer),
                topics,
            },
            Duration::from_secs(20),
        )
        .await?;
    cache_forum_topics(&client, &response);
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TlRead;
    use types::ctor;

    #[test]
    fn forum_topic_icons_request_uses_the_default_set_and_cache_hash() {
        use crate::TlWrite;
        let bytes = forum_topic_icons_request(-2_000_000_001).write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesGetStickerSet::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.hash, -2_000_000_001);
        assert!(matches!(
            *decoded.stickerset,
            types::InputStickerSet::InputStickerSetEmojiDefaultTopicIcons(_)
        ));
    }

    #[test]
    fn general_topic_requests_use_fixed_topic_and_one_changed_flag() {
        use crate::TlWrite;
        let peer: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 9_000_000_001,
            access_hash: -9,
        }
        .into();
        let bytes = general_topic_request(&peer, Some("Welcome".into()), None, None)
            .unwrap()
            .write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesEditForumTopic::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.peer, peer);
        assert_eq!(decoded.topic_id, GENERAL_TOPIC_ID);
        assert_eq!(decoded.title.as_deref(), Some("Welcome"));
        assert_eq!(decoded.icon_emoji_id, None);
        assert_eq!(decoded.closed, None);
        assert_eq!(decoded.hidden, None);

        for (closed, hidden) in [
            (Some(true), None),
            (Some(false), None),
            (None, Some(true)),
            (None, Some(false)),
        ] {
            let request = general_topic_request(&peer, None, closed, hidden).unwrap();
            assert_eq!(request.topic_id, GENERAL_TOPIC_ID);
            assert_eq!(request.title, None);
            assert_eq!(request.closed, closed);
            assert_eq!(request.hidden, hidden);
        }

        let basic: types::InputPeer = ctor::InputPeerChat { chat_id: 81 }.into();
        assert!(general_topic_request(&basic, None, Some(true), None).is_err());
        let user: types::InputPeer = ctor::InputPeerUser {
            user_id: 4_000_000_001,
            access_hash: -4,
        }
        .into();
        assert!(general_topic_request(&user, None, None, Some(true)).is_err());
    }

    #[test]
    fn forum_mode_wire_preserves_enablement_and_display_settings() {
        use crate::TlWrite;
        let channel: types::InputChannel = ctor::InputChannel {
            channel_id: 9_000_000_001,
            access_hash: -9,
        }
        .into();
        for (mode, expected) in [
            (ForumMode::Disabled, (false, false, false)),
            (
                ForumMode::Enabled {
                    tabs: false,
                    sidebar: false,
                },
                (true, false, false),
            ),
            (
                ForumMode::Enabled {
                    tabs: true,
                    sidebar: false,
                },
                (true, true, false),
            ),
            (
                ForumMode::Enabled {
                    tabs: false,
                    sidebar: true,
                },
                (true, false, true),
            ),
        ] {
            let bytes = toggle_forum_request(false, channel.clone(), mode)
                .unwrap()
                .write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::ChannelsToggleForum::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!(*decoded.channel, channel);
            assert_eq!((decoded.enabled, decoded.tabs, decoded.sidebar), expected);
        }
        assert!(toggle_forum_request(true, channel, ForumMode::Disabled).is_err());
        assert!(
            toggle_forum_request(
                false,
                ctor::InputChannelEmpty {}.into(),
                ForumMode::Disabled
            )
            .is_err()
        );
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

    fn topic(peer: types::Peer, id: i32, date: i32, top_message: i32) -> types::ForumTopic {
        ctor::ForumTopic {
            my: false,
            closed: false,
            pinned: false,
            short: false,
            hidden: false,
            title_missing: false,
            id,
            date,
            peer: Box::new(peer.clone()),
            title: "topic".into(),
            icon_color: 0,
            icon_emoji_id: None,
            top_message,
            read_inbox_max_id: 0,
            read_outbox_max_id: 0,
            unread_count: 0,
            unread_mentions_count: 0,
            unread_reactions_count: 0,
            unread_poll_votes_count: 0,
            from_id: Box::new(peer),
            notify_settings: Box::new(
                ctor::PeerNotifySettings::read_body(&mut &0u32.to_le_bytes()[..])
                    .unwrap()
                    .into(),
            ),
            draft: None,
        }
        .into()
    }

    fn page(
        topics: Vec<types::ForumTopic>,
        messages: Vec<types::Message>,
        order_by_create_date: bool,
    ) -> ctor::MessagesForumTopics {
        ctor::MessagesForumTopics {
            order_by_create_date,
            top_icons: None,
            count: 20,
            topics,
            messages,
            chats: vec![],
            users: vec![],
            pts: 2,
        }
    }

    #[test]
    fn forum_pages_use_the_server_order_and_exact_top_message() {
        let peer: types::Peer = ctor::PeerChannel { channel_id: 4 }.into();
        let other: types::Peer = ctor::PeerChannel { channel_id: 5 }.into();
        let mut page = page(
            vec![topic(peer.clone(), 3, 100, 12)],
            vec![message(other, 12, 720), message(peer, 12, 450)],
            false,
        );
        let mut seen = HashSet::new();
        assert!(matches!(
            advance_forum_page(&page, &mut seen),
            ForumCursor::Fetch(ForumOffset {
                date: 450,
                message_id: 12,
                topic_id: 3
            })
        ));
        page.order_by_create_date = true;
        assert!(matches!(
            advance_forum_page(&page, &mut seen),
            ForumCursor::Fetch(ForumOffset {
                date: 100,
                message_id: 12,
                topic_id: 3
            })
        ));
        assert!(matches!(
            advance_forum_page(&page, &mut seen),
            ForumCursor::Stalled
        ));
    }

    #[test]
    fn forum_pages_can_advance_past_missing_messages_and_deleted_topics() {
        let peer: types::Peer = ctor::PeerChannel { channel_id: 4 }.into();
        let page = page(vec![topic(peer, 3, 100, 12)], vec![], false);
        let mut seen = HashSet::new();
        assert!(matches!(
            advance_forum_page(&page, &mut seen),
            ForumCursor::Fetch(ForumOffset {
                date: 100,
                message_id: 0,
                topic_id: 3
            })
        ));
        let mut page = page;
        page.topics = vec![ctor::ForumTopicDeleted { id: 6 }.into()];
        assert!(matches!(
            advance_forum_page(&page, &mut seen),
            ForumCursor::Fetch(ForumOffset {
                date: 0,
                message_id: 0,
                topic_id: 6
            })
        ));
        page.topics.clear();
        assert!(matches!(
            advance_forum_page(&page, &mut seen),
            ForumCursor::Done
        ));
    }

    #[test]
    fn forum_filters_match_between_count_and_listing() {
        let peer = ctor::InputPeerSelf {}.into();
        let filters = ForumTopicFilters {
            query: Some("release".into()),
            icon_emoji_id: Some(14),
            closed: Some(false),
        };
        let count = filters.request(&peer, ForumOffset::default(), 1);
        let list = filters.request(
            &peer,
            ForumOffset {
                date: 200,
                message_id: 15,
                topic_id: 4,
            },
            20,
        );
        assert_eq!(
            (
                count.offset_date,
                count.offset_id,
                count.offset_topic,
                count.limit
            ),
            (0, 0, 0, 1)
        );
        assert_eq!(
            (
                list.offset_date,
                list.offset_id,
                list.offset_topic,
                list.limit
            ),
            (200, 15, 4, 20)
        );
        for request in [count, list] {
            assert_eq!(*request.peer, peer);
            assert_eq!(
                (request.q.as_deref(), request.icon_emoji_id, request.closed),
                (Some("release"), Some(14), Some(false))
            );
        }
        assert!(validate_forum_target(true, &peer).is_err());
        assert!(validate_forum_target(false, &ctor::InputPeerEmpty {}.into()).is_err());
    }
}
