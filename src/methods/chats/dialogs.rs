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

//! Paginated access to a user account's dialog list.

use crate::contacts::get_dialogs_page;
use crate::storage::PeerKind;
use crate::tl::generated::{functions, types};
use crate::{Client, ClientError};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

/// Count the dialogs in a user account's folder without traversing its pages.
/// Use folder ID `0` for the main list or `1` for the archive. With
/// `pinned_only`, count only the entries from Telegram's pinned-dialog list.
pub async fn get_dialogs_count(
    client: Arc<Client>,
    folder_id: i32,
    pinned_only: bool,
) -> Result<usize, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "dialog counts require a user session",
        ));
    }
    if pinned_only {
        let types::MessagesPeerDialogs::MessagesPeerDialogs(result) =
            super::folders::get_pinned_dialogs(client, folder_id).await?;
        return Ok(result.dialogs.len());
    }
    let response = get_dialogs_page(&client, dialog_count_request(folder_id)).await?;
    dialog_count(&response)
}

fn dialog_count_request(folder_id: i32) -> functions::MessagesGetDialogs {
    functions::MessagesGetDialogs {
        exclude_pinned: false,
        folder_id: Some(folder_id),
        offset_date: 0,
        offset_id: 0,
        offset_peer: Box::new(types::InputPeer::InputPeerEmpty(
            types::ctor::InputPeerEmpty {},
        )),
        limit: 1,
        hash: 0,
    }
}

fn dialog_count(response: &types::MessagesDialogs) -> Result<usize, ClientError> {
    let count = match response {
        types::MessagesDialogs::MessagesDialogs(result) => return Ok(result.dialogs.len()),
        types::MessagesDialogs::MessagesDialogsSlice(result) => result.count,
        types::MessagesDialogs::MessagesDialogsNotModified(result) => result.count,
    };
    usize::try_from(count).map_err(|_| ClientError::UnexpectedResponse)
}

/// Fetch raw dialog information for a nonempty set of explicit peers.
/// This is a user-only operation. Returned users and chats update the peer
/// cache, but the response's update state does not alter dispatcher checkpoints.
pub async fn get_peer_dialogs(
    client: Arc<Client>,
    peers: Vec<types::InputDialogPeer>,
) -> Result<types::MessagesPeerDialogs, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "peer dialogs require a user session",
        ));
    }
    if peers.is_empty() {
        return Err(ClientError::InvalidArgument(
            "peer dialogs require at least one peer",
        ));
    }
    let response = client
        .invoke(
            &functions::MessagesGetPeerDialogs { peers },
            Duration::from_secs(20),
        )
        .await?;
    cache_peer_dialogs(&client, &response);
    Ok(response)
}

pub(super) fn cache_peer_dialogs(client: &Client, response: &types::MessagesPeerDialogs) {
    let types::MessagesPeerDialogs::MessagesPeerDialogs(result) = response;
    client.cache_chats(&result.chats);
    client.cache_users(&result.users);
}

type PeerKey = (u8, i64);

fn peer_key(peer: &types::Peer) -> PeerKey {
    match peer {
        types::Peer::PeerUser(value) => (PeerKind::User as u8, value.user_id),
        types::Peer::PeerChat(value) => (PeerKind::Group as u8, value.chat_id),
        types::Peer::PeerChannel(value) => (PeerKind::Channel as u8, value.channel_id),
    }
}

fn cached_input(client: &Client, peer: &types::Peer) -> Option<types::InputPeer> {
    match peer {
        types::Peer::PeerUser(value)
            if u64::try_from(value.user_id) == Ok(client.stored().user_id) =>
        {
            Some(types::InputPeer::InputPeerSelf(
                types::ctor::InputPeerSelf {},
            ))
        }
        types::Peer::PeerUser(value) => client.input_peer_of_kind(PeerKind::User, value.user_id),
        types::Peer::PeerChat(value) => Some(types::InputPeer::InputPeerChat(
            types::ctor::InputPeerChat {
                chat_id: value.chat_id,
            },
        )),
        types::Peer::PeerChannel(value) => {
            client.input_peer_of_kind(PeerKind::Channel, value.channel_id)
        }
    }
}

struct DialogOffset {
    peer: types::InputPeer,
    date: i32,
    id: i32,
}

enum Cursor {
    First,
    UnpinnedStart,
    After(DialogOffset),
    Done,
    Stalled,
}

/// Request dialog pages on demand without collecting the entire list.
///
/// The pager preserves Telegram's raw entries and does not deduplicate them.
/// A changing dialog list is not a consistent snapshot. Start a new pager to
/// scan the list again.
pub struct DialogPager {
    client: Arc<Client>,
    folder_id: Option<i32>,
    page_size: i32,
    cursor: Cursor,
    seen_offsets: HashSet<(PeerKey, i32, i32)>,
}

impl DialogPager {
    /// Construct a pager without fetching anything. Use `Some(0)` for the main
    /// list, `Some(1)` for the archive, or `None` to omit the folder filter.
    /// `page_size` must be in `1..=100`; bot sessions cannot list dialogs.
    pub fn new(
        client: Arc<Client>,
        folder_id: Option<i32>,
        page_size: i32,
    ) -> Result<Self, ClientError> {
        if client.stored().is_bot {
            return Err(ClientError::InvalidArgument(
                "dialog pagination requires a user session",
            ));
        }
        if !(1..=100).contains(&page_size) {
            return Err(ClientError::InvalidArgument(
                "dialog page size must be between 1 and 100",
            ));
        }
        Ok(Self {
            client,
            folder_id,
            page_size,
            cursor: Cursor::First,
            seen_offsets: HashSet::new(),
        })
    }

    /// Fetch the next page. A failed request leaves the cursor available for a
    /// retry. If a slice has no usable continuation or repeats an offset,
    /// return that slice but fail the next call with `UnexpectedResponse`.
    pub async fn next_page(&mut self) -> Result<Option<types::MessagesDialogs>, ClientError> {
        let first = matches!(self.cursor, Cursor::First);
        let (offset_peer, offset_date, offset_id) = match &self.cursor {
            Cursor::First | Cursor::UnpinnedStart => (
                types::InputPeer::InputPeerEmpty(types::ctor::InputPeerEmpty {}),
                0,
                0,
            ),
            Cursor::After(offset) => (offset.peer.clone(), offset.date, offset.id),
            Cursor::Done => return Ok(None),
            Cursor::Stalled => return Err(ClientError::UnexpectedResponse),
        };
        let page = get_dialogs_page(
            &self.client,
            functions::MessagesGetDialogs {
                exclude_pinned: !first,
                folder_id: self.folder_id,
                offset_date,
                offset_id,
                offset_peer: Box::new(offset_peer),
                limit: self.page_size,
                hash: 0,
            },
        )
        .await?;
        match &page {
            types::MessagesDialogs::MessagesDialogs(_) => self.cursor = Cursor::Done,
            types::MessagesDialogs::MessagesDialogsSlice(slice) if slice.dialogs.is_empty() => {
                self.cursor = Cursor::Done;
                return Ok(None);
            }
            types::MessagesDialogs::MessagesDialogsSlice(slice) => {
                self.cursor = advance_slice(first, slice, &mut self.seen_offsets, |peer| {
                    cached_input(&self.client, peer)
                });
            }
            types::MessagesDialogs::MessagesDialogsNotModified(_) => {
                self.cursor = Cursor::Stalled;
                return Err(ClientError::UnexpectedResponse);
            }
        }
        Ok(Some(page))
    }
}

fn advance_slice(
    first: bool,
    slice: &types::ctor::MessagesDialogsSlice,
    seen_offsets: &mut HashSet<(PeerKey, i32, i32)>,
    mut input_peer: impl FnMut(&types::Peer) -> Option<types::InputPeer>,
) -> Cursor {
    let mut first_has_pinned = false;
    let mut dates = HashMap::with_capacity(slice.messages.len());
    for message in &slice.messages {
        let (peer, id, date) = match message {
            types::Message::Message(value) => (&*value.peer_id, value.id, value.date),
            types::Message::MessageService(value) => (&*value.peer_id, value.id, value.date),
            types::Message::MessageEmpty(_) => continue,
        };
        if id > 0 && date > 0 {
            dates.insert((peer_key(peer), id), date);
        }
    }
    let mut has_unpinned = false;
    for dialog in slice.dialogs.iter().rev() {
        let types::Dialog::Dialog(dialog) = dialog else {
            continue;
        };
        if dialog.pinned {
            first_has_pinned = true;
            continue;
        }
        has_unpinned = true;
        let key = peer_key(&dialog.peer);
        let id = dialog.top_message;
        let Some(&date) = dates.get(&(key, id)) else {
            continue;
        };
        let Some(peer) = input_peer(&dialog.peer) else {
            continue;
        };
        if !seen_offsets.insert((key, id, date)) {
            return Cursor::Stalled;
        }
        return Cursor::After(DialogOffset { peer, date, id });
    }
    if first && first_has_pinned && !has_unpinned {
        Cursor::UnpinnedStart
    } else {
        Cursor::Stalled
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TlRead;
    use types::ctor;

    fn chat(id: i64) -> types::Peer {
        ctor::PeerChat { chat_id: id }.into()
    }

    fn dialog(peer: types::Peer, top_message: i32, pinned: bool) -> types::Dialog {
        let notify_settings =
            ctor::PeerNotifySettings::read_body(&mut &0u32.to_le_bytes()[..]).unwrap();
        ctor::Dialog {
            pinned,
            unread_mark: false,
            view_forum_as_messages: false,
            peer: Box::new(peer),
            top_message,
            read_inbox_max_id: 0,
            read_outbox_max_id: 0,
            unread_count: 0,
            unread_mentions_count: 0,
            unread_reactions_count: 0,
            unread_poll_votes_count: 0,
            notify_settings: Box::new(notify_settings.into()),
            pts: None,
            draft: None,
            folder_id: None,
            ttl_period: None,
        }
        .into()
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

    fn slice(
        dialogs: Vec<types::Dialog>,
        messages: Vec<types::Message>,
    ) -> ctor::MessagesDialogsSlice {
        ctor::MessagesDialogsSlice {
            count: 100,
            topics: None,
            dialogs,
            messages,
            chats: vec![],
            users: vec![],
        }
    }

    fn group_input(peer: &types::Peer) -> Option<types::InputPeer> {
        match peer {
            types::Peer::PeerChat(value) => Some(
                ctor::InputPeerChat {
                    chat_id: value.chat_id,
                }
                .into(),
            ),
            _ => None,
        }
    }

    #[test]
    fn continuation_matches_peer_and_exact_top_message_and_rejects_loops() {
        let page = slice(
            vec![dialog(chat(42), 12, false), dialog(chat(43), 12, false)],
            vec![
                message(chat(42), 12, 90),
                message(chat(43), 12, 80),
                message(ctor::PeerChannel { channel_id: 43 }.into(), 12, 99),
                message(chat(43), 11, 77),
            ],
        );
        let mut seen = HashSet::new();
        let Cursor::After(offset) = advance_slice(true, &page, &mut seen, group_input) else {
            panic!("missing cursor")
        };
        assert_eq!(offset.peer, group_input(&chat(43)).unwrap());
        assert_eq!((offset.id, offset.date), (12, 80));
        assert!(matches!(
            advance_slice(false, &page, &mut seen, group_input),
            Cursor::Stalled
        ));
    }

    #[test]
    fn pinned_only_first_slice_restarts_without_an_offset() {
        let pinned = slice(
            vec![dialog(chat(42), 12, true)],
            vec![message(chat(42), 12, 90)],
        );
        let mut seen = HashSet::new();
        assert!(matches!(
            advance_slice(true, &pinned, &mut seen, group_input),
            Cursor::UnpinnedStart
        ));
        assert!(matches!(
            advance_slice(false, &pinned, &mut seen, group_input),
            Cursor::Stalled
        ));
        assert!(seen.is_empty());
    }

    #[test]
    fn missing_top_message_or_access_hash_is_not_a_successful_end() {
        let page = slice(
            vec![dialog(chat(42), 12, false)],
            vec![message(chat(42), 11, 90)],
        );
        let mut seen = HashSet::new();
        assert!(matches!(
            advance_slice(true, &page, &mut seen, group_input),
            Cursor::Stalled
        ));
        let page = slice(
            vec![dialog(chat(42), 12, false)],
            vec![message(chat(42), 12, 90)],
        );
        assert!(matches!(
            advance_slice(true, &page, &mut seen, |_| None),
            Cursor::Stalled
        ));
        assert!(seen.is_empty());
    }

    #[test]
    fn dialog_count_request_uses_one_item_without_excluding_pins() {
        let request = dialog_count_request(1);
        assert_eq!(request.folder_id, Some(1));
        assert_eq!(
            (
                request.offset_date,
                request.offset_id,
                request.limit,
                request.hash
            ),
            (0, 0, 1, 0)
        );
        assert!(!request.exclude_pinned);
        assert!(matches!(
            *request.offset_peer,
            types::InputPeer::InputPeerEmpty(_)
        ));
    }

    #[test]
    fn dialog_count_uses_server_total_for_slices_and_full_length_otherwise() {
        let dialogs = vec![dialog(chat(42), 10, true), dialog(chat(43), 11, false)];
        let full = ctor::MessagesDialogs {
            topics: None,
            dialogs: dialogs.clone(),
            messages: vec![],
            chats: vec![],
            users: vec![],
        }
        .into();
        assert_eq!(dialog_count(&full).unwrap(), 2);
        let mut partial = slice(dialogs, vec![]);
        partial.count = 500;
        assert_eq!(dialog_count(&partial.clone().into()).unwrap(), 500);
        partial.count = -1;
        assert!(matches!(
            dialog_count(&partial.into()),
            Err(ClientError::UnexpectedResponse)
        ));
        let not_modified = ctor::MessagesDialogsNotModified { count: 7 }.into();
        assert_eq!(dialog_count(&not_modified).unwrap(), 7);
    }
}
