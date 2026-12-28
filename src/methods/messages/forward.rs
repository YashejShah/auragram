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

use super::history::{get_history, get_messages_for_peer, history_message_id};
use super::send::{TextReply, send_as_input, text_reply_input};
use crate::{Client, ClientError};
use crate::tl::generated::{functions, types};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

pub fn extract_message_id(updates: &types::Updates) -> Option<i32> {
    match updates {
        types::Updates::Updates(value) => extract_from_updates(&value.updates),
        types::Updates::UpdatesCombined(value) => extract_from_updates(&value.updates),
        types::Updates::UpdateShortSentMessage(value) => Some(value.id),
        types::Updates::UpdateShortMessage(value) => Some(value.id),
        types::Updates::UpdateShortChatMessage(value) => Some(value.id),
        _ => None,
    }
}

fn extract_from_updates(updates: &[types::Update]) -> Option<i32> {
    updates.iter().find_map(|update| match update {
        types::Update::UpdateNewMessage(value) => match value.message.as_ref() {
            types::Message::Message(message) => Some(message.id),
            types::Message::MessageEmpty(_) | types::Message::MessageService(_) => None,
        },
        types::Update::UpdateNewChannelMessage(value) => match value.message.as_ref() {
            types::Message::Message(message) => Some(message.id),
            types::Message::MessageEmpty(_) | types::Message::MessageService(_) => None,
        },
        _ => None,
    })
}

/// Copy messages using Telegram's forwardMessages copy semantics. With
/// `drop_author=true` and captions retained, this matches Pyroblack's
/// `Message.copy()` behavior for media messages without reuploading content.
pub async fn copy_messages(
    client: Arc<Client>,
    from_peer: types::InputPeer,
    to_peer: types::InputPeer,
    ids: Vec<i32>,
) -> Result<Vec<i32>, ClientError> {
    let random_ids = (0..ids.len()).map(|_| rand::random()).collect();
    let response: types::Updates = client
        .invoke(
            &functions::MessagesForwardMessages {
                silent: false,
                background: false,
                with_my_score: false,
                drop_author: true,
                drop_media_captions: false,
                noforwards: false,
                allow_paid_floodskip: false,
                from_ephemeral: false,
                from_peer: Box::new(from_peer),
                id: ids,
                random_id: random_ids,
                to_peer: Box::new(to_peer),
                top_msg_id: None,
                reply_to: None,
                schedule_date: None,
                schedule_repeat_period: None,
                send_as: None,
                quick_reply_shortcut: None,
                effect: None,
                video_timestamp: None,
                allow_paid_stars: None,
                suggested_post: None,
            },
            Duration::from_secs(30),
        )
        .await?;
    Ok(extract_message_ids(&response))
}

pub fn extract_message_ids(updates: &types::Updates) -> Vec<i32> {
    let updates_slice = match updates {
        types::Updates::Updates(value) => &value.updates,
        types::Updates::UpdatesCombined(value) => &value.updates,
        _ => return extract_message_id(updates).into_iter().collect(),
    };
    updates_slice
        .iter()
        .filter_map(|update| match update {
            types::Update::UpdateNewMessage(value) => match value.message.as_ref() {
                types::Message::Message(message) => Some(message.id),
                _ => None,
            },
            types::Update::UpdateNewChannelMessage(value) => match value.message.as_ref() {
                types::Message::Message(message) => Some(message.id),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// Forward messages while preserving author attribution, matching the
/// high-level forward operation exposed by Pyroblack.
pub async fn forward_messages(
    client: Arc<Client>,
    from_peer: types::InputPeer,
    to_peer: types::InputPeer,
    ids: Vec<i32>,
) -> Result<Vec<i32>, ClientError> {
    forward_messages_internal(client, from_peer, to_peer, ids, false, false).await
}

/// Shared forward/copy implementation. `drop_author=true` is Telegram's copy
/// operation; `false` is a normal forward.
pub async fn forward_messages_internal(
    client: Arc<Client>,
    from_peer: types::InputPeer,
    to_peer: types::InputPeer,
    ids: Vec<i32>,
    drop_author: bool,
    drop_media_captions: bool,
) -> Result<Vec<i32>, ClientError> {
    let random_ids = (0..ids.len()).map(|_| rand::random()).collect();
    let response: types::Updates = client
        .invoke(
            &functions::MessagesForwardMessages {
                silent: false,
                background: false,
                with_my_score: false,
                drop_author,
                drop_media_captions,
                noforwards: false,
                allow_paid_floodskip: false,
                from_ephemeral: false,
                from_peer: Box::new(from_peer),
                id: ids,
                random_id: random_ids,
                to_peer: Box::new(to_peer),
                top_msg_id: None,
                reply_to: None,
                schedule_date: None,
                schedule_repeat_period: None,
                send_as: None,
                quick_reply_shortcut: None,
                effect: None,
                video_timestamp: None,
                allow_paid_stars: None,
                suggested_post: None,
            },
            Duration::from_secs(30),
        )
        .await?;
    Ok(extract_message_ids(&response))
}

/// A topic in the destination chat for a forwarded batch.
#[derive(Clone, Debug)]
pub enum ForwardTopic {
    /// A forum topic ID, or 1 for General.
    Forum(i32),
    /// The resolved topic peer in a channel's linked direct-message group.
    DirectMessage(types::InputPeer),
}

/// Routing and delivery options for forwarding messages or albums.
#[derive(Clone, Debug, Default)]
pub struct ForwardMessagesOptions {
    pub topic: Option<ForwardTopic>,
    pub silent: bool,
    /// Omit the original author's attribution. Defaults to an attributed forward.
    pub drop_author: bool,
    pub drop_media_captions: bool,
    /// Request protection against further forwarding and saving (bots only).
    pub protect_content: bool,
    /// Scheduled send time as Unix seconds.
    pub schedule_date: Option<i32>,
    pub send_as: Option<types::InputPeer>,
}

/// Forward the supplied message IDs in request order, keeping attribution by
/// default. Returns raw updates, including any random-ID or scheduled mappings.
/// No payment is authorized and Telegram enforces forwarding restrictions.
pub async fn forward_messages_with_options(
    client: Arc<Client>,
    from_peer: types::InputPeer,
    to_peer: types::InputPeer,
    ids: Vec<i32>,
    options: ForwardMessagesOptions,
) -> Result<types::Updates, ClientError> {
    let request = forward_request(client.stored().is_bot, from_peer, to_peer, ids, options)?;
    client.invoke(&request, Duration::from_secs(30)).await
}

fn forward_request(
    is_bot: bool,
    from_peer: types::InputPeer,
    to_peer: types::InputPeer,
    ids: Vec<i32>,
    options: ForwardMessagesOptions,
) -> Result<functions::MessagesForwardMessages, ClientError> {
    if matches!(from_peer, types::InputPeer::InputPeerEmpty(_))
        || matches!(to_peer, types::InputPeer::InputPeerEmpty(_))
        || ids.is_empty()
        || ids.iter().any(|id| *id <= 0)
    {
        return Err(ClientError::InvalidArgument(
            "forwarding requires two concrete peers and positive message IDs",
        ));
    }
    if ids.iter().collect::<BTreeSet<_>>().len() != ids.len() {
        return Err(ClientError::InvalidArgument(
            "forwarded message IDs must be distinct",
        ));
    }
    if options.protect_content && !is_bot {
        return Err(ClientError::InvalidArgument(
            "forwarded content protection requires a bot session",
        ));
    }
    let (top_msg_id, reply_to) = match options.topic {
        Some(ForwardTopic::Forum(id)) if id <= 0 => {
            return Err(ClientError::InvalidArgument(
                "forward forum topic ID must be positive",
            ));
        }
        Some(ForwardTopic::Forum(id)) => ((id != 1).then_some(id), None),
        Some(ForwardTopic::DirectMessage(topic_peer)) => (
            None,
            text_reply_input(TextReply::DirectMessageTopic { topic_peer })?.map(Box::new),
        ),
        None => (None, None),
    };
    let send_as = send_as_input(options.send_as)?;
    let mut used = BTreeSet::new();
    let random_id = (0..ids.len())
        .map(|_| {
            loop {
                let id = rand::random::<i64>();
                if id != 0 && used.insert(id) {
                    break id;
                }
            }
        })
        .collect();
    Ok(functions::MessagesForwardMessages {
        silent: options.silent,
        background: false,
        with_my_score: false,
        drop_author: options.drop_author,
        drop_media_captions: options.drop_media_captions,
        noforwards: options.protect_content,
        allow_paid_floodskip: false,
        from_ephemeral: false,
        from_peer: Box::new(from_peer),
        id: ids,
        random_id,
        to_peer: Box::new(to_peer),
        top_msg_id,
        reply_to,
        schedule_date: options.schedule_date,
        schedule_repeat_period: None,
        send_as,
        quick_reply_shortcut: None,
        effect: None,
        video_timestamp: None,
        allow_paid_stars: None,
        suggested_post: None,
    })
}

fn media_group_lookup_ids(message_id: i32) -> Vec<i32> {
    let first = message_id.saturating_sub(9).max(1);
    let last = message_id.saturating_add(9);
    (first..=last).collect()
}

fn same_peer(left: &types::Peer, right: &types::Peer) -> bool {
    match (left, right) {
        (types::Peer::PeerUser(left), types::Peer::PeerUser(right)) => {
            left.user_id == right.user_id
        }
        (types::Peer::PeerChat(left), types::Peer::PeerChat(right)) => {
            left.chat_id == right.chat_id
        }
        (types::Peer::PeerChannel(left), types::Peer::PeerChannel(right)) => {
            left.channel_id == right.channel_id
        }
        _ => false,
    }
}

fn input_peer_matches(input: &types::InputPeer, peer: &types::Peer, self_id: i64) -> bool {
    match input {
        types::InputPeer::InputPeerSelf(_) => {
            matches!(peer, types::Peer::PeerUser(value) if value.user_id == self_id)
        }
        types::InputPeer::InputPeerChat(value) => {
            matches!(peer, types::Peer::PeerChat(peer) if peer.chat_id == value.chat_id)
        }
        types::InputPeer::InputPeerUser(value) => {
            matches!(peer, types::Peer::PeerUser(peer) if peer.user_id == value.user_id)
        }
        types::InputPeer::InputPeerUserFromMessage(value) => {
            matches!(peer, types::Peer::PeerUser(peer) if peer.user_id == value.user_id)
        }
        types::InputPeer::InputPeerChannel(value) => {
            matches!(peer, types::Peer::PeerChannel(peer) if peer.channel_id == value.channel_id)
        }
        types::InputPeer::InputPeerChannelFromMessage(value) => {
            matches!(peer, types::Peer::PeerChannel(peer) if peer.channel_id == value.channel_id)
        }
        types::InputPeer::InputPeerEmpty(_) => false,
    }
}

fn is_media_group_member(
    message: &types::Message,
    anchor_peer: &types::Peer,
    grouped_id: i64,
) -> bool {
    match message {
        types::Message::Message(value) => {
            value.grouped_id == Some(grouped_id) && same_peer(&value.peer_id, anchor_peer)
        }
        _ => false,
    }
}

fn media_group_members(
    messages: Vec<types::Message>,
    anchor_peer: &types::Peer,
    grouped_id: i64,
) -> Vec<types::Message> {
    let mut members = BTreeMap::new();
    for message in messages {
        if !is_media_group_member(&message, anchor_peer, grouped_id) {
            continue;
        }
        let types::Message::Message(value) = message else {
            continue;
        };
        members
            .entry(value.id)
            .or_insert(types::Message::Message(value));
    }
    members.into_values().collect()
}

fn bot_method_invalid(error: &ClientError) -> bool {
    error
        .rpc_error()
        .is_some_and(|(_, message)| message == "BOT_METHOD_INVALID")
}

async fn discover_media_group(
    client: Arc<Client>,
    from_peer: types::InputPeer,
    message_id: i32,
) -> Result<Option<Vec<types::Message>>, ClientError> {
    if message_id <= 0 {
        return Err(ClientError::InvalidArgument("message id must be positive"));
    }
    let ids = media_group_lookup_ids(message_id);
    let candidates = get_messages_for_peer(client.clone(), from_peer.clone(), ids).await?;
    let anchor = candidates
        .iter()
        .find_map(|message| match message {
            types::Message::Message(value) if value.id == message_id => Some(value),
            _ => None,
        })
        .ok_or(ClientError::UnexpectedResponse)?;
    let anchor_peer = anchor.peer_id.as_ref().clone();
    if !input_peer_matches(
        &from_peer,
        &anchor_peer,
        client.stored().user_id as i64,
    ) {
        return Err(ClientError::UnexpectedResponse);
    }
    let Some(grouped_id) = anchor.grouped_id else {
        return Ok(None);
    };

    let mut members = media_group_members(candidates, &anchor_peer, grouped_id);
    if members.len() < 10 {
        let offset_id = if message_id > i32::MAX - 10 {
            0
        } else {
            message_id + 10
        };
        let history = match get_history(client.clone(), from_peer.clone(), offset_id, 20).await {
            Ok(history) => history,
            Err(error) if bot_method_invalid(&error) => Vec::new(),
            Err(error) => return Err(error),
        };
        members.extend(history);
        members = media_group_members(members, &anchor_peer, grouped_id);
    }
    Ok(Some(members))
}

/// Return the discovered members of the media group containing `message_id`.
///
/// Discovery is bounded to the nineteen direct neighboring IDs plus one nearby
/// history window when needed. Telegram does not provide a bounded lookup that
/// proves membership across arbitrary history gaps, so this is a best-effort
/// album expansion rather than a completeness guarantee. When exact member IDs
/// are already known, use [`copy_media_group_with_ids`].
pub async fn get_media_group(
    client: Arc<Client>,
    from_peer: types::InputPeer,
    message_id: i32,
) -> Result<Vec<types::Message>, ClientError> {
    discover_media_group(client, from_peer, message_id)
        .await?
        .ok_or(ClientError::InvalidArgument(
            "message does not belong to a media group",
        ))
}

/// Forward the album containing `message_id` in one request. Discovery is
/// bounded as in [`get_media_group`], and may not find members across large gaps.
/// An ungrouped anchor or fewer than two discovered items is an error, not a
/// single-message forward. Pass explicit IDs to [`forward_messages_with_options`]
/// if you already know the album's members.
pub async fn forward_media_group(
    client: Arc<Client>,
    from_peer: types::InputPeer,
    to_peer: types::InputPeer,
    message_id: i32,
    options: ForwardMessagesOptions,
) -> Result<types::Updates, ClientError> {
    let messages = get_media_group(client.clone(), from_peer.clone(), message_id).await?;
    if !(2..=10).contains(&messages.len()) {
        return Err(ClientError::InvalidArgument(
            "forwarding an album requires two to ten discovered items",
        ));
    }
    let ids = messages.iter().map(history_message_id).collect();
    forward_messages_with_options(client, from_peer, to_peer, ids, options).await
}

/// Copy a media group by passing any one of its message ids. Discovery uses the
/// bounded neighboring-ID/history scan documented on [`get_media_group`]. An
/// ungrouped anchor preserves the single-message copy behavior of
/// [`copy_messages`].
pub async fn copy_media_group(
    client: Arc<Client>,
    from_peer: types::InputPeer,
    to_peer: types::InputPeer,
    message_id: i32,
) -> Result<Vec<i32>, ClientError> {
    let Some(messages) = discover_media_group(client.clone(), from_peer.clone(), message_id).await?
    else {
        return copy_messages(client, from_peer, to_peer, vec![message_id]).await;
    };
    let ids = messages
        .iter()
        .filter_map(|message| match message {
            types::Message::Message(value) => Some(value.id),
            _ => None,
        })
        .collect();
    copy_messages(client, from_peer, to_peer, ids).await
}

fn normalize_media_group_ids(mut ids: Vec<i32>) -> Result<Vec<i32>, ClientError> {
    if !(2..=10).contains(&ids.len()) {
        return Err(ClientError::InvalidArgument(
            "media group copy requires between 2 and 10 message ids",
        ));
    }
    if ids.iter().any(|id| *id <= 0) {
        return Err(ClientError::InvalidArgument(
            "message ids must be positive",
        ));
    }
    ids.sort_unstable();
    if ids.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(ClientError::InvalidArgument(
            "message ids must be distinct",
        ));
    }
    Ok(ids)
}

fn validate_media_group_messages(
    messages: Vec<types::Message>,
    ids: &[i32],
    from_peer: &types::InputPeer,
    self_id: i64,
) -> Result<(), ClientError> {
    let mut matched = BTreeSet::new();
    let mut grouped_id = None;
    for message in messages {
        let types::Message::Message(value) = message else {
            continue;
        };
        if !ids.contains(&value.id) {
            return Err(ClientError::InvalidArgument(
                "messages outside the requested media group ids were returned",
            ));
        }
        if !input_peer_matches(from_peer, &value.peer_id, self_id) {
            return Err(ClientError::InvalidArgument(
                "message ids do not belong to the source peer",
            ));
        }
        matched.insert(value.id);
        match (grouped_id, value.grouped_id) {
            (None, Some(group)) => grouped_id = Some(group),
            (Some(expected), Some(group)) if expected == group => {}
            _ => {
                return Err(ClientError::InvalidArgument(
                    "message ids do not belong to one media group",
                ));
            }
        }
    }
    if matched.len() != ids.len() {
        return Err(ClientError::InvalidArgument(
            "not all media group message ids were found",
        ));
    }
    Ok(())
}

/// Copy a media group when its exact member IDs are already known. Unlike the
/// bounded anchor scan, this validates that every requested message exists in
/// the supplied source peer and shares one `grouped_id` before copying.
pub async fn copy_media_group_with_ids(
    client: Arc<Client>,
    from_peer: types::InputPeer,
    to_peer: types::InputPeer,
    ids: Vec<i32>,
) -> Result<Vec<i32>, ClientError> {
    let ids = normalize_media_group_ids(ids)?;
    let messages = get_messages_for_peer(client.clone(), from_peer.clone(), ids.clone()).await?;
    validate_media_group_messages(
        messages,
        &ids,
        &from_peer,
        client.stored().user_id as i64,
    )?;
    copy_messages(client, from_peer, to_peer, ids).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::expand_short_update;

    fn message(id: i32, peer: types::Peer, grouped_id: Option<i64>) -> types::Message {
        let update = expand_short_update(
            types::Updates::UpdateShortMessage(types::ctor::UpdateShortMessage {
                out: false,
                mentioned: false,
                media_unread: false,
                silent: false,
                id: 42,
                user_id: 777,
                message: "fixture".into(),
                pts: 1,
                pts_count: 1,
                date: 1_700_000_000,
                fwd_from: None,
                via_bot_id: None,
                reply_to: None,
                entities: None,
                ttl_period: None,
            }),
            123,
        )
        .expect("short fixture expands");
        let types::Update::UpdateNewMessage(update) = update else {
            panic!("fixture is not a message update");
        };
        let types::Message::Message(mut message) = *update.message else {
            panic!("fixture is not a full message");
        };
        message.id = id;
        message.peer_id = Box::new(peer);
        message.grouped_id = grouped_id;
        types::Message::Message(message)
    }

    fn user_peer(user_id: i64) -> types::Peer {
        types::ctor::PeerUser { user_id }.into()
    }

    fn input_user(user_id: i64) -> types::InputPeer {
        types::InputPeer::InputPeerUser(types::ctor::InputPeerUser {
            user_id,
            access_hash: 1,
        })
    }

    #[test]
    fn forward_options_preserve_order_and_keep_topic_routes_exclusive() {
        use crate::tl::{TlRead, TlWrite};
        use types::ctor;
        let from = input_user(777);
        let to: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 91,
            access_hash: 8,
        }
        .into();
        let topic_peer = input_user(888);
        for (topic, top, monoforum) in [
            (ForwardTopic::Forum(1), None, false),
            (ForwardTopic::Forum(8), Some(8), false),
            (ForwardTopic::DirectMessage(topic_peer.clone()), None, true),
        ] {
            let request = forward_request(
                true,
                from.clone(),
                to.clone(),
                vec![51, 42],
                ForwardMessagesOptions {
                    topic: Some(topic),
                    silent: true,
                    protect_content: true,
                    schedule_date: Some(100),
                    ..Default::default()
                },
            )
            .unwrap();
            let bytes = request.write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::MessagesForwardMessages::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!(*decoded.from_peer, from);
            assert_eq!(*decoded.to_peer, to);
            assert_eq!(decoded.id, vec![51, 42]);
            assert_eq!(decoded.random_id.len(), 2);
            assert!(decoded.random_id.iter().all(|id| *id != 0));
            assert_ne!(decoded.random_id[0], decoded.random_id[1]);
            assert_eq!(decoded.top_msg_id, top);
            if monoforum {
                assert!(
                    matches!(decoded.reply_to.as_deref(), Some(types::InputReplyTo::InputReplyToMonoForum(value)) if *value.monoforum_peer_id == topic_peer)
                );
            } else {
                assert!(decoded.reply_to.is_none());
            }
            assert!(decoded.silent && decoded.noforwards);
            assert!(!decoded.drop_author && !decoded.drop_media_captions);
            assert_eq!(decoded.schedule_date, Some(100));
            assert!(decoded.allow_paid_stars.is_none() && !decoded.allow_paid_floodskip);
        }
        assert!(
            forward_request(
                false,
                from.clone(),
                to.clone(),
                vec![1, 1],
                Default::default()
            )
            .is_err()
        );
        assert!(
            forward_request(
                false,
                from,
                to,
                vec![1],
                ForwardMessagesOptions {
                    protect_content: true,
                    ..Default::default()
                }
            )
            .is_err()
        );
    }

    #[test]
    fn media_group_lookup_ids_are_bounded_and_saturate_at_edges() {
        assert_eq!(media_group_lookup_ids(1), (1..=10).collect::<Vec<_>>());
        assert_eq!(media_group_lookup_ids(10), (1..=19).collect::<Vec<_>>());
        assert_eq!(
            media_group_lookup_ids(i32::MAX),
            ((i32::MAX - 9)..=i32::MAX).collect::<Vec<_>>()
        );
    }

    #[test]
    fn media_group_members_sort_dedup_and_isolate_peer_and_group() {
        let anchor_peer = user_peer(777);
        let other_peer = user_peer(778);
        let first = message(5, anchor_peer.clone(), Some(99));
        let duplicate = message(3, anchor_peer.clone(), Some(99));
        let messages = vec![
            first,
            duplicate.clone(),
            duplicate,
            message(4, anchor_peer.clone(), Some(100)),
            message(2, other_peer, Some(99)),
            message(1, anchor_peer.clone(), None),
        ];
        let members = media_group_members(messages, &anchor_peer, 99);
        let ids = members
            .iter()
            .map(|message| match message {
                types::Message::Message(value) => value.id,
                _ => panic!("members are full messages"),
            })
            .collect::<Vec<_>>();
        assert_eq!(ids, vec![3, 5]);
    }

    #[test]
    fn input_peer_matching_uses_stable_peer_kinds() {
        let user = user_peer(777);
        assert!(input_peer_matches(&input_user(777), &user, 123));
        assert!(!input_peer_matches(&input_user(778), &user, 123));
        assert!(input_peer_matches(
            &types::InputPeer::InputPeerSelf(types::ctor::InputPeerSelf {}),
            &user_peer(123),
            123,
        ));
        assert!(!input_peer_matches(
            &types::InputPeer::InputPeerEmpty(types::ctor::InputPeerEmpty {}),
            &user,
            123,
        ));
        let channel_peer = types::ctor::PeerChannel { channel_id: 900 }.into();
        let input_channel = types::InputPeer::InputPeerChannel(types::ctor::InputPeerChannel {
            channel_id: 900,
            access_hash: 1,
        });
        assert!(input_peer_matches(&input_channel, &channel_peer, 123));
    }

    #[test]
    fn explicit_media_group_ids_are_sorted_and_validated() {
        assert_eq!(normalize_media_group_ids(vec![5, 3]).unwrap(), vec![3, 5]);
        assert!(matches!(
            normalize_media_group_ids(vec![1]),
            Err(ClientError::InvalidArgument(
                "media group copy requires between 2 and 10 message ids"
            ))
        ));
        assert!(matches!(
            normalize_media_group_ids(vec![0, 1]),
            Err(ClientError::InvalidArgument("message ids must be positive"))
        ));
        assert!(matches!(
            normalize_media_group_ids(vec![1, 1]),
            Err(ClientError::InvalidArgument("message ids must be distinct"))
        ));
    }

    #[test]
    fn explicit_media_group_messages_require_same_peer_group_and_complete_ids() {
        let peer = user_peer(777);
        let input = input_user(777);
        let valid = vec![
            message(3, peer.clone(), Some(99)),
            message(5, peer.clone(), Some(99)),
        ];
        validate_media_group_messages(valid, &[3, 5], &input, 123).expect("valid group");

        let missing = vec![message(3, peer.clone(), Some(99))];
        assert!(matches!(
            validate_media_group_messages(missing, &[3, 5], &input, 123),
            Err(ClientError::InvalidArgument(
                "not all media group message ids were found"
            ))
        ));

        let wrong_group = vec![
            message(3, peer.clone(), Some(99)),
            message(5, peer.clone(), Some(100)),
        ];
        assert!(matches!(
            validate_media_group_messages(wrong_group, &[3, 5], &input, 123),
            Err(ClientError::InvalidArgument(
                "message ids do not belong to one media group"
            ))
        ));

        let wrong_peer = vec![
            message(3, peer.clone(), Some(99)),
            message(5, user_peer(778), Some(99)),
        ];
        assert!(matches!(
            validate_media_group_messages(wrong_peer, &[3, 5], &input, 123),
            Err(ClientError::InvalidArgument(
                "message ids do not belong to the source peer"
            ))
        ));
    }
}
