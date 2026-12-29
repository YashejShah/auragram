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

use crate::client::{Client, ClientError};
use crate::storage::PeerKind;
use crate::tl::generated::{functions, types};
use std::sync::Arc;
use std::time::Duration;

/// Resolve a public username to an input peer.
///
/// Resolution always asks Telegram, because a username can change hands at
/// any moment and a stale answer would silently target the wrong peer. Names
/// seen in the last few minutes can instead be answered from memory by
/// opting in with `Client::set_username_cache_enabled` — useful for bulk
/// lookup tooling, since `contacts.resolveUsername` is rate-limited heavily.
pub async fn resolve_username(
    client: Arc<Client>,
    username: &str,
) -> Result<Option<types::InputPeer>, ClientError> {
    let username = username.trim_start_matches('@');
    if let Some(peer) = client.recent_username_peer(username) {
        return Ok(Some(peer));
    }
    let query = functions::ContactsResolveUsername {
        username: username.to_string(),
        referer: None,
    };
    let resolved: types::ContactsResolvedPeer =
        match client.invoke(&query, Duration::from_secs(20)).await {
            Ok(resolved) => resolved,
            Err(error) => {
                if matches!(
                    error.rpc_error(),
                    Some((400, "USERNAME_NOT_OCCUPIED" | "USERNAME_INVALID"))
                ) {
                    client.forget_username(username);
                }
                return Err(error);
            }
        };
    let types::ContactsResolvedPeer::ContactsResolvedPeer(value) = resolved;
    client.cache_users(&value.users);
    client.cache_chats(&value.chats);
    match *value.peer {
        types::Peer::PeerUser(peer) => Ok(client.input_peer_of_kind(
            PeerKind::User,
            peer.user_id,
        )),
        types::Peer::PeerChannel(peer) => {
            Ok(client
                .input_channel(peer.channel_id)
                .and_then(|channel| match channel {
                    types::InputChannel::InputChannel(value) => Some(
                        types::InputPeer::InputPeerChannel(types::ctor::InputPeerChannel {
                            channel_id: value.channel_id,
                            access_hash: value.access_hash,
                        }),
                    ),
                    _ => None,
                }))
        }
        types::Peer::PeerChat(peer) => Ok(Some(types::InputPeer::InputPeerChat(
            types::ctor::InputPeerChat {
                chat_id: peer.chat_id,
            },
        ))),
    }
}

fn phone_lookup_number(phone: &str) -> Result<&str, ClientError> {
    let phone = phone.trim();
    let digits = phone.strip_prefix('+').unwrap_or(phone);
    if digits.is_empty() || digits.len() > 15 || digits.starts_with('0')
        || !digits.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(ClientError::InvalidArgument(
            "phone must be international digits with an optional leading plus",
        ));
    }
    Ok(digits)
}

/// Resolve one international phone number using Telegram's privacy rules.
///
/// This endpoint is user-only. This helper serializes lookups per client and
/// waits at least three seconds after each attempt before starting the next.
/// Phone numbers are not stored in the peer cache. An unavailable number
/// returns `Ok(None)`; other Telegram errors are returned to the caller.
pub async fn resolve_phone(
    client: Arc<Client>,
    phone: &str,
) -> Result<Option<types::InputPeer>, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument("phone lookup requires a user session"));
    }
    let digits = phone_lookup_number(phone)?;
    let response = match client.resolve_phone_rpc(digits.to_owned()).await {
        Ok(response) => response,
        Err(error) if error.rpc_error() == Some((400, "PHONE_NOT_OCCUPIED")) => return Ok(None),
        Err(error) => return Err(error),
    };
    let types::ContactsResolvedPeer::ContactsResolvedPeer(response) = response;
    let types::Peer::PeerUser(peer) = *response.peer else {
        return Err(ClientError::UnexpectedResponse);
    };
    client.cache_users(&response.users);
    Ok(phone_lookup_input(peer.user_id, &response.users))
}

fn phone_lookup_input(user_id: i64, users: &[types::User]) -> Option<types::InputPeer> {
    users.iter().find_map(|user| {
        let types::User::User(user) = user else { return None; };
        if user.id != user_id || user.deleted {
            return None;
        }
        if user.self_ {
            return Some(types::InputPeer::InputPeerSelf(types::ctor::InputPeerSelf {}));
        }
        let access_hash = user.access_hash.filter(|hash| !user.min && *hash != 0)?;
        Some(types::InputPeer::InputPeerUser(types::ctor::InputPeerUser { user_id, access_hash }))
    })
}

pub async fn get_me(client: Arc<Client>) -> Result<types::User, ClientError> {
    let users: Vec<types::User> = client
        .invoke(
            &functions::UsersGetUsers {
                id: vec![types::InputUser::InputUserSelf(
                    types::ctor::InputUserSelf {},
                )],
            },
            Duration::from_secs(15),
        )
        .await?;
    client.cache_users(&users);
    users
        .into_iter()
        .next()
        .ok_or(ClientError::UnexpectedResponse)
}

pub async fn get_users(
    client: Arc<Client>,
    user_ids: Vec<i64>,
) -> Result<Vec<types::User>, ClientError> {
    let mut input_users = Vec::with_capacity(user_ids.len());
    for user_id in user_ids {
        match client.input_peer(user_id) {
            Some(types::InputPeer::InputPeerUser(value)) => {
                input_users.push(types::InputUser::InputUser(types::ctor::InputUser {
                    user_id: value.user_id,
                    access_hash: value.access_hash,
                }));
            }
            _ => return Err(ClientError::UnknownPeer(user_id)),
        }
    }
    get_users_with_inputs(client, input_users).await
}

/// Fetch users from explicit Telegram references, including message-scoped ones
/// from [`crate::messages::MessagePeerContext::input_user`]. Full records update
/// the account's peer cache.
pub async fn get_users_with_inputs(
    client: Arc<Client>,
    input_users: Vec<types::InputUser>,
) -> Result<Vec<types::User>, ClientError> {
    let users: Vec<types::User> = client
        .invoke(
            &functions::UsersGetUsers { id: input_users },
            Duration::from_secs(20),
        )
        .await?;
    client.cache_users(&users);
    Ok(users)
}

pub async fn get_contacts(client: Arc<Client>) -> Result<types::ContactsContacts, ClientError> {
    let response: types::ContactsContacts = client
        .invoke(
            &functions::ContactsGetContacts { hash: 0 },
            Duration::from_secs(20),
        )
        .await?;
    if let types::ContactsContacts::ContactsContacts(value) = &response {
        client.cache_users(&value.users);
    }
    Ok(response)
}

/// Count entries in Telegram's returned contact list for a user session.
/// This counts contact records, not the separate saved-address-book counter.
pub async fn get_contacts_count(client: Arc<Client>) -> Result<usize, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "counting contacts requires a user session",
        ));
    }
    let types::ContactsContacts::ContactsContacts(contacts) = get_contacts(client).await? else {
        return Err(ClientError::UnexpectedResponse);
    };
    Ok(contacts.contacts.len())
}

/// Server-side result filters for [`search_contacts`].
#[derive(Clone, Copy, Debug, Default)]
pub struct ContactSearchOptions {
    pub broadcasts: bool,
    pub bots: bool,
}

/// Search via Telegram from a user session. Keeps the server's `my_results`
/// and `results` lists separate, together with their user and chat records.
/// This is not a local search of the address book.
pub async fn search_contacts(
    client: Arc<Client>,
    query: impl Into<String>,
    limit: i32,
    options: ContactSearchOptions,
) -> Result<types::ContactsFound, ClientError> {
    let request = contact_search_request(client.stored().is_bot, query.into(), limit, options)?;
    let response = client
        .invoke_with_retry(
            &request,
            Duration::from_secs(20),
            crate::RetryPolicy::RetrySafe,
        )
        .await?;
    let types::ContactsFound::ContactsFound(found) = &response;
    client.cache_users(&found.users);
    client.cache_chats(&found.chats);
    Ok(response)
}

fn contact_search_request(
    is_bot: bool,
    query: String,
    limit: i32,
    options: ContactSearchOptions,
) -> Result<functions::ContactsSearch, ClientError> {
    if is_bot || query.trim().is_empty() || !(1..=100).contains(&limit) {
        return Err(ClientError::InvalidArgument(
            "contact search requires a user session, nonempty query, and limit in 1..=100",
        ));
    }
    Ok(functions::ContactsSearch {
        broadcasts: options.broadcasts,
        bots: options.bots,
        q: query,
        limit,
    })
}

/// Replace your private note about a contact from a user session. Pass `None`
/// to clear it. Telegram validates that the user is in your contacts.
pub async fn set_contact_note(
    client: Arc<Client>,
    user: types::InputUser,
    note: Option<types::TextWithEntities>,
) -> Result<bool, ClientError> {
    let request = contact_note_request(client.stored().is_bot, user, note)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

fn contact_note_request(
    is_bot: bool,
    user: types::InputUser,
    note: Option<types::TextWithEntities>,
) -> Result<functions::ContactsUpdateContactNote, ClientError> {
    if is_bot
        || matches!(
            user,
            types::InputUser::InputUserEmpty(_) | types::InputUser::InputUserSelf(_)
        )
    {
        return Err(ClientError::InvalidArgument(
            "contact notes require a user session and an explicit contact user",
        ));
    }
    let note = note.unwrap_or_else(|| {
        types::ctor::TextWithEntities {
            text: String::new(),
            entities: vec![],
        }
        .into()
    });
    Ok(functions::ContactsUpdateContactNote {
        id: Box::new(user),
        note: Box::new(note),
    })
}

pub async fn add_contact(
    client: Arc<Client>,
    phone: String,
    first_name: String,
    last_name: String,
) -> Result<types::ContactsImportedContacts, ClientError> {
    client
        .invoke(
            &functions::ContactsImportContacts {
                contacts: vec![types::InputContact::InputPhoneContact(
                    types::ctor::InputPhoneContact {
                        client_id: rand::random(),
                        phone,
                        first_name,
                        last_name,
                        note: None,
                    },
                )],
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn delete_contacts(
    client: Arc<Client>,
    users: Vec<types::InputUser>,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::ContactsDeleteContacts { id: users },
            Duration::from_secs(20),
        )
        .await
}

pub async fn block_peer(client: Arc<Client>, peer: types::InputPeer) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::ContactsBlock {
                my_stories_from: false,
                id: Box::new(peer),
            },
            Duration::from_secs(15),
        )
        .await
}

pub async fn unblock_peer(
    client: Arc<Client>,
    peer: types::InputPeer,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::ContactsUnblock {
                my_stories_from: false,
                id: Box::new(peer),
            },
            Duration::from_secs(15),
        )
        .await
}

#[derive(Clone, Debug)]
pub enum PeerRef {
    SelfPeer,
    Id(i64),
    Username(String),
    Input(types::InputPeer),
}

impl From<i64> for PeerRef {
    fn from(value: i64) -> Self {
        Self::Id(value)
    }
}

impl From<&str> for PeerRef {
    fn from(value: &str) -> Self {
        if value.eq_ignore_ascii_case("me") || value.eq_ignore_ascii_case("self") {
            Self::SelfPeer
        } else if let Ok(id) = value.parse::<i64>() {
            Self::Id(id)
        } else {
            Self::Username(value.to_string())
        }
    }
}

fn numeric_peer_target(id: i64) -> Option<(PeerKind, i64)> {
    const CHANNEL_MARK: i64 = -1_000_000_000_000;
    match id {
        0 => None,
        1.. => Some((PeerKind::User, id)),
        id if id < CHANNEL_MARK => Some((PeerKind::Channel, CHANNEL_MARK - id)),
        id => Some((PeerKind::Group, -id)),
    }
}

fn numeric_peer_lookup_miss(error: &ClientError, kind: PeerKind) -> bool {
    match error.rpc_error() {
        Some((400, "PEER_ID_INVALID")) => true,
        Some((400, "USER_ID_INVALID")) => kind == PeerKind::User,
        Some((400, "CHAT_ID_INVALID")) => kind == PeerKind::Group,
        Some((400, "CHANNEL_INVALID")) => kind == PeerKind::Channel,
        _ => false,
    }
}

async fn resolve_numeric_peer(client: Arc<Client>, id: i64) -> Result<types::InputPeer, ClientError> {
    let (kind, bare_id) = numeric_peer_target(id).ok_or(ClientError::UnknownPeer(id))?;
    if kind == PeerKind::User && u64::try_from(id) == Ok(client.stored().user_id) {
        return Ok(types::InputPeer::InputPeerSelf(types::ctor::InputPeerSelf {}));
    }
    if let Some(input) = client.input_peer(id) {
        return Ok(input);
    }
    let result = match kind {
        PeerKind::User => get_users_with_inputs(
            client.clone(),
            vec![types::InputUser::InputUser(types::ctor::InputUser {
                user_id: bare_id,
                access_hash: 0,
            })],
        )
        .await
        .map(|_| ()),
        PeerKind::Group => crate::channels::get_basic_chats(client.clone(), vec![bare_id])
            .await
            .map(|_| ()),
        PeerKind::Channel => crate::channels::get_channels(
            client.clone(),
            vec![types::InputChannel::InputChannel(types::ctor::InputChannel {
                channel_id: bare_id,
                access_hash: 0,
            })],
        )
        .await
        .map(|_| ()),
    };
    if let Err(error) = result {
        if !numeric_peer_lookup_miss(&error, kind) {
            return Err(error);
        }
    }
    if let Some(input) = client.input_peer_of_kind(kind, bare_id) {
        return Ok(input);
    }
    if !client.stored().is_bot {
        client.refresh_dialog_peers(100).await?;
        if let Some(input) = client.input_peer(id) {
            return Ok(input);
        }
    }
    Err(ClientError::UnknownPeer(id))
}

/// Resolve a numeric peer ID, username, or existing `InputPeer`.
/// A numeric cache miss tries the matching Telegram lookup: positive IDs are
/// users, negative IDs are basic groups, and signed `-100...` IDs are channels.
/// User sessions can fall back to one dialog page; bots skip that fallback.
pub async fn resolve_peer(
    client: Arc<Client>,
    peer: impl Into<PeerRef>,
) -> Result<types::InputPeer, ClientError> {
    match peer.into() {
        PeerRef::SelfPeer => Ok(types::InputPeer::InputPeerSelf(
            types::ctor::InputPeerSelf {},
        )),
        PeerRef::Input(input) => Ok(input),
        PeerRef::Username(username) => resolve_username(client, &username)
            .await?
            .ok_or(ClientError::UnexpectedResponse),
        PeerRef::Id(id) => resolve_numeric_peer(client, id).await,
    }
}

/// Fetch the first page of chats in common with a user, up to 100 entries.
/// Requires a user session; use [`get_common_chats_page`] for raw pagination metadata.
pub async fn get_common_chats(
    client: Arc<Client>,
    user: types::InputUser,
) -> Result<Vec<types::Chat>, ClientError> {
    let page = get_common_chats_page(client, user, 0, 100).await?;
    Ok(match page {
        types::MessagesChats::MessagesChats(value) => value.chats,
        types::MessagesChats::MessagesChatsSlice(value) => value.chats,
    })
}

/// Fetch one page of shared chats, preserving Telegram's response and any reported total.
/// Use `max_id = 0` for the first page, or Telegram's bare chat ID as the upper
/// bound (not a signed peer ID). `limit` must be in `1..=100`. Requires a user session.
pub async fn get_common_chats_page(
    client: Arc<Client>,
    user: types::InputUser,
    max_id: i64,
    limit: i32,
) -> Result<types::MessagesChats, ClientError> {
    let request = common_chats_request(client.stored().is_bot, user, max_id, limit)?;
    let page = client
        .invoke_with_retry(
            &request,
            Duration::from_secs(20),
            crate::RetryPolicy::RetrySafe,
        )
        .await?;
    let chats = match &page {
        types::MessagesChats::MessagesChats(value) => &value.chats,
        types::MessagesChats::MessagesChatsSlice(value) => &value.chats,
    };
    client.cache_chats(chats);
    Ok(page)
}

fn common_chats_request(
    is_bot: bool,
    user: types::InputUser,
    max_id: i64,
    limit: i32,
) -> Result<functions::MessagesGetCommonChats, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "shared chats require a user session",
        ));
    }
    if matches!(user, types::InputUser::InputUserEmpty(_))
        || max_id < 0
        || !(1..=100).contains(&limit)
    {
        return Err(ClientError::InvalidArgument(
            "shared chats require a concrete user, nonnegative max_id and page size 1..=100",
        ));
    }
    Ok(functions::MessagesGetCommonChats {
        user_id: Box::new(user),
        max_id,
        limit,
    })
}

pub async fn get_dialogs(
    client: Arc<Client>,
    limit: i32,
) -> Result<types::MessagesDialogs, ClientError> {
    get_dialogs_page(&client, functions::MessagesGetDialogs {
        exclude_pinned: false,
        folder_id: None,
        offset_date: 0,
        offset_id: 0,
        offset_peer: Box::new(types::InputPeer::InputPeerEmpty(types::ctor::InputPeerEmpty {})),
        limit,
        hash: 0,
    }).await
}

pub(crate) async fn get_dialogs_page(client: &Client, request: functions::MessagesGetDialogs) -> Result<types::MessagesDialogs, ClientError> {
    let response: types::MessagesDialogs = client.invoke(&request, Duration::from_secs(20)).await?;
    match &response {
        types::MessagesDialogs::MessagesDialogs(value) => {
            client.cache_chats(&value.chats);
            client.cache_users(&value.users);
        }
        types::MessagesDialogs::MessagesDialogsSlice(value) => {
            client.cache_chats(&value.chats);
            client.cache_users(&value.users);
        }
        types::MessagesDialogs::MessagesDialogsNotModified(_) => {}
    }
    Ok(response)
}

pub async fn import_contacts(
    client: Arc<Client>,
    contacts: Vec<types::InputContact>,
) -> Result<types::ContactsImportedContacts, ClientError> {
    client
        .invoke(
            &functions::ContactsImportContacts { contacts },
            Duration::from_secs(30),
        )
        .await
}

pub fn input_phone_contact(
    client_id: i64,
    phone: impl Into<String>,
    first_name: impl Into<String>,
    last_name: impl Into<String>,
) -> types::InputContact {
    types::InputContact::InputPhoneContact(types::ctor::InputPhoneContact {
        client_id,
        phone: phone.into(),
        first_name: first_name.into(),
        last_name: last_name.into(),
        note: None,
    })
}

pub async fn delete_contacts_by_phones(
    client: Arc<Client>,
    phones: Vec<String>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::ContactsDeleteByPhones { phones },
            Duration::from_secs(20),
        )
        .await
}

pub async fn block_peer_with_stories(
    client: Arc<Client>,
    peer: types::InputPeer,
    my_stories_from: bool,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::ContactsBlock {
                my_stories_from,
                id: Box::new(peer),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn unblock_peer_with_stories(
    client: Arc<Client>,
    peer: types::InputPeer,
    my_stories_from: bool,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::ContactsUnblock {
                my_stories_from,
                id: Box::new(peer),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_blocked(
    client: Arc<Client>,
    my_stories_from: bool,
    offset: i32,
    limit: i32,
) -> Result<types::ContactsBlocked, ClientError> {
    let blocked: types::ContactsBlocked = client
        .invoke(
            &functions::ContactsGetBlocked {
                my_stories_from,
                offset,
                limit,
            },
            Duration::from_secs(20),
        )
        .await?;
    cache_blocked_peers(&client, &blocked);
    Ok(blocked)
}

fn cache_blocked_peers(client: &Client, blocked: &types::ContactsBlocked) {
    match blocked {
        types::ContactsBlocked::ContactsBlocked(value) => {
            client.cache_users(&value.users);
            client.cache_chats(&value.chats);
        }
        types::ContactsBlocked::ContactsBlockedSlice(value) => {
            client.cache_users(&value.users);
            client.cache_chats(&value.chats);
        }
    }
}

/// Select the account's main blocklist or the list of peers hidden from stories.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Blocklist {
    #[default]
    Main,
    Stories,
}

/// Browse a user session's blocked peers without modifying either blocklist.
/// Pages retain raw block records, timestamps, and related chats and users.
pub struct BlocklistPager {
    client: Arc<Client>,
    list: Blocklist,
    page_size: i32,
    cursor: BlocklistCursor,
}

struct BlocklistCursor {
    offset: Result<Option<i32>, ()>,
    remaining: Option<usize>,
}

impl BlocklistCursor {
    fn request(
        &self,
        list: Blocklist,
        page_size: i32,
    ) -> Result<Option<functions::ContactsGetBlocked>, ClientError> {
        if self.remaining == Some(0) {
            return Ok(None);
        }
        let offset = self.offset.map_err(|()| ClientError::UnexpectedResponse)?;
        Ok(offset.map(|offset| functions::ContactsGetBlocked {
            my_stories_from: list == Blocklist::Stories,
            offset,
            limit: self
                .remaining
                .map_or(page_size, |left| left.min(page_size as usize) as i32),
        }))
    }

    fn advance(
        &mut self,
        request: &functions::ContactsGetBlocked,
        received: usize,
    ) -> Result<bool, ClientError> {
        if received > request.limit as usize {
            self.offset = Err(());
            return Err(ClientError::UnexpectedResponse);
        }
        if received == 0 {
            self.offset = Ok(None);
            return Ok(false);
        }
        if let Some(left) = &mut self.remaining {
            *left -= received;
        }
        self.offset = request
            .offset
            .checked_add(received as i32)
            .map(Some)
            .ok_or(());
        Ok(true)
    }
}

impl BlocklistPager {
    /// Start at a nonnegative item offset without making a request. `page_size`
    /// is in `1..=100`. `max_items` caps the number of blocked records returned.
    pub fn new(
        client: Arc<Client>,
        list: Blocklist,
        offset: i32,
        page_size: i32,
        max_items: Option<usize>,
    ) -> Result<Self, ClientError> {
        if client.stored().is_bot || offset < 0 || !(1..=100).contains(&page_size) {
            return Err(ClientError::InvalidArgument(
                "blocklist paging requires a user session, nonnegative offset, and page size in 1..=100",
            ));
        }
        Ok(Self {
            client,
            list,
            page_size,
            cursor: BlocklistCursor {
                offset: Ok(Some(offset)),
                remaining: max_items,
            },
        })
    }

    /// Fetch one raw nonempty page. A short page or an inaccurate server count
    /// does not end the scan. Changes to the list between requests may shift
    /// the offsets. An unrepresentable next offset errors on the following call.
    pub async fn next_page(&mut self) -> Result<Option<types::ContactsBlocked>, ClientError> {
        let Some(request) = self.cursor.request(self.list, self.page_size)? else {
            return Ok(None);
        };
        let blocked = self
            .client
            .invoke_with_retry(
                &request,
                Duration::from_secs(20),
                crate::RetryPolicy::RetrySafe,
            )
            .await?;
        let received = match &blocked {
            types::ContactsBlocked::ContactsBlocked(value) => value.blocked.len(),
            types::ContactsBlocked::ContactsBlockedSlice(value) => value.blocked.len(),
        };
        let emit = self.cursor.advance(&request, received)?;
        cache_blocked_peers(&self.client, &blocked);
        Ok(emit.then_some(blocked))
    }
}

pub async fn add_existing_contact(
    client: Arc<Client>,
    user: types::InputUser,
    first_name: impl Into<String>,
    last_name: impl Into<String>,
    phone: impl Into<String>,
    add_phone_privacy_exception: bool,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::ContactsAddContact {
                add_phone_privacy_exception,
                id: Box::new(user),
                first_name: first_name.into(),
                last_name: last_name.into(),
                phone: phone.into(),
                note: None,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn accept_contact(
    client: Arc<Client>,
    user: types::InputUser,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::ContactsAcceptContact { id: Box::new(user) },
            Duration::from_secs(20),
        )
        .await
}

pub async fn toggle_top_peers(client: Arc<Client>, enabled: bool) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::ContactsToggleTopPeers { enabled },
            Duration::from_secs(20),
        )
        .await
}

/// Frequently-used-chat category for [`get_top_chats_page`]. Each variant
/// maps to the exact flag combination Telegram expects; `ForwardChats`
/// enables both forward categories as PyroBlack does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TopChatCategory {
    Users,
    Bots,
    InlineBots,
    Calls,
    ForwardChats,
    Groups,
    Channels,
    WebAppBots,
    GuestBots,
}

fn top_peers_request(
    is_bot: bool,
    category: TopChatCategory,
    offset: i32,
    limit: i32,
    hash: i64,
) -> Result<functions::ContactsGetTopPeers, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "listing top chats requires a user session",
        ));
    }
    if offset < 0 || limit <= 0 {
        return Err(ClientError::InvalidArgument(
            "top chats require a nonnegative offset and positive limit",
        ));
    }
    use TopChatCategory as Category;
    Ok(functions::ContactsGetTopPeers {
        correspondents: category == Category::Users,
        bots_pm: category == Category::Bots,
        bots_inline: category == Category::InlineBots,
        phone_calls: category == Category::Calls,
        forward_users: category == Category::ForwardChats,
        forward_chats: category == Category::ForwardChats,
        groups: category == Category::Groups,
        channels: category == Category::Channels,
        bots_app: category == Category::WebAppBots,
        bots_guestchat: category == Category::GuestBots,
        offset,
        limit,
        hash,
    })
}

/// Fetch one raw page of frequently used chats in one category from a user
/// session. Pass 0 as the hash for an uncached fetch or reuse the server's
/// hash; `ContactsTopPeersNotModified` means the caller's cache is current,
/// and `ContactsTopPeersDisabled` means the feature is off for the account
/// (see [`toggle_top_peers`]). Ratings reset over time, so offsets can
/// repeat or omit entries. Related users and chats are cached.
pub async fn get_top_chats_page(
    client: Arc<Client>,
    category: TopChatCategory,
    offset: i32,
    limit: i32,
    hash: i64,
) -> Result<types::ContactsTopPeers, ClientError> {
    let request = top_peers_request(client.stored().is_bot, category, offset, limit, hash)?;
    let response: types::ContactsTopPeers = client
        .invoke_with_retry(
            &request,
            Duration::from_secs(20),
            crate::RetryPolicy::RetrySafe,
        )
        .await?;
    if let types::ContactsTopPeers::ContactsTopPeers(value) = &response {
        client.cache_chats(&value.chats);
        client.cache_users(&value.users);
    }
    Ok(response)
}

fn nearby_chats_request(
    is_bot: bool,
    latitude: f64,
    longitude: f64,
) -> Result<functions::ContactsGetLocated, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "listing nearby chats requires a user session",
        ));
    }
    if !latitude.is_finite()
        || !longitude.is_finite()
        || !(-90.0..=90.0).contains(&latitude)
        || !(-180.0..=180.0).contains(&longitude)
    {
        return Err(ClientError::InvalidArgument(
            "nearby chats require finite coordinates in range",
        ));
    }
    Ok(functions::ContactsGetLocated {
        background: false,
        geo_point: Box::new(
            types::ctor::InputGeoPoint {
                lat: latitude,
                long: longitude,
                accuracy_radius: None,
            }
            .into(),
        ),
        self_expires: None,
    })
}

/// List users and location-based supergroups near the given coordinates
/// from a user session. Telegram has disabled this feature server-side and
/// currently returns an empty result; the raw updates are preserved so
/// callers can inspect `updatePeerLocated` distances if it returns.
/// `self_expires` is never set, so this lookup does not broadcast the
/// account's own location.
pub async fn get_nearby_chats(
    client: Arc<Client>,
    latitude: f64,
    longitude: f64,
) -> Result<types::Updates, ClientError> {
    let request = nearby_chats_request(client.stored().is_bot, latitude, longitude)?;
    client
        .invoke_with_retry(
            &request,
            Duration::from_secs(20),
            crate::RetryPolicy::RetrySafe,
        )
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mtproto::session::SessionError;
    use crate::tl::{TlRead, TlWrite};

    #[test]
    fn top_chats_and_nearby_requests_validate_sessions_and_wire_values() {
        use crate::tl::{TlRead, TlWrite};
        use TopChatCategory as Category;

        let users = top_peers_request(false, Category::Users, 0, 30, 0).unwrap();
        assert!(users.correspondents);
        assert!(!users.bots_pm && !users.groups && !users.channels);
        let forwards = top_peers_request(false, Category::ForwardChats, 0, 30, 0).unwrap();
        assert!(forwards.forward_users && forwards.forward_chats);
        assert!(!forwards.correspondents);
        let guests = top_peers_request(false, Category::GuestBots, 5, 10, 42).unwrap();
        assert!(guests.bots_guestchat && !guests.bots_app);
        assert_eq!((guests.offset, guests.limit, guests.hash), (5, 10, 42));
        let bytes = guests.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ContactsGetTopPeers::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert!(decoded.bots_guestchat);
        assert!(!decoded.correspondents);
        assert_eq!(decoded.hash, 42);

        assert!(top_peers_request(true, Category::Users, 0, 30, 0).is_err());
        assert!(top_peers_request(false, Category::Users, -1, 30, 0).is_err());
        assert!(top_peers_request(false, Category::Users, 0, 0, 0).is_err());

        let nearby = nearby_chats_request(false, 52.5, 13.4).unwrap();
        assert!(!nearby.background);
        assert!(nearby.self_expires.is_none());
        let bytes = nearby.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ContactsGetLocated::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        let types::InputGeoPoint::InputGeoPoint(point) = *decoded.geo_point else {
            panic!("expected concrete geo point");
        };
        assert_eq!(point.lat, 52.5);
        assert_eq!(point.long, 13.4);
        assert!(nearby_chats_request(true, 52.5, 13.4).is_err());
        assert!(nearby_chats_request(false, f64::NAN, 13.4).is_err());
        assert!(nearby_chats_request(false, 91.0, 13.4).is_err());
        assert!(nearby_chats_request(false, 52.5, -181.0).is_err());
    }

    #[test]
    fn contact_search_wire_preserves_query_filters_and_limit() {
        use crate::tl::{TlRead, TlWrite};
        let options = ContactSearchOptions {
            broadcasts: true,
            bots: false,
        };
        let request = contact_search_request(false, " @Example ".into(), 100, options).unwrap();
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ContactsSearch::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert!(decoded.broadcasts && !decoded.bots);
        assert_eq!(decoded.q, " @Example ");
        assert_eq!(decoded.limit, 100);
        assert!(contact_search_request(true, "user".into(), 10, options).is_err());
        assert!(contact_search_request(false, " ".into(), 10, options).is_err());
        assert!(contact_search_request(false, "user".into(), 101, options).is_err());
    }

    #[test]
    fn private_contact_note_wire_distinguishes_styled_content_and_clear() {
        use crate::tl::{TlRead, TlWrite};
        use types::ctor;
        let user: types::InputUser = ctor::InputUserFromMessage {
            peer: Box::new(ctor::InputPeerChat { chat_id: 11 }.into()),
            msg_id: 51,
            user_id: 9_000_000_001,
        }
        .into();
        let styled: types::TextWithEntities = ctor::TextWithEntities {
            text: "Note".into(),
            entities: vec![
                ctor::MessageEntityBold {
                    offset: 0,
                    length: 4,
                }
                .into(),
            ],
        }
        .into();
        for note in [Some(styled), None] {
            let request = contact_note_request(false, user.clone(), note.clone()).unwrap();
            let bytes = request.write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::ContactsUpdateContactNote::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!(*decoded.id, user);
            match note {
                Some(expected) => assert_eq!(*decoded.note, expected),
                None => {
                    let types::TextWithEntities::TextWithEntities(cleared) = *decoded.note;
                    assert!(cleared.text.is_empty() && cleared.entities.is_empty());
                }
            }
        }
        assert!(contact_note_request(true, user, None).is_err());
        assert!(contact_note_request(false, ctor::InputUserSelf {}.into(), None).is_err());
    }

    #[test]
    fn blocklist_cursor_keeps_scope_and_advances_by_short_pages_up_to_the_cap() {
        let mut cursor = BlocklistCursor {
            offset: Ok(Some(7)),
            remaining: Some(4),
        };
        let request = cursor.request(Blocklist::Stories, 3).unwrap().unwrap();
        let bytes = crate::tl::TlWrite::write_vec(&request);
        let mut body = bytes.as_slice();
        let decoded: functions::ContactsGetBlocked =
            crate::tl::TlRead::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert!(decoded.my_stories_from);
        assert_eq!((decoded.offset, decoded.limit), (7, 3));
        assert!(cursor.advance(&request, 2).unwrap());
        let request = cursor.request(Blocklist::Stories, 3).unwrap().unwrap();
        assert_eq!((request.offset, request.limit), (9, 2));
        assert!(cursor.advance(&request, 2).unwrap());
        assert!(cursor.request(Blocklist::Stories, 3).unwrap().is_none());
    }

    #[test]
    fn blocklist_cursor_handles_empty_pages_and_invalid_continuations() {
        let mut cursor = BlocklistCursor {
            offset: Ok(Some(0)),
            remaining: None,
        };
        let request = cursor.request(Blocklist::Main, 10).unwrap().unwrap();
        assert!(!request.my_stories_from);
        assert!(!cursor.advance(&request, 0).unwrap());
        assert!(cursor.request(Blocklist::Main, 10).unwrap().is_none());
        let mut cursor = BlocklistCursor {
            offset: Ok(Some(i32::MAX)),
            remaining: None,
        };
        let request = cursor.request(Blocklist::Main, 1).unwrap().unwrap();
        assert!(cursor.advance(&request, 1).unwrap());
        assert!(matches!(
            cursor.request(Blocklist::Main, 1),
            Err(ClientError::UnexpectedResponse)
        ));
        let mut cursor = BlocklistCursor {
            offset: Ok(Some(0)),
            remaining: Some(1),
        };
        let request = cursor.request(Blocklist::Main, 10).unwrap().unwrap();
        assert!(matches!(
            cursor.advance(&request, 2),
            Err(ClientError::UnexpectedResponse)
        ));
    }

    #[test]
    fn common_chat_lookup_preserves_the_user_and_64_bit_bound() {
        use types::ctor;
        let user: types::InputUser = ctor::InputUser {
            user_id: 41,
            access_hash: -130,
        }
        .into();
        for (max_id, limit) in [(0, 100), (5_000_000_000, 1)] {
            let request = common_chats_request(false, user.clone(), max_id, limit).unwrap();
            let mut body = Vec::new();
            request.write_body(&mut body);
            let decoded =
                functions::MessagesGetCommonChats::read_body(&mut body.as_slice()).unwrap();
            assert_eq!(*decoded.user_id, user);
            assert_eq!(decoded.max_id, max_id);
            assert_eq!(decoded.limit, limit);
        }
        assert!(common_chats_request(true, user.clone(), 0, 100).is_err());
        assert!(common_chats_request(false, user.clone(), -1, 100).is_err());
        assert!(common_chats_request(false, user.clone(), 0, 0).is_err());
        assert!(common_chats_request(false, user, 0, 101).is_err());
        assert!(common_chats_request(false, ctor::InputUserEmpty {}.into(), 0, 100).is_err());
    }

    #[test]
    fn numeric_lookup_selects_the_protocol_peer_kind() {
        assert_eq!(numeric_peer_target(0), None);
        assert_eq!(numeric_peer_target(42), Some((PeerKind::User, 42)));
        assert_eq!(numeric_peer_target(-42), Some((PeerKind::Group, 42)));
        assert_eq!(
            numeric_peer_target(crate::signed_channel_id(42)),
            Some((PeerKind::Channel, 42))
        );
        // The marker itself has no nonzero channel ID; preserve basic-group interpretation.
        assert_eq!(
            numeric_peer_target(-1_000_000_000_000),
            Some((PeerKind::Group, 1_000_000_000_000))
        );
        assert_eq!(
            numeric_peer_target(i64::MIN),
            Some((PeerKind::Channel, i64::MAX - 999_999_999_999))
        );
    }

    #[test]
    fn only_explicit_invalid_ids_allow_the_dialog_fallback() {
        let rpc = |code, message: &str| {
            ClientError::Session(SessionError::Rpc {
                code,
                message: message.into(),
            })
        };
        for (kind, error) in [
            (PeerKind::User, "USER_ID_INVALID"),
            (PeerKind::Group, "CHAT_ID_INVALID"),
            (PeerKind::Channel, "CHANNEL_INVALID"),
        ] {
            assert!(numeric_peer_lookup_miss(&rpc(400, error), kind));
            assert!(numeric_peer_lookup_miss(&rpc(400, "PEER_ID_INVALID"), kind));
            assert!(!numeric_peer_lookup_miss(&rpc(420, "FLOOD_WAIT_5"), kind));
            assert!(!numeric_peer_lookup_miss(&rpc(400, "CHANNEL_PRIVATE"), kind));
            assert!(!numeric_peer_lookup_miss(
                &ClientError::Session(SessionError::Timeout),
                kind
            ));
        }
        assert!(!numeric_peer_lookup_miss(
            &rpc(400, "CHANNEL_INVALID"),
            PeerKind::User
        ));
    }
    #[test]
    fn phone_lookup_accepts_only_explicit_international_digits() {
        assert_eq!(phone_lookup_number(" +12025550123 ").unwrap(), "12025550123");
        assert_eq!(phone_lookup_number("12025550123").unwrap(), "12025550123");
        for invalid in ["", "+", "0123", "++123", "+1 (202) 555-0123", "1234567890123456", "\u{ff11}\u{ff12}"] {
            assert!(phone_lookup_number(invalid).is_err());
        }
    }

    fn phone_user(id: i64, hash: i64, extra_flags: u32) -> types::User {
        let mut body = Vec::new();
        (1 | extra_flags).write_body(&mut body); // access_hash and user flags
        0u32.write_body(&mut body); // flags2
        id.write_body(&mut body);
        hash.write_body(&mut body);
        types::User::User(types::ctor::User::read_body(&mut body.as_slice()).unwrap())
    }

    #[test]
    fn phone_lookup_uses_only_the_matching_usable_user() {
        let users = [phone_user(41, 99, 0), phone_user(42, 88, 1 << 20), phone_user(42, 0, 0), phone_user(42, 77, 1 << 13)];
        assert_eq!(phone_lookup_input(42, &users), None);
        assert!(matches!(phone_lookup_input(42, &[phone_user(42, -55, 0)]), Some(types::InputPeer::InputPeerUser(peer)) if peer.user_id == 42 && peer.access_hash == -55));
        assert!(matches!(phone_lookup_input(42, &[phone_user(42, 0, 1 << 10)]), Some(types::InputPeer::InputPeerSelf(_))));
    }
}
