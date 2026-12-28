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

use crate::{Client, ClientError};
use crate::tl::generated::{functions, types};
use std::sync::Arc;
use std::time::Duration;

pub async fn get_dialog_filters(
    client: Arc<Client>,
) -> Result<types::MessagesDialogFilters, ClientError> {
    client
        .invoke(
            &functions::MessagesGetDialogFilters {},
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_suggested_dialog_filters(
    client: Arc<Client>,
) -> Result<Vec<types::DialogFilterSuggested>, ClientError> {
    client
        .invoke(
            &functions::MessagesGetSuggestedDialogFilters {},
            Duration::from_secs(20),
        )
        .await
}

pub async fn update_dialog_filter(
    client: Arc<Client>,
    id: i32,
    filter: Option<types::DialogFilter>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::MessagesUpdateDialogFilter {
                id,
                filter: filter.map(Box::new),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn delete_dialog_filter(client: Arc<Client>, id: i32) -> Result<bool, ClientError> {
    update_dialog_filter(client, id, None).await
}

pub async fn update_dialog_filters_order(
    client: Arc<Client>,
    order: Vec<i32>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::MessagesUpdateDialogFiltersOrder { order },
            Duration::from_secs(20),
        )
        .await
}

pub async fn edit_peer_folders(
    client: Arc<Client>,
    folder_peers: Vec<types::InputFolderPeer>,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::FoldersEditPeerFolders { folder_peers },
            Duration::from_secs(20),
        )
        .await
}

pub fn input_folder_peer(peer: types::InputPeer, folder_id: i32) -> types::InputFolderPeer {
    types::InputFolderPeer::InputFolderPeer(types::ctor::InputFolderPeer {
        peer: Box::new(peer),
        folder_id,
    })
}

pub async fn move_peers_to_folder(
    client: Arc<Client>,
    peers: Vec<types::InputPeer>,
    folder_id: i32,
) -> Result<types::Updates, ClientError> {
    edit_peer_folders(
        client,
        peers
            .into_iter()
            .map(|peer| input_folder_peer(peer, folder_id))
            .collect(),
    )
    .await
}

pub async fn archive_chats(
    client: Arc<Client>,
    peers: Vec<types::InputPeer>,
) -> Result<types::Updates, ClientError> {
    move_peers_to_folder(client, peers, 1).await
}

pub async fn unarchive_chats(
    client: Arc<Client>,
    peers: Vec<types::InputPeer>,
) -> Result<types::Updates, ClientError> {
    move_peers_to_folder(client, peers, 0).await
}

pub async fn toggle_dialog_pin(
    client: Arc<Client>,
    peer: types::InputDialogPeer,
    pinned: bool,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::MessagesToggleDialogPin {
                pinned,
                peer: Box::new(peer),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn reorder_pinned_dialogs(
    client: Arc<Client>,
    folder_id: i32,
    order: Vec<types::InputDialogPeer>,
    force: bool,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::MessagesReorderPinnedDialogs {
                force,
                folder_id,
                order,
            },
            Duration::from_secs(20),
        )
        .await
}

/// Fetch a user account's pinned dialogs, caching returned users and chats.
pub async fn get_pinned_dialogs(
    client: Arc<Client>,
    folder_id: i32,
) -> Result<types::MessagesPeerDialogs, ClientError> {
    let response = client
        .invoke(
            &functions::MessagesGetPinnedDialogs { folder_id },
            Duration::from_secs(20),
        )
        .await?;
    super::dialogs::cache_peer_dialogs(&client, &response);
    Ok(response)
}

/// Full definition of a chat folder for [`create_folder`] and
/// [`update_folder`]. Category flags (`contacts`, `non_contacts`, `groups`,
/// `broadcasts`, `bots`) select which chat kinds appear in addition to the
/// explicit peer lists; exclusion flags hide matching chats again.
#[derive(Clone, Debug, PartialEq)]
pub struct FolderDefinition {
    pub title: types::TextWithEntities,
    /// When false, custom emoji in the title are not animated.
    pub animate_custom_emoji: bool,
    pub icon: Option<String>,
    /// Raw folder color index. Telegram validates the range and requires
    /// folder tags plus Premium for non-default colors.
    pub color: Option<i32>,
    pub pinned_peers: Vec<types::InputPeer>,
    pub include_peers: Vec<types::InputPeer>,
    pub exclude_peers: Vec<types::InputPeer>,
    pub contacts: bool,
    pub non_contacts: bool,
    pub groups: bool,
    pub broadcasts: bool,
    pub bots: bool,
    pub exclude_muted: bool,
    pub exclude_read: bool,
    pub exclude_archived: bool,
}

impl FolderDefinition {
    /// A folder with a plain unstyled title and every category disabled.
    pub fn new(title: impl Into<String>) -> Self {
        Self::with_styled_title(
            types::ctor::TextWithEntities {
                text: title.into(),
                entities: vec![],
            }
            .into(),
        )
    }

    /// A folder with a pre-styled title and every category disabled.
    pub fn with_styled_title(title: types::TextWithEntities) -> Self {
        Self {
            title,
            animate_custom_emoji: true,
            icon: None,
            color: None,
            pinned_peers: vec![],
            include_peers: vec![],
            exclude_peers: vec![],
            contacts: false,
            non_contacts: false,
            groups: false,
            broadcasts: false,
            bots: false,
            exclude_muted: false,
            exclude_read: false,
            exclude_archived: false,
        }
    }
}

fn validate_folder_peer_lists(definition: &FolderDefinition) -> Result<(), ClientError> {
    let peers = definition
        .pinned_peers
        .iter()
        .chain(&definition.include_peers)
        .chain(&definition.exclude_peers);
    for peer in peers {
        if matches!(peer, types::InputPeer::InputPeerEmpty(_)) {
            return Err(ClientError::InvalidArgument(
                "folder peer lists require concrete peers",
            ));
        }
    }
    Ok(())
}

fn folder_filter(
    id: i32,
    definition: &FolderDefinition,
) -> Result<types::DialogFilter, ClientError> {
    if !(2..=255).contains(&id) {
        return Err(ClientError::InvalidArgument(
            "custom folder IDs must be between 2 and 255",
        ));
    }
    let types::TextWithEntities::TextWithEntities(title) = &definition.title;
    if title.text.is_empty() || title.text.contains(['\n', '\r']) {
        return Err(ClientError::InvalidArgument(
            "folder titles must be nonempty and cannot contain line feeds",
        ));
    }
    validate_folder_peer_lists(definition)?;
    Ok(types::ctor::DialogFilter {
        contacts: definition.contacts,
        non_contacts: definition.non_contacts,
        groups: definition.groups,
        broadcasts: definition.broadcasts,
        bots: definition.bots,
        exclude_muted: definition.exclude_muted,
        exclude_read: definition.exclude_read,
        exclude_archived: definition.exclude_archived,
        title_noanimate: !definition.animate_custom_emoji,
        id,
        title: Box::new(definition.title.clone()),
        emoticon: definition.icon.clone(),
        color: definition.color,
        pinned_peers: definition.pinned_peers.clone(),
        include_peers: definition.include_peers.clone(),
        exclude_peers: definition.exclude_peers.clone(),
    }
    .into())
}

fn update_folder_request(
    folder_id: i32,
    definition: &FolderDefinition,
) -> Result<functions::MessagesUpdateDialogFilter, ClientError> {
    let filter = folder_filter(folder_id, definition)?;
    Ok(functions::MessagesUpdateDialogFilter {
        id: folder_id,
        filter: Some(Box::new(filter)),
    })
}

fn custom_folder_id(filter: &types::DialogFilter) -> Option<i32> {
    match filter {
        types::DialogFilter::DialogFilter(value) => Some(value.id),
        types::DialogFilter::DialogFilterChatlist(value) => Some(value.id),
        types::DialogFilter::DialogFilterDefault(_) => None,
    }
}

fn allocate_folder_id(filters: &types::MessagesDialogFilters) -> Result<i32, ClientError> {
    let types::MessagesDialogFilters::MessagesDialogFilters(value) = filters;
    let used: std::collections::HashSet<i32> =
        value.filters.iter().filter_map(custom_folder_id).collect();
    (2..=255)
        .find(|id| !used.contains(id))
        .ok_or(ClientError::InvalidArgument(
            "all custom folder IDs are in use",
        ))
}

fn validate_folder_session(is_bot: bool) -> Result<(), ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "folder management requires a user session",
        ));
    }
    Ok(())
}

/// Create a new chat folder from a user session and return its allocated ID.
/// Auragram fetches the existing folders, picks the first free ID from
/// Telegram's 2-255 custom range, and writes the full definition in one
/// non-retried request. Telegram enforces per-folder peer count limits and
/// Premium requirements for some icons and colors.
pub async fn create_folder(
    client: Arc<Client>,
    definition: FolderDefinition,
) -> Result<i32, ClientError> {
    validate_folder_session(client.stored().is_bot)?;
    let filters: types::MessagesDialogFilters = client
        .invoke_with_retry(
            &functions::MessagesGetDialogFilters {},
            Duration::from_secs(20),
            crate::RetryPolicy::RetrySafe,
        )
        .await?;
    let folder_id = allocate_folder_id(&filters)?;
    let request = update_folder_request(folder_id, &definition)?;
    let _: bool = client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await?;
    Ok(folder_id)
}

/// Replace the full definition of an existing custom folder. This is not a
/// partial update: fields not set in the definition revert to their
/// defaults, matching PyroBlack's replace semantics. Returns Telegram's
/// boolean result; the mutation is not retried.
pub async fn update_folder(
    client: Arc<Client>,
    folder_id: i32,
    definition: FolderDefinition,
) -> Result<bool, ClientError> {
    validate_folder_session(client.stored().is_bot)?;
    let request = update_folder_request(folder_id, &definition)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

fn collect_folder_peers(filter: &types::DialogFilter) -> Vec<types::InputPeer> {
    match filter {
        types::DialogFilter::DialogFilter(value) => value
            .pinned_peers
            .iter()
            .chain(&value.include_peers)
            .chain(&value.exclude_peers)
            .cloned()
            .collect(),
        types::DialogFilter::DialogFilterChatlist(value) => value
            .pinned_peers
            .iter()
            .chain(&value.include_peers)
            .cloned()
            .collect(),
        types::DialogFilter::DialogFilterDefault(_) => vec![],
    }
}

/// List the account's custom folders from a user session, optionally limited
/// to the given IDs. Telegram's default "all chats" entry is omitted. Every
/// peer referenced by the returned folders is resolved through
/// `messages.getPeerDialogs` in chunks of 100, which warms the peer cache;
/// resolution errors propagate rather than returning partial folders.
pub async fn get_folders(
    client: Arc<Client>,
    folder_ids: Option<&[i32]>,
) -> Result<Vec<types::DialogFilter>, ClientError> {
    validate_folder_session(client.stored().is_bot)?;
    let filters: types::MessagesDialogFilters = client
        .invoke_with_retry(
            &functions::MessagesGetDialogFilters {},
            Duration::from_secs(20),
            crate::RetryPolicy::RetrySafe,
        )
        .await?;
    let types::MessagesDialogFilters::MessagesDialogFilters(value) = filters;
    let retained: Vec<types::DialogFilter> = value
        .filters
        .into_iter()
        .filter(|filter| {
            custom_folder_id(filter)
                .is_some_and(|id| folder_ids.is_none_or(|ids| ids.contains(&id)))
        })
        .collect();
    let mut seen = std::collections::HashSet::new();
    let mut peers = Vec::new();
    for filter in &retained {
        for peer in collect_folder_peers(filter) {
            let key = crate::tl::TlWrite::write_vec(&peer);
            if seen.insert(key) {
                peers.push(peer);
            }
        }
    }
    for chunk in peers.chunks(100) {
        let dialog_peers = chunk
            .iter()
            .map(|peer| {
                types::InputDialogPeer::InputDialogPeer(types::ctor::InputDialogPeer {
                    peer: Box::new(peer.clone()),
                })
            })
            .collect();
        super::dialogs::get_peer_dialogs(client.clone(), dialog_peers).await?;
    }
    Ok(retained)
}

/// Delete a custom folder by ID. Chats inside it return to the main list;
/// they are not archived or removed. The mutation is not retried.
pub async fn delete_folder(client: Arc<Client>, folder_id: i32) -> Result<bool, ClientError> {
    validate_folder_session(client.stored().is_bot)?;
    if !(2..=255).contains(&folder_id) {
        return Err(ClientError::InvalidArgument(
            "custom folder IDs must be between 2 and 255",
        ));
    }
    client
        .invoke_with_retry(
            &functions::MessagesUpdateDialogFilter {
                id: folder_id,
                filter: None,
            },
            Duration::from_secs(20),
            crate::RetryPolicy::Never,
        )
        .await
}

/// Replace the display order of the account's custom folders. The list must
/// contain every custom folder ID exactly as Telegram expects; omitted IDs
/// are server errors. IDs are validated to the custom range locally.
pub async fn reorder_folders(client: Arc<Client>, order: Vec<i32>) -> Result<bool, ClientError> {
    validate_folder_session(client.stored().is_bot)?;
    if order.iter().any(|id| !(2..=255).contains(id)) {
        return Err(ClientError::InvalidArgument(
            "folder order can only contain custom folder IDs from 2 to 255",
        ));
    }
    client
        .invoke_with_retry(
            &functions::MessagesUpdateDialogFiltersOrder { order },
            Duration::from_secs(20),
            crate::RetryPolicy::Never,
        )
        .await
}

/// Enable or disable colored folder tags account-wide from a user session.
/// Telegram requires Premium for this preference.
pub async fn toggle_folder_tags(client: Arc<Client>, enabled: bool) -> Result<bool, ClientError> {
    validate_folder_session(client.stored().is_bot)?;
    client
        .invoke_with_retry(
            &functions::MessagesToggleDialogFilterTags { enabled },
            Duration::from_secs(20),
            crate::RetryPolicy::Never,
        )
        .await
}


fn input_chatlist_folder(folder_id: i32) -> Result<types::InputChatlist, ClientError> {
    if !(2..=255).contains(&folder_id) {
        return Err(ClientError::InvalidArgument(
            "custom folder IDs must be between 2 and 255",
        ));
    }
    Ok(types::ctor::InputChatlistDialogFilter {
        filter_id: folder_id,
    }
    .into())
}

fn validate_invite_link_title(title: &str) -> Result<(), ClientError> {
    if title.chars().count() > 32 {
        return Err(ClientError::InvalidArgument(
            "folder invite link names are limited to 32 characters",
        ));
    }
    Ok(())
}

fn validate_invite_slug(slug: &str) -> Result<(), ClientError> {
    if slug.is_empty() {
        return Err(ClientError::InvalidArgument(
            "folder invite operations require a nonempty invite slug",
        ));
    }
    Ok(())
}

fn validate_link_peers(peers: &[types::InputPeer]) -> Result<(), ClientError> {
    if peers
        .iter()
        .any(|peer| matches!(peer, types::InputPeer::InputPeerEmpty(_)))
    {
        return Err(ClientError::InvalidArgument(
            "folder invite links require concrete chat peers",
        ));
    }
    Ok(())
}

fn export_folder_invite_request(
    folder_id: i32,
    peers: Vec<types::InputPeer>,
    title: &str,
) -> Result<functions::ChatlistsExportChatlistInvite, ClientError> {
    validate_invite_link_title(title)?;
    validate_link_peers(&peers)?;
    Ok(functions::ChatlistsExportChatlistInvite {
        chatlist: Box::new(input_chatlist_folder(folder_id)?),
        title: title.to_string(),
        peers,
    })
}

/// Create an invite link sharing part of a chat folder, from a user session.
/// `name` is limited to 32 characters and `peers` must be chats the folder
/// already includes or pins. Telegram rejects links for folders with
/// exclusion or category flags. The raw result preserves the updated folder
/// filter along with the invite. The mutation is not retried.
pub async fn create_folder_invite_link(
    client: Arc<Client>,
    folder_id: i32,
    peers: Vec<types::InputPeer>,
    name: &str,
) -> Result<types::ChatlistsExportedChatlistInvite, ClientError> {
    validate_folder_session(client.stored().is_bot)?;
    let request = export_folder_invite_request(folder_id, peers, name)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

fn edit_folder_invite_request(
    folder_id: i32,
    slug: &str,
    title: Option<&str>,
    peers: Option<Vec<types::InputPeer>>,
) -> Result<functions::ChatlistsEditExportedInvite, ClientError> {
    validate_invite_slug(slug)?;
    if let Some(title) = title {
        validate_invite_link_title(title)?;
    }
    if let Some(peers) = &peers {
        validate_link_peers(peers)?;
    }
    Ok(functions::ChatlistsEditExportedInvite {
        chatlist: Box::new(input_chatlist_folder(folder_id)?),
        slug: slug.to_string(),
        title: title.map(str::to_string),
        peers,
    })
}

/// Edit a folder invite link's name, member chats, or both. Omitted fields
/// stay unchanged. Returns the updated raw invite; the mutation is not
/// retried.
pub async fn edit_folder_invite_link(
    client: Arc<Client>,
    folder_id: i32,
    slug: &str,
    name: Option<&str>,
    peers: Option<Vec<types::InputPeer>>,
) -> Result<types::ExportedChatlistInvite, ClientError> {
    validate_folder_session(client.stored().is_bot)?;
    let request = edit_folder_invite_request(folder_id, slug, name, peers)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

fn delete_folder_invite_request(
    folder_id: i32,
    slug: &str,
) -> Result<functions::ChatlistsDeleteExportedInvite, ClientError> {
    validate_invite_slug(slug)?;
    Ok(functions::ChatlistsDeleteExportedInvite {
        chatlist: Box::new(input_chatlist_folder(folder_id)?),
        slug: slug.to_string(),
    })
}

/// Delete one of the account's folder invite links. Joined members keep the
/// chats they already added. The mutation is not retried.
pub async fn delete_folder_invite_link(
    client: Arc<Client>,
    folder_id: i32,
    slug: &str,
) -> Result<bool, ClientError> {
    validate_folder_session(client.stored().is_bot)?;
    let request = delete_folder_invite_request(folder_id, slug)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

/// List the invite links the account created for one folder. Related users
/// and chats are cached; the read does not change any link.
pub async fn get_folder_invite_links(
    client: Arc<Client>,
    folder_id: i32,
) -> Result<types::ChatlistsExportedInvites, ClientError> {
    validate_folder_session(client.stored().is_bot)?;
    let chatlist = input_chatlist_folder(folder_id)?;
    let response: types::ChatlistsExportedInvites = client
        .invoke_with_retry(
            &functions::ChatlistsGetExportedInvites {
                chatlist: Box::new(chatlist),
            },
            Duration::from_secs(20),
            crate::RetryPolicy::RetrySafe,
        )
        .await?;
    let types::ChatlistsExportedInvites::ChatlistsExportedInvites(value) = &response;
    client.cache_chats(&value.chats);
    client.cache_users(&value.users);
    Ok(response)
}

/// Export a link sharing every pinned and included chat of a folder, using
/// the folder's plain title text. Returns `None` when the folder does not
/// exist. Unlike PyroBlack's historical implementation, peer collection
/// deduplicates and does not repeat the included list. The mutation is not
/// retried.
pub async fn export_folder_link(
    client: Arc<Client>,
    folder_id: i32,
) -> Result<Option<String>, ClientError> {
    validate_folder_session(client.stored().is_bot)?;
    let folders = get_folders(client.clone(), Some(&[folder_id])).await?;
    let Some(types::DialogFilter::DialogFilter(folder)) = folders.into_iter().next() else {
        return Ok(None);
    };
    let types::TextWithEntities::TextWithEntities(title) = &*folder.title;
    let mut seen = std::collections::HashSet::new();
    let mut peers = Vec::new();
    for peer in folder.pinned_peers.iter().chain(&folder.include_peers) {
        let key = crate::tl::TlWrite::write_vec(peer);
        if seen.insert(key) {
            peers.push(peer.clone());
        }
    }
    let title = title.text.clone();
    let request = export_folder_invite_request(folder_id, peers, &title)?;
    let exported: types::ChatlistsExportedChatlistInvite = client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await?;
    let types::ChatlistsExportedChatlistInvite::ChatlistsExportedChatlistInvite(value) = exported;
    let types::ExportedChatlistInvite::ExportedChatlistInvite(invite) = *value.invite;
    Ok(Some(invite.url))
}

/// Return the folder peers that Telegram accepts in an invite link: the
/// pinned and included chats of a folder without exclusion or category
/// flags. An ineligible folder yields an empty list rather than an error,
/// matching PyroBlack. Returns `None` when the folder does not exist.
pub async fn get_chats_for_folder_invite_link(
    client: Arc<Client>,
    folder_id: i32,
) -> Result<Option<Vec<types::InputPeer>>, ClientError> {
    validate_folder_session(client.stored().is_bot)?;
    let folders = get_folders(client, Some(&[folder_id])).await?;
    let Some(filter) = folders.into_iter().next() else {
        return Ok(None);
    };
    let types::DialogFilter::DialogFilter(folder) = filter else {
        return Ok(Some(vec![]));
    };
    let ineligible = !folder.exclude_peers.is_empty()
        || folder.exclude_muted
        || folder.exclude_read
        || folder.exclude_archived
        || folder.contacts
        || folder.non_contacts
        || folder.bots
        || folder.groups
        || folder.broadcasts;
    if ineligible {
        return Ok(Some(vec![]));
    }
    let mut seen = std::collections::HashSet::new();
    let mut peers = Vec::new();
    for peer in folder.pinned_peers.iter().chain(&folder.include_peers) {
        let key = crate::tl::TlWrite::write_vec(peer);
        if seen.insert(key) {
            peers.push(peer.clone());
        }
    }
    Ok(Some(peers))
}

fn check_folder_invite_request(
    slug: &str,
) -> Result<functions::ChatlistsCheckChatlistInvite, ClientError> {
    validate_invite_slug(slug)?;
    Ok(functions::ChatlistsCheckChatlistInvite {
        slug: slug.to_string(),
    })
}

/// Inspect a folder invite link without joining it. Related users and chats
/// are cached, so the peers in the result can be resolved locally. Pass the
/// bare slug, not a full URL.
pub async fn check_folder_invite(
    client: Arc<Client>,
    slug: &str,
) -> Result<types::ChatlistsChatlistInvite, ClientError> {
    validate_folder_session(client.stored().is_bot)?;
    let request = check_folder_invite_request(slug)?;
    let response: types::ChatlistsChatlistInvite = client
        .invoke_with_retry(
            &request,
            Duration::from_secs(20),
            crate::RetryPolicy::RetrySafe,
        )
        .await?;
    cache_folder_invite(&client, &response);
    Ok(response)
}

fn cache_folder_invite(client: &Client, invite: &types::ChatlistsChatlistInvite) {
    match invite {
        types::ChatlistsChatlistInvite::ChatlistsChatlistInviteAlready(value) => {
            client.cache_chats(&value.chats);
            client.cache_users(&value.users);
        }
        types::ChatlistsChatlistInvite::ChatlistsChatlistInvite(value) => {
            client.cache_chats(&value.chats);
            client.cache_users(&value.users);
        }
    }
}

fn cached_folder_peers(
    client: &Client,
    peers: &[types::Peer],
) -> Result<Vec<types::InputPeer>, ClientError> {
    peers
        .iter()
        .map(|peer| match peer {
            types::Peer::PeerChat(value) => Ok(types::ctor::InputPeerChat {
                chat_id: value.chat_id,
            }
            .into()),
            types::Peer::PeerUser(value) => client
                .input_peer_of_kind(crate::storage::PeerKind::User, value.user_id)
                .ok_or(ClientError::UnexpectedResponse),
            types::Peer::PeerChannel(value) => client
                .input_peer_of_kind(crate::storage::PeerKind::Channel, value.channel_id)
                .ok_or(ClientError::UnexpectedResponse),
        })
        .collect()
}

fn join_folder_peers(invite: &types::ChatlistsChatlistInvite) -> Vec<types::Peer> {
    match invite {
        types::ChatlistsChatlistInvite::ChatlistsChatlistInviteAlready(value) => value
            .already_peers
            .iter()
            .chain(&value.missing_peers)
            .cloned()
            .collect(),
        types::ChatlistsChatlistInvite::ChatlistsChatlistInvite(value) => value.peers.clone(),
    }
}

/// Join a shared folder by its invite slug, adding every chat the link
/// covers. Auragram checks the invite first, resolves the returned peers
/// through the access hashes Telegram supplies, then joins in one
/// non-retried request. If some chats are already in the account's folders,
/// they are still included so Telegram can merge them. Returns raw updates.
pub async fn join_folder(client: Arc<Client>, slug: &str) -> Result<types::Updates, ClientError> {
    validate_folder_session(client.stored().is_bot)?;
    let invite = check_folder_invite(client.clone(), slug).await?;
    let peers = cached_folder_peers(&client, &join_folder_peers(&invite))?;
    client
        .invoke_with_retry(
            &functions::ChatlistsJoinChatlistInvite {
                slug: slug.to_string(),
                peers,
            },
            Duration::from_secs(20),
            crate::RetryPolicy::Never,
        )
        .await
}

/// Leave a shared folder by its invite slug. With `keep_chats`, the chats
/// stay in the account outside the folder; otherwise they are removed.
/// Returns an error locally when the account never joined this folder,
/// instead of sending a meaningless leave request. The mutation is not
/// retried.
pub async fn leave_folder(
    client: Arc<Client>,
    slug: &str,
    keep_chats: bool,
) -> Result<types::Updates, ClientError> {
    validate_folder_session(client.stored().is_bot)?;
    let invite = check_folder_invite(client.clone(), slug).await?;
    let types::ChatlistsChatlistInvite::ChatlistsChatlistInviteAlready(joined) = invite else {
        return Err(ClientError::InvalidArgument(
            "cannot leave a folder the account has not joined",
        ));
    };
    let peers = if keep_chats {
        vec![]
    } else {
        cached_folder_peers(&client, &joined.already_peers)?
    };
    client
        .invoke_with_retry(
            &functions::ChatlistsLeaveChatlist {
                chatlist: Box::new(
                    types::ctor::InputChatlistDialogFilter {
                        filter_id: joined.filter_id,
                    }
                    .into(),
                ),
                peers,
            },
            Duration::from_secs(20),
            crate::RetryPolicy::Never,
        )
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tl::{TlRead, TlWrite};
    use types::ctor;

    fn sample_definition() -> FolderDefinition {
        let mut definition = FolderDefinition::new("Work");
        definition.groups = true;
        definition.exclude_muted = true;
        definition.pinned_peers = vec![ctor::InputPeerChat { chat_id: 5 }.into()];
        definition.icon = Some("\u{1f4bc}".into());
        definition.color = Some(2);
        definition
    }

    #[test]
    fn folder_filter_preserves_flags_peers_and_title_animation() {
        let filter = folder_filter(7, &sample_definition()).unwrap();
        let types::DialogFilter::DialogFilter(value) = &filter else {
            panic!("expected full dialog filter");
        };
        assert_eq!(value.id, 7);
        assert!(value.groups);
        assert!(value.exclude_muted);
        assert!(!value.contacts && !value.bots);
        assert!(!value.title_noanimate);
        assert_eq!(value.emoticon.as_deref(), Some("\u{1f4bc}"));
        assert_eq!(value.color, Some(2));
        assert_eq!(value.pinned_peers.len(), 1);

        let mut no_animation = sample_definition();
        no_animation.animate_custom_emoji = false;
        let filter = folder_filter(7, &no_animation).unwrap();
        let types::DialogFilter::DialogFilter(value) = &filter else {
            panic!("expected full dialog filter");
        };
        assert!(value.title_noanimate);

        let bytes = update_folder_request(7, &sample_definition())
            .unwrap()
            .write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesUpdateDialogFilter::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.id, 7);
        assert!(decoded.filter.is_some());
    }

    #[test]
    fn folder_filter_rejects_invalid_ids_titles_and_peers() {
        assert!(folder_filter(1, &sample_definition()).is_err());
        assert!(folder_filter(256, &sample_definition()).is_err());
        assert!(folder_filter(2, &sample_definition()).is_ok());

        let empty_title = FolderDefinition::new("");
        assert!(folder_filter(2, &empty_title).is_err());
        let newline = FolderDefinition::new("two\nlines");
        assert!(folder_filter(2, &newline).is_err());

        let mut bad_peer = sample_definition();
        bad_peer.include_peers = vec![ctor::InputPeerEmpty {}.into()];
        assert!(folder_filter(2, &bad_peer).is_err());
    }

    #[test]
    fn allocate_folder_id_picks_the_first_free_custom_id() {
        let make = |ids: &[i32]| {
            types::MessagesDialogFilters::MessagesDialogFilters(ctor::MessagesDialogFilters {
                tags_enabled: false,
                filters: ids
                    .iter()
                    .map(|id| {
                        types::DialogFilter::DialogFilter(ctor::DialogFilter {
                            contacts: false,
                            non_contacts: false,
                            groups: false,
                            broadcasts: false,
                            bots: false,
                            exclude_muted: false,
                            exclude_read: false,
                            exclude_archived: false,
                            title_noanimate: false,
                            id: *id,
                            title: Box::new(
                                ctor::TextWithEntities {
                                    text: "x".into(),
                                    entities: vec![],
                                }
                                .into(),
                            ),
                            emoticon: None,
                            color: None,
                            pinned_peers: vec![],
                            include_peers: vec![],
                            exclude_peers: vec![],
                        })
                    })
                    .collect(),
            })
        };
        assert_eq!(allocate_folder_id(&make(&[])).unwrap(), 2);
        assert_eq!(allocate_folder_id(&make(&[2, 4])).unwrap(), 3);
        assert_eq!(allocate_folder_id(&make(&[2, 3])).unwrap(), 4);
        let full: Vec<i32> = (2..=255).collect();
        assert!(allocate_folder_id(&make(&full)).is_err());
    }

    #[test]
    fn folder_invite_link_requests_validate_and_preserve_wire_values() {
        let peer: types::InputPeer = ctor::InputPeerChat { chat_id: 91 }.into();

        let request = export_folder_invite_request(9, vec![peer.clone()], "News").unwrap();
        assert_eq!(request.title, "News");
        assert_eq!(request.peers, vec![peer.clone()]);
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ChatlistsExportChatlistInvite::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        let types::InputChatlist::InputChatlistDialogFilter(chatlist) = *decoded.chatlist;
        assert_eq!(chatlist.filter_id, 9);

        assert!(export_folder_invite_request(1, vec![peer.clone()], "x").is_err());
        assert!(export_folder_invite_request(9, vec![peer.clone()], &"a".repeat(33)).is_err());
        assert!(export_folder_invite_request(9, vec![peer.clone()], &"a".repeat(32)).is_ok());
        let empty_peer: types::InputPeer = ctor::InputPeerEmpty {}.into();
        assert!(export_folder_invite_request(9, vec![empty_peer], "x").is_err());

        let edit = edit_folder_invite_request(9, "slug", None, None).unwrap();
        assert!(edit.title.is_none() && edit.peers.is_none());
        assert_eq!(edit.slug, "slug");
        let bytes = edit.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ChatlistsEditExportedInvite::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert!(decoded.title.is_none() && decoded.peers.is_none());

        let edit =
            edit_folder_invite_request(9, "slug", Some("New"), Some(vec![peer.clone()])).unwrap();
        assert_eq!(edit.title.as_deref(), Some("New"));
        assert_eq!(edit.peers.as_ref().unwrap().len(), 1);
        assert!(edit_folder_invite_request(9, "", None, None).is_err());
        assert!(edit_folder_invite_request(256, "slug", None, None).is_err());

        let delete = delete_folder_invite_request(9, "slug").unwrap();
        let bytes = delete.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ChatlistsDeleteExportedInvite::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.slug, "slug");
        assert!(delete_folder_invite_request(9, "").is_err());
    }

    #[test]
    fn join_folder_peers_combines_already_and_missing_members() {
        let user_peer: types::Peer = ctor::PeerUser { user_id: 11 }.into();
        let chat_peer: types::Peer = ctor::PeerChat { chat_id: 22 }.into();
        let channel_peer: types::Peer = ctor::PeerChannel { channel_id: 33 }.into();

        let already = types::ChatlistsChatlistInvite::ChatlistsChatlistInviteAlready(
            ctor::ChatlistsChatlistInviteAlready {
                filter_id: 4,
                missing_peers: vec![channel_peer.clone()],
                already_peers: vec![user_peer.clone()],
                chats: vec![],
                users: vec![],
            },
        );
        assert_eq!(
            join_folder_peers(&already),
            vec![user_peer.clone(), channel_peer.clone()]
        );

        let fresh = types::ChatlistsChatlistInvite::ChatlistsChatlistInvite(
            ctor::ChatlistsChatlistInvite {
                title_noanimate: false,
                title: Box::new(
                    ctor::TextWithEntities {
                        text: "x".into(),
                        entities: vec![],
                    }
                    .into(),
                ),
                emoticon: None,
                peers: vec![chat_peer.clone()],
                chats: vec![],
                users: vec![],
            },
        );
        assert_eq!(join_folder_peers(&fresh), vec![chat_peer]);
    }
}
