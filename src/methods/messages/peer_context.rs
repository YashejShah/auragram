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

use crate::ClientError;
use crate::tl::generated::types;

/// An accessible chat and the message in which another peer was seen.
///
/// Use the chat reference for the same authorization as the eventual request.
/// Telegram checks whether the target actually appeared in that message and
/// does not generally allow bots to use `FromMessage` references. This value
/// neither fetches the message nor stores access hashes in the peer cache.
#[derive(Clone)]
pub struct MessagePeerContext {
    source: types::InputPeer,
    message_id: i32,
}

impl std::fmt::Debug for MessagePeerContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MessagePeerContext")
            .field("message_id", &self.message_id)
            .finish_non_exhaustive()
    }
}

impl MessagePeerContext {
    /// Create a context from a known source chat and positive message ID.
    pub fn new(source: types::InputPeer, message_id: i32) -> Result<Self, ClientError> {
        if matches!(&source, types::InputPeer::InputPeerEmpty(_)) {
            return Err(ClientError::InvalidArgument(
                "source chat must not be empty",
            ));
        }
        if message_id <= 0 {
            return Err(ClientError::InvalidArgument("message id must be positive"));
        }
        Ok(Self { source, message_id })
    }

    /// Reference a user, channel, or basic group identified in the message.
    /// Basic groups do not require a message-scoped constructor.
    pub fn input_peer(&self, target: &types::Peer) -> Result<types::InputPeer, ClientError> {
        use types::{InputPeer, Peer, ctor};
        Ok(match target {
            Peer::PeerUser(peer) => {
                validate_target_id(peer.user_id)?;
                InputPeer::InputPeerUserFromMessage(ctor::InputPeerUserFromMessage {
                    peer: Box::new(self.source.clone()),
                    msg_id: self.message_id,
                    user_id: peer.user_id,
                })
            }
            Peer::PeerChannel(peer) => {
                validate_target_id(peer.channel_id)?;
                InputPeer::InputPeerChannelFromMessage(ctor::InputPeerChannelFromMessage {
                    peer: Box::new(self.source.clone()),
                    msg_id: self.message_id,
                    channel_id: peer.channel_id,
                })
            }
            Peer::PeerChat(peer) => {
                validate_target_id(peer.chat_id)?;
                InputPeer::InputPeerChat(ctor::InputPeerChat {
                    chat_id: peer.chat_id,
                })
            }
        })
    }

    /// Reference a user by its bare positive ID for a method taking `InputUser`.
    pub fn input_user(&self, user_id: i64) -> Result<types::InputUser, ClientError> {
        validate_target_id(user_id)?;
        Ok(types::InputUser::InputUserFromMessage(
            types::ctor::InputUserFromMessage {
                peer: Box::new(self.source.clone()),
                msg_id: self.message_id,
                user_id,
            },
        ))
    }

    /// Reference a channel by its bare positive ID for a method taking `InputChannel`.
    pub fn input_channel(&self, channel_id: i64) -> Result<types::InputChannel, ClientError> {
        validate_target_id(channel_id)?;
        Ok(types::InputChannel::InputChannelFromMessage(
            types::ctor::InputChannelFromMessage {
                peer: Box::new(self.source.clone()),
                msg_id: self.message_id,
                channel_id,
            },
        ))
    }
}

fn validate_target_id(id: i64) -> Result<(), ClientError> {
    if id <= 0 {
        return Err(ClientError::InvalidArgument(
            "peer id must be a bare positive id",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use types::{InputChannel, InputPeer, InputUser, Peer, ctor};

    fn source() -> InputPeer {
        InputPeer::InputPeerChannel(ctor::InputPeerChannel {
            channel_id: 12,
            access_hash: 34,
        })
    }

    #[test]
    fn builds_message_scoped_user_and_channel_inputs() {
        let source = source();
        let context = MessagePeerContext::new(source.clone(), 56).unwrap();
        let user_peer = Peer::PeerUser(ctor::PeerUser { user_id: 78 });
        let channel_peer = Peer::PeerChannel(ctor::PeerChannel { channel_id: 90 });
        assert!(
            matches!(context.input_peer(&user_peer).unwrap(), InputPeer::InputPeerUserFromMessage(p)
            if *p.peer == source && p.msg_id == 56 && p.user_id == 78)
        );
        assert!(
            matches!(context.input_peer(&channel_peer).unwrap(), InputPeer::InputPeerChannelFromMessage(p)
            if *p.peer == source && p.msg_id == 56 && p.channel_id == 90)
        );
        assert!(
            matches!(context.input_user(78).unwrap(), InputUser::InputUserFromMessage(p)
            if *p.peer == source && p.msg_id == 56 && p.user_id == 78)
        );
        assert!(
            matches!(context.input_channel(90).unwrap(), InputChannel::InputChannelFromMessage(p)
            if *p.peer == source && p.msg_id == 56 && p.channel_id == 90)
        );
        let group = Peer::PeerChat(ctor::PeerChat { chat_id: 123 });
        assert_eq!(
            context.input_peer(&group).unwrap(),
            InputPeer::InputPeerChat(ctor::InputPeerChat { chat_id: 123 })
        );
    }

    #[test]
    fn rejects_empty_source_and_nonpositive_message_and_peer_ids() {
        let empty = InputPeer::InputPeerEmpty(ctor::InputPeerEmpty {});
        assert!(MessagePeerContext::new(empty, 1).is_err());
        assert!(MessagePeerContext::new(source(), 0).is_err());
        let context = MessagePeerContext::new(source(), 1).unwrap();
        assert!(context.input_user(0).is_err());
        assert!(context.input_channel(-1_000_000_000_090).is_err());
        assert!(
            context
                .input_peer(&Peer::PeerChat(ctor::PeerChat { chat_id: -1 }))
                .is_err()
        );
    }

    #[test]
    fn context_debug_does_not_print_peer_credentials() {
        let context = MessagePeerContext::new(source(), 56).unwrap();
        assert_eq!(
            format!("{context:?}"),
            "MessagePeerContext { message_id: 56, .. }"
        );
    }
}
