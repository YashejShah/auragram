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

use super::history::{get_discussion_root, get_messages_for_peer, history_message_id};
use crate::methods::channels::input_channel_from_peer;
use crate::methods::contacts::PeerRef;
use crate::tl::generated::{functions, types};
use crate::{Client, ClientError, RetryPolicy};
use std::sync::Arc;
use std::time::Duration;

/// Controls whether a link includes grouped media or its thread context.
#[derive(Clone, Copy, Debug, Default)]
pub struct MessageLinkOptions {
    pub grouped: bool,
    pub thread: bool,
}

/// Request Telegram's link and embed HTML for a channel or supergroup message.
/// Requires a user session. Exporting a link does not grant access to the chat.
pub async fn export_message_link(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    options: MessageLinkOptions,
) -> Result<types::ExportedMessageLink, ClientError> {
    let request = export_message_link_request(client.stored().is_bot, peer, message_id, options)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::RetrySafe)
        .await
}

fn export_message_link_request(
    is_bot: bool,
    peer: types::InputPeer,
    message_id: i32,
    options: MessageLinkOptions,
) -> Result<functions::ChannelsExportMessageLink, ClientError> {
    if is_bot || message_id <= 0 {
        return Err(ClientError::InvalidArgument(
            "exporting a message link requires a user session and positive message ID",
        ));
    }
    let channel = input_channel_from_peer(&peer).ok_or(ClientError::InvalidArgument(
        "exporting a message link requires a channel or supergroup peer",
    ))?;
    Ok(functions::ChannelsExportMessageLink {
        grouped: options.grouped,
        thread: options.thread,
        channel: Box::new(channel),
        id: message_id,
    })
}

/// Fetch the message at a public or private `t.me` channel or supergroup link.
/// Topic paths are supported; only the selected message is returned, not the
/// album, thread, or any highlighted item. Comment links require a user session
/// and return the comment in the linked discussion group, not the channel post.
/// This does not join the chat or bypass Telegram's access checks.
pub async fn get_message_by_link(
    client: Arc<Client>,
    link: &str,
) -> Result<Option<types::Message>, ClientError> {
    let (target, id, comment) = message_link_target(link)?;
    if comment.is_some() && client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "comment links require a user session",
        ));
    }
    let peer = client.resolve_peer_ref(target).await?;
    if input_channel_from_peer(&peer).is_none() {
        return Err(ClientError::InvalidArgument(
            "message link does not refer to a channel or supergroup",
        ));
    }
    if let Some(comment) = comment {
        let root = get_discussion_root(client.clone(), peer, id).await?;
        let channel_id = match &root.peer {
            types::InputPeer::InputPeerChannel(channel) => channel.channel_id,
            _ => return Err(ClientError::UnexpectedResponse),
        };
        let messages = get_messages_for_peer(client, root.peer, vec![comment]).await?;
        return Ok(messages
            .into_iter()
            .find(|message| is_linked_comment(message, channel_id, root.message_id, comment)));
    }
    let messages = get_messages_for_peer(client, peer, vec![id]).await?;
    Ok(messages.into_iter().find(|message| {
        !matches!(message, types::Message::MessageEmpty(_)) && history_message_id(message) == id
    }))
}

fn is_linked_comment(
    message: &types::Message,
    channel_id: i64,
    root_id: i32,
    comment_id: i32,
) -> bool {
    if comment_id <= root_id || history_message_id(message) != comment_id {
        return false;
    }
    let (peer, reply) = match message {
        types::Message::Message(value) => (&*value.peer_id, value.reply_to.as_deref()),
        types::Message::MessageService(value) => (&*value.peer_id, value.reply_to.as_deref()),
        types::Message::MessageEmpty(_) => return false,
    };
    let in_group = |peer: &types::Peer| matches!(peer, types::Peer::PeerChannel(value) if value.channel_id == channel_id);
    if !in_group(peer) {
        return false;
    }
    match reply {
        Some(types::MessageReplyHeader::MessageReplyHeader(header)) => match header.reply_to_top_id
        {
            Some(top) => top == root_id,
            None => {
                header.reply_to_msg_id == Some(root_id)
                    && header.reply_to_peer_id.as_deref().is_none_or(in_group)
            }
        },
        _ => false,
    }
}

fn message_link_target(link: &str) -> Result<(PeerRef, i32, Option<i32>), ClientError> {
    const INVALID: ClientError =
        ClientError::InvalidArgument("unsupported or malformed t.me message link");
    let link = link.trim();
    let link = link
        .strip_prefix("https://")
        .or_else(|| link.strip_prefix("http://"))
        .unwrap_or(link);
    let link = link.strip_prefix("t.me/").ok_or(INVALID)?;
    let (path, query) = link.split_once('?').unwrap_or((link, ""));
    if link.contains('#') {
        return Err(INVALID);
    }
    let mut comment = None;
    if !query.is_empty() {
        for part in query.split('&') {
            let (key, value) = part.split_once('=').unwrap_or((part, ""));
            match key {
                "comment" if comment.is_none() => {
                    comment = Some(positive_link_id(value).ok_or(INVALID)?);
                }
                "single" | "thread" | "t" | "task" | "option" => {}
                _ => return Err(INVALID),
            }
        }
    }
    let mut segments = path.split('/');
    let chat = segments.next().ok_or(INVALID)?;
    let target = if chat == "c" {
        let channel: i64 = positive_link_id(segments.next().ok_or(INVALID)?).ok_or(INVALID)?;
        let id = (-1_000_000_000_000i64)
            .checked_sub(channel)
            .ok_or(INVALID)?;
        PeerRef::Id(id)
    } else if !chat.eq_ignore_ascii_case("c")
        && !chat.eq_ignore_ascii_case("m")
        && chat.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && chat
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        PeerRef::Username(chat.to_owned())
    } else {
        return Err(INVALID);
    };
    let first: i32 = positive_link_id(segments.next().ok_or(INVALID)?).ok_or(INVALID)?;
    let id = match segments.next() {
        Some(message) => positive_link_id(message).ok_or(INVALID)?,
        None => first,
    };
    if segments.next().is_some() {
        return Err(INVALID);
    }
    Ok((target, id, comment))
}

fn positive_link_id<T: std::str::FromStr + PartialOrd + Default>(text: &str) -> Option<T> {
    if !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()) {
        text.parse::<T>().ok().filter(|value| *value > T::default())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tl::{TlRead, TlWrite};
    use types::ctor;

    #[test]
    fn public_and_private_links_select_the_message_not_the_topic() {
        for link in ["https://t.me/Forum/487", "t.me/Forum/322/487?single&t=12"] {
            assert!(
                matches!(message_link_target(link), Ok((PeerRef::Username(name), 487, None)) if name == "Forum")
            );
        }
        for link in [
            "https://t.me/c/1192302355/487",
            "https://t.me/c/1192302355/322/487?task=8",
        ] {
            assert!(matches!(
                message_link_target(link),
                Ok((PeerRef::Id(-1_001_192_302_355), 487, None))
            ));
        }
    }

    #[test]
    fn malformed_or_different_link_targets_are_rejected() {
        for link in [
            "https://t.me.evil/Forum/1",
            "https://t.me@evil/Forum/1",
            "https://t.me/Forum/0",
            "https://t.me/Forum/+1",
            "https://t.me/Forum/2147483648",
            "t.me/c/9223372036854775807/1",
            "t.me/c/0/1",
            "t.me/Forum/1/2/3",
            "t.me/Forum/1?%63omment=8",
            "t.me/Forum/1?comment",
            "t.me/Forum/1?comment=0",
            "t.me/Forum/1?comment=2147483648",
            "t.me/Forum/1?comment=8&comment=9",
            "t.me/Forum/s/1",
            "t.me/m/123",
            "tg://resolve?domain=Forum&post=1",
        ] {
            assert!(
                matches!(
                    message_link_target(link),
                    Err(ClientError::InvalidArgument(_))
                ),
                "{link}"
            );
        }
    }

    #[test]
    fn comment_links_keep_the_post_and_comment_ids_separate() {
        assert!(
            matches!(message_link_target("https://t.me/Channel/51?single&comment=8"), Ok((PeerRef::Username(name), 51, Some(8))) if name == "Channel")
        );
        assert!(matches!(
            message_link_target("https://t.me/c/1192302355/51?comment=8"),
            Ok((PeerRef::Id(-1_001_192_302_355), 51, Some(8)))
        ));
    }

    #[test]
    fn comment_matching_checks_the_linked_group_and_authoritative_thread_root() {
        let peer = |channel_id| types::Peer::from(ctor::PeerChannel { channel_id });
        let message =
            |channel_id, id, parent, top, parent_channel: Option<i64>| -> types::Message {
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
                    peer_id: Box::new(peer(channel_id)),
                    saved_peer_id: None,
                    reply_to: Some(Box::new(
                        ctor::MessageReplyHeader {
                            reply_to_scheduled: false,
                            forum_topic: false,
                            quote: false,
                            reply_to_ephemeral: false,
                            reply_to_msg_id: Some(parent),
                            reply_to_peer_id: parent_channel.map(|id| Box::new(peer(id))),
                            reply_from: None,
                            reply_media: None,
                            reply_to_top_id: top,
                            quote_text: None,
                            quote_entities: None,
                            quote_offset: None,
                            todo_item_id: None,
                            poll_option: None,
                            quote_rich: None,
                        }
                        .into(),
                    )),
                    date: 1,
                    action: Box::new(ctor::MessageActionEmpty {}.into()),
                    reactions: None,
                    ttl_period: None,
                }
                .into()
            };
        assert!(is_linked_comment(
            &message(99, 51, 8, None, None),
            99,
            8,
            51
        ));
        assert!(is_linked_comment(
            &message(99, 51, 30, Some(8), None),
            99,
            8,
            51
        ));
        assert!(!is_linked_comment(
            &message(99, 51, 8, Some(7), None),
            99,
            8,
            51
        ));
        assert!(!is_linked_comment(
            &message(99, 51, 8, None, Some(42)),
            99,
            8,
            51
        ));
        assert!(!is_linked_comment(
            &message(42, 51, 8, Some(8), None),
            99,
            8,
            51
        ));
        assert!(!is_linked_comment(
            &message(99, 50, 8, Some(8), None),
            99,
            8,
            51
        ));
        assert!(!is_linked_comment(
            &message(99, 8, 8, Some(8), None),
            99,
            8,
            8
        ));
    }

    #[test]
    fn export_keeps_album_thread_and_contextual_channel() {
        let channel: types::InputPeer = ctor::InputPeerChannelFromMessage {
            peer: Box::new(ctor::InputPeerChat { chat_id: 6 }.into()),
            msg_id: 17,
            channel_id: 81,
        }
        .into();
        let options = MessageLinkOptions {
            grouped: true,
            thread: true,
        };
        let request = export_message_link_request(false, channel.clone(), 51, options).unwrap();
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ChannelsExportMessageLink::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.id, 51);
        assert!(decoded.grouped && decoded.thread);
        assert!(
            matches!(*decoded.channel, types::InputChannel::InputChannelFromMessage(value) if value.channel_id == 81 && value.msg_id == 17)
        );
        assert!(export_message_link_request(true, channel.clone(), 51, options).is_err());
        assert!(export_message_link_request(false, channel, 0, options).is_err());
        assert!(
            export_message_link_request(false, ctor::InputPeerSelf {}.into(), 51, options).is_err()
        );
    }
}
