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

use crate::methods::account::AccentColorTarget;
use crate::storage::PeerKind;
use crate::tl::generated::{functions, types};
use crate::{Client, ClientError, RetryPolicy};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

fn input_channel_from_chat(chat: &types::Chat) -> Option<types::InputChannel> {
    match chat {
        types::Chat::Channel(channel) if !channel.min => {
            Some(types::InputChannel::InputChannel(types::ctor::InputChannel {
                channel_id: channel.id,
                access_hash: channel.access_hash?,
            }))
        }
        _ => None,
    }
}

pub(in crate::methods) fn input_channel_from_peer(peer: &types::InputPeer) -> Option<types::InputChannel> {
    match peer {
        types::InputPeer::InputPeerChannel(value) => Some(types::InputChannel::InputChannel(
            types::ctor::InputChannel {
                channel_id: value.channel_id,
                access_hash: value.access_hash,
            },
        )),
        types::InputPeer::InputPeerChannelFromMessage(value) => {
            Some(types::InputChannel::InputChannelFromMessage(
                types::ctor::InputChannelFromMessage {
                    peer: value.peer.clone(),
                    msg_id: value.msg_id,
                    channel_id: value.channel_id,
                },
            ))
        }
        _ => None,
    }
}

/// Context in which Telegram should check available sender identities.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SendAsContext {
    #[default]
    Messages,
    PaidReactions,
    LiveStories,
}

/// List the sender identities available to a user session for this peer.
/// The raw result preserves Telegram's order and each identity's Premium
/// requirement. This does not change the default sender or spend Stars.
pub async fn get_send_as_chats(
    client: Arc<Client>,
    peer: types::InputPeer,
    context: SendAsContext,
) -> Result<types::ChannelsSendAsPeers, ClientError> {
    let request = send_as_chats_request(client.stored().is_bot, peer, context)?;
    let response = client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::RetrySafe)
        .await?;
    let types::ChannelsSendAsPeers::ChannelsSendAsPeers(page) = &response;
    client.cache_users(&page.users);
    client.cache_chats(&page.chats);
    Ok(response)
}

fn send_as_chats_request(
    is_bot: bool,
    peer: types::InputPeer,
    context: SendAsContext,
) -> Result<functions::ChannelsGetSendAs, ClientError> {
    if is_bot || matches!(peer, types::InputPeer::InputPeerEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "send-as discovery requires a user session and a concrete peer",
        ));
    }
    Ok(functions::ChannelsGetSendAs {
        for_paid_reactions: context == SendAsContext::PaidReactions,
        for_live_stories: context == SendAsContext::LiveStories,
        peer: Box::new(peer),
    })
}

/// Save the default sending identity for the destination chat.
/// This is a persistent setting, not a one-message override. Telegram
/// validates whether the user session can use `send_as` in this chat.
pub async fn set_send_as_chat(
    client: Arc<Client>,
    peer: types::InputPeer,
    send_as: types::InputPeer,
) -> Result<bool, ClientError> {
    let request = default_send_as_request(client.stored().is_bot, peer, send_as)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

fn default_send_as_request(
    is_bot: bool,
    peer: types::InputPeer,
    send_as: types::InputPeer,
) -> Result<functions::MessagesSaveDefaultSendAs, ClientError> {
    if is_bot
        || matches!(peer, types::InputPeer::InputPeerEmpty(_))
        || matches!(send_as, types::InputPeer::InputPeerEmpty(_))
    {
        return Err(ClientError::InvalidArgument(
            "saving a default sender requires a user session and two concrete peers",
        ));
    }
    Ok(functions::MessagesSaveDefaultSendAs {
        peer: Box::new(peer),
        send_as: Box::new(send_as),
    })
}

pub async fn create_channel(
    client: Arc<Client>,
    title: impl Into<String>,
    about: impl Into<String>,
    broadcast: bool,
) -> Result<Option<types::InputChannel>, ClientError> {
    create_chat_channel(client, title, about, broadcast, !broadcast, false).await
}

pub async fn create_supergroup(
    client: Arc<Client>,
    title: impl Into<String>,
    about: impl Into<String>,
) -> Result<Option<types::InputChannel>, ClientError> {
    create_chat_channel(client, title, about, false, true, false).await
}

pub async fn create_forum(
    client: Arc<Client>,
    title: impl Into<String>,
    about: impl Into<String>,
) -> Result<Option<types::InputChannel>, ClientError> {
    create_chat_channel(client, title, about, false, true, true).await
}

pub async fn create_chat_channel(
    client: Arc<Client>,
    title: impl Into<String>,
    about: impl Into<String>,
    broadcast: bool,
    megagroup: bool,
    forum: bool,
) -> Result<Option<types::InputChannel>, ClientError> {
    let updates: types::Updates = client
        .invoke(
            &functions::ChannelsCreateChannel {
                broadcast,
                megagroup,
                for_import: false,
                forum,
                title: title.into(),
                about: about.into(),
                geo_point: None,
                address: None,
                ttl_period: None,
            },
            Duration::from_secs(20),
        )
        .await?;
    let chats = match &updates {
        types::Updates::Updates(value) => {
            client.cache_users(&value.users);
            &value.chats
        }
        types::Updates::UpdatesCombined(value) => {
            client.cache_users(&value.users);
            &value.chats
        }
        _ => return Ok(None),
    };
    client.cache_chats(chats);
    Ok(chats.iter().find_map(input_channel_from_chat))
}

pub async fn delete_channel(
    client: Arc<Client>,
    channel: types::InputChannel,
) -> Result<(), ClientError> {
    let _: types::Updates = client
        .invoke(
            &functions::ChannelsDeleteChannel {
                channel: Box::new(channel),
            },
            Duration::from_secs(20),
        )
        .await?;
    Ok(())
}

fn delete_supergroup_request(
    is_bot: bool,
    peer: &types::InputPeer,
) -> Result<functions::ChannelsDeleteChannel, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "deleting a supergroup requires a user session",
        ));
    }
    let channel = chat_metadata_channel(peer)?;
    Ok(functions::ChannelsDeleteChannel {
        channel: Box::new(channel),
    })
}

/// Delete a supergroup or channel you own, from a user session. This is
/// irreversible: Telegram removes the chat and its history for all members.
/// The input type cannot distinguish a supergroup from a broadcast channel;
/// Telegram enforces ownership either way. Returns raw updates.
pub async fn delete_supergroup(
    client: Arc<Client>,
    peer: types::InputPeer,
) -> Result<types::Updates, ClientError> {
    let request = delete_supergroup_request(client.stored().is_bot, &peer)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

fn delete_user_history_request(
    is_bot: bool,
    peer: &types::InputPeer,
    participant: types::InputPeer,
) -> Result<functions::ChannelsDeleteParticipantHistory, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "deleting a participant's history requires a user session",
        ));
    }
    let channel = chat_metadata_channel(peer)?;
    validate_member_participant(&participant)?;
    Ok(functions::ChannelsDeleteParticipantHistory {
        channel: Box::new(channel),
        participant: Box::new(participant),
    })
}

/// Delete every message one participant sent in a supergroup, from a user
/// session with the required administrator rights. Telegram does not raise
/// an error when nothing is deleted: inspect `pts_count` in the raw result,
/// where zero means no messages were removed. This does not ban or remove
/// the participant.
pub async fn delete_user_history(
    client: Arc<Client>,
    peer: types::InputPeer,
    participant: types::InputPeer,
) -> Result<types::MessagesAffectedHistory, ClientError> {
    let request = delete_user_history_request(client.stored().is_bot, &peer, participant)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

/// Resolve and cache channels by bare id. Telegram generally requires an
/// access hash, but zero-hash resolution is also the bootstrap path used when
/// the account is already a participant and Telegram permits the lookup.
/// Partial channels without a reusable access hash are omitted.
pub async fn resolve_channels(
    client: Arc<Client>,
    channel_ids: &[i64],
) -> Result<Vec<types::InputChannel>, ClientError> {
    if channel_ids.is_empty() {
        return Ok(Vec::new());
    }
    let inputs = channel_ids
        .iter()
        .map(|channel_id| {
            types::InputChannel::InputChannel(types::ctor::InputChannel {
                channel_id: *channel_id,
                access_hash: 0,
            })
        })
        .collect();
    let response: types::MessagesChats = client
        .invoke(
            &functions::ChannelsGetChannels { id: inputs },
            Duration::from_secs(20),
        )
        .await?;
    let chats = match response {
        types::MessagesChats::MessagesChats(value) => value.chats,
        types::MessagesChats::MessagesChatsSlice(value) => value.chats,
    };
    client.cache_chats(&chats);
    Ok(chats.iter().filter_map(input_channel_from_chat).collect())
}

pub async fn delete_messages(
    client: Arc<Client>,
    channel: types::InputChannel,
    ids: Vec<i32>,
) -> Result<(), ClientError> {
    let _: types::MessagesAffectedMessages = client
        .invoke(
            &functions::ChannelsDeleteMessages {
                channel: Box::new(channel),
                id: ids,
            },
            Duration::from_secs(20),
        )
        .await?;
    Ok(())
}

pub async fn get_participant(
    client: Arc<Client>,
    channel: types::InputChannel,
    participant: types::InputPeer,
) -> Result<types::ChannelParticipant, ClientError> {
    let response: types::ChannelsChannelParticipant = client
        .invoke(
            &functions::ChannelsGetParticipant {
                channel: Box::new(channel),
                participant: Box::new(participant),
            },
            Duration::from_secs(20),
        )
        .await?;
    match response {
        types::ChannelsChannelParticipant::ChannelsChannelParticipant(value) => {
            client.cache_users(&value.users);
            client.cache_chats(&value.chats);
            Ok(*value.participant)
        }
    }
}

fn participants_request(
    channel: types::InputChannel,
    filter: types::ChannelParticipantsFilter,
    offset: i32,
    limit: i32,
) -> Result<functions::ChannelsGetParticipants, ClientError> {
    if matches!(channel, types::InputChannel::InputChannelEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "participant listing requires a concrete channel",
        ));
    }
    if offset < 0 || !(1..=200).contains(&limit) {
        return Err(ClientError::InvalidArgument(
            "participant listing requires a nonnegative offset and a limit from 1 to 200",
        ));
    }
    Ok(functions::ChannelsGetParticipants {
        channel: Box::new(channel),
        filter: Box::new(filter),
        offset,
        limit,
        hash: 0,
    })
}

async fn fetch_participants(
    client: &Client,
    request: functions::ChannelsGetParticipants,
) -> Result<types::ctor::ChannelsChannelParticipants, ClientError> {
    let response: types::ChannelsChannelParticipants = client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::RetrySafe)
        .await?;
    let types::ChannelsChannelParticipants::ChannelsChannelParticipants(page) = response else {
        return Err(ClientError::UnexpectedResponse);
    };
    client.cache_chats(&page.chats);
    client.cache_users(&page.users);
    Ok(page)
}

/// Fetch one raw page of channel or supergroup participants for the given filter.
/// Telegram determines whether the current account has permission to list members.
pub async fn get_participants(
    client: Arc<Client>,
    channel: types::InputChannel,
    filter: types::ChannelParticipantsFilter,
    offset: i32,
    limit: i32,
) -> Result<types::ctor::ChannelsChannelParticipants, ClientError> {
    fetch_participants(
        &client,
        participants_request(channel, filter, offset, limit)?,
    )
    .await
}

/// Return the server-reported count for a channel participant filter without
/// scanning the list. This is not necessarily the chat's total member count.
pub async fn get_participants_count(
    client: Arc<Client>,
    channel: types::InputChannel,
    filter: types::ChannelParticipantsFilter,
) -> Result<usize, ClientError> {
    let page = get_participants(client, channel, filter, 0, 1).await?;
    usize::try_from(page.count).map_err(|_| ClientError::UnexpectedResponse)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ParticipantCursor {
    Offset(i32),
    Done,
    Stalled,
}

impl ParticipantCursor {
    fn after(offset: i32, returned: usize) -> Self {
        if returned == 0 {
            return Self::Done;
        }
        match i32::try_from(returned)
            .ok()
            .and_then(|returned| offset.checked_add(returned))
        {
            Some(next) => Self::Offset(next),
            None => Self::Stalled,
        }
    }
}

/// Lazy, filtered participant listing for a channel or supergroup.
/// Offsets are positional: changing membership can cause repeats or omissions.
/// Telegram may restrict the number of participants visible to the account.
pub struct ChannelParticipantsPager {
    client: Arc<Client>,
    request: functions::ChannelsGetParticipants,
    cursor: ParticipantCursor,
}

impl ChannelParticipantsPager {
    /// Start at offset zero. The page size must be between 1 and 200.
    /// Construction does not make a request.
    pub fn new(
        client: Arc<Client>,
        channel: types::InputChannel,
        filter: types::ChannelParticipantsFilter,
        page_size: i32,
    ) -> Result<Self, ClientError> {
        Ok(Self {
            client,
            request: participants_request(channel, filter, 0, page_size)?,
            cursor: ParticipantCursor::Offset(0),
        })
    }

    /// Fetch the next raw page, stopping on an empty page. A short nonempty
    /// page still advances by its returned length, not by the requested limit.
    /// RPC failures leave the cursor unchanged.
    pub async fn next_page(
        &mut self,
    ) -> Result<Option<types::ctor::ChannelsChannelParticipants>, ClientError> {
        let offset = match self.cursor {
            ParticipantCursor::Offset(offset) => offset,
            ParticipantCursor::Done => return Ok(None),
            ParticipantCursor::Stalled => return Err(ClientError::UnexpectedResponse),
        };
        let mut request = self.request.clone();
        request.offset = offset;
        let page = fetch_participants(&self.client, request).await?;
        self.cursor = ParticipantCursor::after(offset, page.participants.len());
        if page.participants.is_empty() {
            return Ok(None);
        }
        Ok(Some(page))
    }
}

fn banned_rights(view_messages: bool) -> types::ChatBannedRights {
    banned_rights_with_until(view_messages, 0)
}

fn banned_rights_with_until(view_messages: bool, until_date: i32) -> types::ChatBannedRights {
    types::ChatBannedRights::ChatBannedRights(types::ctor::ChatBannedRights {
        view_messages,
        send_messages: false,
        send_media: false,
        send_stickers: false,
        send_gifs: false,
        send_games: false,
        send_inline: false,
        embed_links: false,
        send_polls: false,
        change_info: false,
        invite_users: false,
        pin_messages: false,
        manage_topics: false,
        send_photos: false,
        send_videos: false,
        send_roundvideos: false,
        send_audios: false,
        send_voices: false,
        send_docs: false,
        send_plain: false,
        edit_rank: false,
        send_reactions: false,
        manage_linked_peers: false,
        until_date,
    })
}

pub async fn edit_banned(
    client: Arc<Client>,
    channel: types::InputChannel,
    participant: types::InputPeer,
    banned: bool,
) -> Result<(), ClientError> {
    let _: types::Updates = client
        .invoke(
            &functions::ChannelsEditBanned {
                channel: Box::new(channel),
                participant: Box::new(participant),
                banned_rights: Box::new(banned_rights(banned)),
            },
            Duration::from_secs(20),
        )
        .await?;
    Ok(())
}

/// Require users to join the linked discussion supergroup before commenting.
/// `required: false` removes this requirement, but does not grant posting
/// permissions. Requires a user session; this does not change join approval.
pub async fn toggle_join_to_send(
    client: Arc<Client>,
    channel: types::InputChannel,
    required: bool,
) -> Result<types::Updates, ClientError> {
    let request = functions::ChannelsToggleJoinToSend {
        channel: channel_setting_target(client.stored().is_bot, channel)?,
        enabled: required,
    };
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

/// Hide or show earlier history to new members from a user session. Telegram
/// validates whether this setting can change, including public chat and forum
/// restrictions. This does not delete any messages.
pub async fn toggle_pre_history_hidden(
    client: Arc<Client>,
    channel: types::InputChannel,
    hidden: bool,
) -> Result<types::Updates, ClientError> {
    let request = functions::ChannelsTogglePreHistoryHidden {
        channel: channel_setting_target(client.stored().is_bot, channel)?,
        enabled: hidden,
    };
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

/// Hide or show a supergroup's member list from a user session. Telegram
/// enforces administrator permissions and its minimum participant count.
pub async fn toggle_participants_hidden(
    client: Arc<Client>,
    channel: types::InputChannel,
    hidden: bool,
) -> Result<types::Updates, ClientError> {
    let request = functions::ChannelsToggleParticipantsHidden {
        channel: channel_setting_target(client.stored().is_bot, channel)?,
        enabled: hidden,
    };
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

/// Enable or disable Telegram's native anti-spam filter for a supergroup.
/// Requires a user session. Telegram enforces permissions and minimum size.
pub async fn toggle_anti_spam(
    client: Arc<Client>,
    channel: types::InputChannel,
    enabled: bool,
) -> Result<types::Updates, ClientError> {
    let request = functions::ChannelsToggleAntiSpam {
        channel: channel_setting_target(client.stored().is_bot, channel)?,
        enabled,
    };
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

/// Attribution on broadcast channel posts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChannelSignatures {
    Disabled,
    Names,
    Profiles,
}

/// Set author signatures on a broadcast channel from a user session.
/// `Profiles` shows signatures and links them to the authors' profiles.
pub async fn toggle_signatures(
    client: Arc<Client>,
    channel: types::InputChannel,
    signatures: ChannelSignatures,
) -> Result<types::Updates, ClientError> {
    let request = channel_signatures_request(client.stored().is_bot, channel, signatures)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

fn channel_signatures_request(
    is_bot: bool,
    channel: types::InputChannel,
    signatures: ChannelSignatures,
) -> Result<functions::ChannelsToggleSignatures, ClientError> {
    Ok(functions::ChannelsToggleSignatures {
        channel: channel_setting_target(is_bot, channel)?,
        signatures_enabled: signatures != ChannelSignatures::Disabled,
        profiles_enabled: signatures == ChannelSignatures::Profiles,
    })
}

/// Save whether the current user account views a forum as one message list.
/// This preference syncs across that account's sessions; it does not change
/// forum mode or other members' views.
pub async fn toggle_view_forum_as_messages(
    client: Arc<Client>,
    channel: types::InputChannel,
    enabled: bool,
) -> Result<types::Updates, ClientError> {
    let request = functions::ChannelsToggleViewForumAsMessages {
        channel: channel_setting_target(client.stored().is_bot, channel)?,
        enabled,
    };
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

/// Enable or disable automatic translation for a channel's audience.
/// Requires a user session. This is not a per-account translation preference.
pub async fn toggle_auto_translation(
    client: Arc<Client>,
    channel: types::InputChannel,
    enabled: bool,
) -> Result<types::Updates, ClientError> {
    let request = functions::ChannelsToggleAutotranslation {
        channel: channel_setting_target(client.stored().is_bot, channel)?,
        enabled,
    };
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

/// Disable (`true`) or re-enable (`false`) sponsored messages for a channel's
/// audience. Requires a user session; Telegram checks permissions and boosts.
pub async fn restrict_sponsored_messages(
    client: Arc<Client>,
    channel: types::InputChannel,
    restricted: bool,
) -> Result<types::Updates, ClientError> {
    let request = functions::ChannelsRestrictSponsoredMessages {
        channel: channel_setting_target(client.stored().is_bot, channel)?,
        restricted,
    };
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

fn channel_setting_target(
    is_bot: bool,
    channel: types::InputChannel,
) -> Result<Box<types::InputChannel>, ClientError> {
    if is_bot || matches!(channel, types::InputChannel::InputChannelEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "changing channel settings requires a user session and a concrete channel",
        ));
    }
    Ok(Box::new(channel))
}

/// High-level event categories for a channel or supergroup admin log.
/// Set only the categories to include. `new_restrictions` covers bans,
/// unbans, kicks, and unkicks; `new_privileges` covers promotions and
/// demotions; `new_members` covers direct joins and invites.
#[derive(Clone, Debug, Default)]
pub struct AdminLogEventFilter {
    pub new_restrictions: bool,
    pub new_privileges: bool,
    pub new_members: bool,
    pub chat_info: bool,
    pub chat_settings: bool,
    pub invite_links: bool,
    pub deleted_messages: bool,
    pub edited_messages: bool,
    pub pinned_messages: bool,
    pub leaving_members: bool,
    pub video_chats: bool,
    pub forum_changes: bool,
    pub subscription_extensions: bool,
    pub member_tag_changes: bool,
    /// Events recording messages posted in the channel.
    pub sent_messages: bool,
}

impl AdminLogEventFilter {
    fn write(&self) -> types::ctor::ChannelAdminLogEventsFilter {
        types::ctor::ChannelAdminLogEventsFilter {
            join: self.new_members,
            leave: self.leaving_members,
            invite: self.new_members,
            ban: self.new_restrictions,
            unban: self.new_restrictions,
            kick: self.new_restrictions,
            unkick: self.new_restrictions,
            promote: self.new_privileges,
            demote: self.new_privileges,
            info: self.chat_info,
            settings: self.chat_settings,
            pinned: self.pinned_messages,
            edit: self.edited_messages,
            delete: self.deleted_messages,
            group_call: self.video_chats,
            invites: self.invite_links,
            send: self.sent_messages,
            forums: self.forum_changes,
            sub_extend: self.subscription_extensions,
            edit_rank: self.member_tag_changes,
        }
    }
}

/// Filters for one admin-log scan. `max_id` is an exclusive upper event ID;
/// zero starts at the newest available event. `admins: None` does not filter
/// by administrator, while an empty vector is sent as an explicit empty list.
#[derive(Clone, Debug, Default)]
pub struct AdminLogQuery {
    pub search: String,
    pub filter: Option<AdminLogEventFilter>,
    pub admins: Option<Vec<types::InputUser>>,
    pub max_id: i64,
}

#[derive(Clone, Copy)]
enum AdminLogPosition {
    Active,
    Done,
    Stalled,
}

/// Lazy admin-log listing for a channel or supergroup. Events are returned in
/// Telegram's reverse chronological order. Telegram normally retains these
/// events only for a limited time and enforces administrator access.
pub struct ChannelAdminLogPager {
    client: Arc<Client>,
    request: functions::ChannelsGetAdminLog,
    position: AdminLogPosition,
}

impl ChannelAdminLogPager {
    /// Start at the query's initial `max_id`. The page size must be between 1
    /// and 100. Construction makes no requests.
    pub fn new(
        client: Arc<Client>,
        channel: types::InputChannel,
        query: AdminLogQuery,
        page_size: i32,
    ) -> Result<Self, ClientError> {
        let request = admin_log_request(client.stored().is_bot, channel, query, page_size)?;
        Ok(Self {
            client,
            request,
            position: AdminLogPosition::Active,
        })
    }

    /// Fetch the next raw page. An empty page ends the scan. If Telegram
    /// returns an unusable or non-decreasing cursor, the page is still
    /// returned, but the following call fails instead of skipping or looping.
    pub async fn next_page(
        &mut self,
    ) -> Result<Option<types::ctor::ChannelsAdminLogResults>, ClientError> {
        match self.position {
            AdminLogPosition::Active => {}
            AdminLogPosition::Done => return Ok(None),
            AdminLogPosition::Stalled => return Err(ClientError::UnexpectedResponse),
        }
        let types::ChannelsAdminLogResults::ChannelsAdminLogResults(page) = self
            .client
            .invoke_with_retry(
                &self.request,
                Duration::from_secs(20),
                RetryPolicy::RetrySafe,
            )
            .await?;
        self.client.cache_chats(&page.chats);
        self.client.cache_users(&page.users);
        if page.events.is_empty() {
            self.position = AdminLogPosition::Done;
            return Ok(None);
        }
        let last_id = match page.events.last() {
            Some(types::ChannelAdminLogEvent::ChannelAdminLogEvent(event)) => event.id,
            None => unreachable!("nonempty admin log page has no last event"),
        };
        if let Some(next_max_id) = admin_log_next_max_id(self.request.max_id, last_id) {
            self.request.max_id = next_max_id;
        } else {
            self.position = AdminLogPosition::Stalled;
        }
        Ok(Some(page))
    }
}

fn admin_log_request(
    is_bot: bool,
    channel: types::InputChannel,
    query: AdminLogQuery,
    page_size: i32,
) -> Result<functions::ChannelsGetAdminLog, ClientError> {
    if is_bot || matches!(channel, types::InputChannel::InputChannelEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "reading an admin log requires a user session and a concrete channel",
        ));
    }
    if !(1..=100).contains(&page_size) {
        return Err(ClientError::InvalidArgument(
            "admin log page size must be between 1 and 100",
        ));
    }
    if query.max_id < 0 {
        return Err(ClientError::InvalidArgument(
            "admin log max_id must not be negative",
        ));
    }
    if query.admins.as_ref().is_some_and(|admins| {
        admins
            .iter()
            .any(|admin| matches!(admin, types::InputUser::InputUserEmpty(_)))
    }) {
        return Err(ClientError::InvalidArgument(
            "admin log filters require concrete administrator users",
        ));
    }
    Ok(functions::ChannelsGetAdminLog {
        channel: Box::new(channel),
        q: query.search,
        events_filter: query
            .filter
            .as_ref()
            .map(|filter| Box::new(filter.write().into())),
        admins: query.admins,
        max_id: query.max_id,
        min_id: 0,
        limit: page_size,
    })
}

fn admin_log_next_max_id(current_max_id: i64, last_event_id: i64) -> Option<i64> {
    if last_event_id <= 0 || (current_max_id > 0 && last_event_id >= current_max_id) {
        return None;
    }
    Some(last_event_id)
}

/// Set a supergroup's slow-mode delay from a user session. `None` and
/// `Some(0)` disable the limitation. Telegram validates the allowed delay,
/// administrator permissions, and whether the target is a supergroup.
pub async fn set_slow_mode(
    client: Arc<Client>,
    channel: types::InputChannel,
    seconds: Option<i32>,
) -> Result<types::Updates, ClientError> {
    let request = slow_mode_request(client.stored().is_bot, channel, seconds)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

fn slow_mode_request(
    is_bot: bool,
    channel: types::InputChannel,
    seconds: Option<i32>,
) -> Result<functions::ChannelsToggleSlowMode, ClientError> {
    let seconds = seconds.unwrap_or(0);
    if seconds < 0 {
        return Err(ClientError::InvalidArgument(
            "slow mode delay must not be negative",
        ));
    }
    Ok(functions::ChannelsToggleSlowMode {
        channel: channel_setting_target(is_bot, channel)?,
        seconds,
    })
}

pub async fn join_channel(
    client: Arc<Client>,
    channel: types::InputChannel,
) -> Result<(), ClientError> {
    let _: types::MessagesChatInviteJoinResult = client
        .invoke(
            &functions::ChannelsJoinChannel {
                channel: Box::new(channel),
            },
            Duration::from_secs(20),
        )
        .await?;
    Ok(())
}

pub async fn leave_channel(
    client: Arc<Client>,
    channel: types::InputChannel,
) -> Result<(), ClientError> {
    let _: types::Updates = client
        .invoke(
            &functions::ChannelsLeaveChannel {
                channel: Box::new(channel),
            },
            Duration::from_secs(20),
        )
        .await?;
    Ok(())
}

/// How to join a chat with [`join_chat`].
///
/// Auragram does not resolve usernames or URLs implicitly. Supply a resolved
/// channel peer or the opaque hash portion of an invite link.
#[derive(Clone, Debug, PartialEq)]
pub enum ChatJoinTarget {
    Peer(types::InputPeer),
    InviteHash(String),
}

enum JoinChatRequest {
    Channel(functions::ChannelsJoinChannel),
    Invite(functions::MessagesImportChatInvite),
}

fn join_chat_request(is_bot: bool, target: ChatJoinTarget) -> Result<JoinChatRequest, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "joining a chat requires a user session",
        ));
    }
    match target {
        ChatJoinTarget::Peer(peer) => {
            let channel = chat_metadata_channel(&peer)?;
            Ok(JoinChatRequest::Channel(functions::ChannelsJoinChannel {
                channel: Box::new(channel),
            }))
        }
        ChatJoinTarget::InviteHash(hash) => {
            if hash.trim().is_empty() {
                return Err(ClientError::InvalidArgument(
                    "chat invite hash must not be empty",
                ));
            }
            Ok(JoinChatRequest::Invite(
                functions::MessagesImportChatInvite { hash },
            ))
        }
    }
}

async fn invoke_join_chat(
    client: Arc<Client>,
    request: JoinChatRequest,
) -> Result<types::MessagesChatInviteJoinResult, ClientError> {
    match request {
        JoinChatRequest::Channel(request) => {
            client
                .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
                .await
        }
        JoinChatRequest::Invite(request) => {
            client
                .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
                .await
        }
    }
}

/// Join a supergroup or channel from a resolved peer or invite hash. This is
/// user-only. Telegram may return a join-result webview instead of completed
/// updates; Auragram preserves that result and does not open or complete the
/// webview automatically.
pub async fn join_chat(
    client: Arc<Client>,
    target: ChatJoinTarget,
) -> Result<types::MessagesChatInviteJoinResult, ClientError> {
    let request = join_chat_request(client.stored().is_bot, target)?;
    invoke_join_chat(client, request).await
}

enum LeaveChatRequest {
    Channel(functions::ChannelsLeaveChannel),
    Basic(functions::MessagesDeleteChatUser),
}

struct LeaveChatPlan {
    request: LeaveChatRequest,
    delete_history: Option<functions::MessagesDeleteHistory>,
}

fn leave_chat_plan(peer: types::InputPeer, delete: bool) -> Result<LeaveChatPlan, ClientError> {
    match &peer {
        types::InputPeer::InputPeerChat(value) if value.chat_id > 0 => {
            let delete_history = delete.then(|| functions::MessagesDeleteHistory {
                just_clear: false,
                revoke: false,
                peer: Box::new(peer.clone()),
                max_id: 0,
                min_date: None,
                max_date: None,
            });
            Ok(LeaveChatPlan {
                request: LeaveChatRequest::Basic(functions::MessagesDeleteChatUser {
                    revoke_history: false,
                    chat_id: value.chat_id,
                    user_id: Box::new(types::ctor::InputUserSelf {}.into()),
                }),
                delete_history,
            })
        }
        types::InputPeer::InputPeerChannel(_)
        | types::InputPeer::InputPeerChannelFromMessage(_) => {
            let channel = chat_metadata_channel(&peer)?;
            Ok(LeaveChatPlan {
                request: LeaveChatRequest::Channel(functions::ChannelsLeaveChannel {
                    channel: Box::new(channel),
                }),
                delete_history: None,
            })
        }
        _ => Err(ClientError::InvalidArgument(
            "leaving requires a basic group, supergroup, or channel",
        )),
    }
}

async fn invoke_leave_chat(
    client: Arc<Client>,
    request: LeaveChatRequest,
) -> Result<types::Updates, ClientError> {
    match request {
        LeaveChatRequest::Channel(request) => {
            client
                .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
                .await
        }
        LeaveChatRequest::Basic(request) => {
            client
                .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
                .await
        }
    }
}

/// Leave a basic group, supergroup, or channel. For a basic group, `delete`
/// also deletes the local dialog history after leaving; it is ignored for
/// channels and supergroups. Deleting history is user-only. If that second
/// request fails, the leave has already happened and the error is returned.
pub async fn leave_chat(
    client: Arc<Client>,
    peer: types::InputPeer,
    delete: bool,
) -> Result<types::Updates, ClientError> {
    let plan = leave_chat_plan(peer, delete)?;
    if plan.delete_history.is_some() && client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "deleting chat history requires a user session",
        ));
    }
    let updates = invoke_leave_chat(client.clone(), plan.request).await?;
    if let Some(request) = plan.delete_history {
        let _: types::MessagesAffectedHistory = client
            .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
            .await?;
    }
    Ok(updates)
}

fn mark_chat_unread_request(
    is_bot: bool,
    peer: types::InputPeer,
) -> Result<functions::MessagesMarkDialogUnread, ClientError> {
    if is_bot || matches!(peer, types::InputPeer::InputPeerEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "marking a chat unread requires a user session and a concrete peer",
        ));
    }
    Ok(functions::MessagesMarkDialogUnread {
        unread: true,
        parent_peer: None,
        peer: Box::new(
            types::ctor::InputDialogPeer {
                peer: Box::new(peer),
            }
            .into(),
        ),
    })
}

/// Mark one chat dialog as unread without changing message read positions.
/// This is a user-only dialog marker, not a notification or mention control.
pub async fn mark_chat_unread(
    client: Arc<Client>,
    peer: types::InputPeer,
) -> Result<bool, ClientError> {
    let request = mark_chat_unread_request(client.stored().is_bot, peer)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

pub async fn invite_to_channel(
    client: Arc<Client>,
    channel: types::InputChannel,
    users: Vec<types::InputUser>,
) -> Result<types::MessagesInvitedUsers, ClientError> {
    client
        .invoke(
            &functions::ChannelsInviteToChannel {
                channel: Box::new(channel),
                users,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn edit_admin(
    client: Arc<Client>,
    channel: types::InputChannel,
    user: types::InputUser,
    rights: types::ChatAdminRights,
    rank: Option<String>,
) -> Result<(), ClientError> {
    let _: types::Updates = client
        .invoke(
            &functions::ChannelsEditAdmin {
                channel: Box::new(channel),
                user_id: Box::new(user),
                admin_rights: Box::new(rights),
                rank,
            },
            Duration::from_secs(20),
        )
        .await?;
    Ok(())
}

pub async fn export_chat_invite(
    client: Arc<Client>,
    peer: types::InputPeer,
    expire_date: Option<i32>,
    usage_limit: Option<i32>,
    request_needed: bool,
    title: Option<String>,
) -> Result<types::ExportedChatInvite, ClientError> {
    client
        .invoke(
            &functions::MessagesExportChatInvite {
                legacy_revoke_permanent: false,
                request_needed,
                peer: Box::new(peer),
                expire_date,
                usage_limit,
                title,
                subscription_pricing: None,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn check_chat_invite(
    client: Arc<Client>,
    hash: String,
) -> Result<types::ChatInvite, ClientError> {
    client
        .invoke(
            &functions::MessagesCheckChatInvite { hash },
            Duration::from_secs(15),
        )
        .await
}

pub async fn import_chat_invite(
    client: Arc<Client>,
    hash: String,
) -> Result<types::MessagesChatInviteJoinResult, ClientError> {
    client
        .invoke(
            &functions::MessagesImportChatInvite { hash },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_exported_chat_invites(
    client: Arc<Client>,
    peer: types::InputPeer,
    admin: types::InputUser,
    revoked: bool,
    limit: i32,
) -> Result<types::MessagesExportedChatInvites, ClientError> {
    client
        .invoke(
            &functions::MessagesGetExportedChatInvites {
                revoked,
                peer: Box::new(peer),
                admin_id: Box::new(admin),
                offset_date: None,
                offset_link: None,
                limit,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn edit_exported_chat_invite(
    client: Arc<Client>,
    peer: types::InputPeer,
    link: String,
    revoked: bool,
    expire_date: Option<i32>,
    usage_limit: Option<i32>,
    request_needed: Option<bool>,
    title: Option<String>,
) -> Result<types::MessagesExportedChatInvite, ClientError> {
    client
        .invoke(
            &functions::MessagesEditExportedChatInvite {
                revoked,
                peer: Box::new(peer),
                link,
                expire_date,
                usage_limit,
                request_needed,
                title,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn delete_exported_chat_invite(
    client: Arc<Client>,
    peer: types::InputPeer,
    link: String,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::MessagesDeleteExportedChatInvite {
                peer: Box::new(peer),
                link,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn hide_chat_join_request(
    client: Arc<Client>,
    peer: types::InputPeer,
    user: types::InputUser,
    approved: bool,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::MessagesHideChatJoinRequest {
                approved,
                peer: Box::new(peer),
                user_id: Box::new(user),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn create_basic_group(
    client: Arc<Client>,
    title: String,
    users: Vec<types::InputUser>,
    ttl_period: Option<i32>,
) -> Result<types::MessagesInvitedUsers, ClientError> {
    client
        .invoke(
            &functions::MessagesCreateChat {
                users,
                title,
                ttl_period,
            },
            Duration::from_secs(20),
        )
        .await
}

fn create_group_request(
    is_bot: bool,
    title: String,
    users: Vec<types::InputUser>,
    message_auto_delete_time: i32,
) -> Result<functions::MessagesCreateChat, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "creating a basic group requires a user session",
        ));
    }
    if title.is_empty() {
        return Err(ClientError::InvalidArgument(
            "creating a basic group requires a nonempty title",
        ));
    }
    if message_auto_delete_time < 0 {
        return Err(ClientError::InvalidArgument(
            "message auto-delete time cannot be negative",
        ));
    }
    if users
        .iter()
        .any(|user| matches!(user, types::InputUser::InputUserEmpty(_)))
    {
        return Err(ClientError::InvalidArgument(
            "creating a basic group requires concrete user references",
        ));
    }
    Ok(functions::MessagesCreateChat {
        users,
        title,
        ttl_period: (message_auto_delete_time > 0).then_some(message_auto_delete_time),
    })
}

fn cache_invited_updates(client: &Client, response: &types::MessagesInvitedUsers) {
    let types::MessagesInvitedUsers::MessagesInvitedUsers(invited) = response;
    match &*invited.updates {
        types::Updates::Updates(value) => {
            client.cache_users(&value.users);
            client.cache_chats(&value.chats);
        }
        types::Updates::UpdatesCombined(value) => {
            client.cache_users(&value.users);
            client.cache_chats(&value.chats);
        }
        _ => {}
    }
}

/// Create a new basic group from a user session. The member list may be
/// empty. `message_auto_delete_time` is in seconds; pass 0 to leave
/// automatic deletion disabled. Use `create_supergroup` for a supergroup.
/// The raw result includes invitees Telegram could not add.
pub async fn create_group(
    client: Arc<Client>,
    title: impl Into<String>,
    users: Vec<types::InputUser>,
    message_auto_delete_time: i32,
) -> Result<types::MessagesInvitedUsers, ClientError> {
    let request = create_group_request(
        client.stored().is_bot,
        title.into(),
        users,
        message_auto_delete_time,
    )?;
    let invited: types::MessagesInvitedUsers = client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await?;
    cache_invited_updates(&client, &invited);
    Ok(invited)
}

pub async fn add_chat_user(
    client: Arc<Client>,
    chat_id: i64,
    user: types::InputUser,
    forward_limit: i32,
) -> Result<types::MessagesInvitedUsers, ClientError> {
    client
        .invoke(
            &functions::MessagesAddChatUser {
                chat_id,
                user_id: Box::new(user),
                fwd_limit: forward_limit,
            },
            Duration::from_secs(20),
        )
        .await
}

fn validate_invited_users(users: &[types::InputUser]) -> Result<(), ClientError> {
    if users.is_empty() {
        return Err(ClientError::InvalidArgument(
            "adding members requires at least one user",
        ));
    }
    if users
        .iter()
        .any(|user| matches!(user, types::InputUser::InputUserEmpty(_)))
    {
        return Err(ClientError::InvalidArgument(
            "adding members requires concrete user references",
        ));
    }
    Ok(())
}

fn validate_add_members_target(
    is_bot: bool,
    peer: &types::InputPeer,
    users: &[types::InputUser],
    forward_limit: i32,
) -> Result<(), ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "adding chat members requires a user session",
        ));
    }
    validate_invited_users(users)?;
    if forward_limit < 0 {
        return Err(ClientError::InvalidArgument(
            "the member forward limit cannot be negative",
        ));
    }
    validate_chat_metadata_peer(peer)
}

fn add_chat_member_request(
    chat_id: i64,
    user: types::InputUser,
    forward_limit: i32,
) -> functions::MessagesAddChatUser {
    functions::MessagesAddChatUser {
        chat_id,
        user_id: Box::new(user),
        fwd_limit: forward_limit,
    }
}

/// Add members to a basic group, supergroup, or channel from a user session.
/// For a basic group, each user is invited with a separate request and
/// `forward_limit` controls how many recent messages they can see; it is
/// ignored for supergroups and channels, where everyone is invited in one
/// request. Returns one raw result per request, in user order. Telegram's
/// per-user errors stop the sequence, so earlier users may already have
/// been added when a later one fails.
pub async fn add_chat_members(
    client: Arc<Client>,
    peer: types::InputPeer,
    users: Vec<types::InputUser>,
    forward_limit: i32,
) -> Result<Vec<types::MessagesInvitedUsers>, ClientError> {
    validate_add_members_target(client.stored().is_bot, &peer, &users, forward_limit)?;
    match peer {
        types::InputPeer::InputPeerChat(chat) => {
            let mut results = Vec::with_capacity(users.len());
            for user in users {
                let request = add_chat_member_request(chat.chat_id, user, forward_limit);
                let invited: types::MessagesInvitedUsers = client
                    .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
                    .await?;
                cache_invited_updates(&client, &invited);
                results.push(invited);
            }
            Ok(results)
        }
        channel_peer => {
            let channel = chat_metadata_channel(&channel_peer)?;
            let request = functions::ChannelsInviteToChannel {
                channel: Box::new(channel),
                users,
            };
            let invited: types::MessagesInvitedUsers = client
                .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
                .await?;
            cache_invited_updates(&client, &invited);
            Ok(vec![invited])
        }
    }
}

pub async fn delete_chat_user(
    client: Arc<Client>,
    chat_id: i64,
    user: types::InputUser,
    revoke_history: bool,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::MessagesDeleteChatUser {
                revoke_history,
                chat_id,
                user_id: Box::new(user),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn migrate_chat(
    client: Arc<Client>,
    chat_id: i64,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::MessagesMigrateChat { chat_id },
            Duration::from_secs(20),
        )
        .await
}

fn cache_chats_response(client: &Client, response: &types::MessagesChats) {
    match response {
        types::MessagesChats::MessagesChats(value) => client.cache_chats(&value.chats),
        types::MessagesChats::MessagesChatsSlice(value) => client.cache_chats(&value.chats),
    }
}

/// List Telegram's candidate discussion groups for the current user session.
/// Basic groups in the result must be migrated separately before linking.
/// This lookup does not change group visibility or migrate any group.
pub async fn get_suitable_discussion_chats(
    client: Arc<Client>,
) -> Result<types::MessagesChats, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "listing discussion groups requires a user session",
        ));
    }
    let response = client
        .invoke_with_retry(
            &functions::ChannelsGetGroupsForDiscussion {},
            Duration::from_secs(20),
            RetryPolicy::RetrySafe,
        )
        .await?;
    cache_chats_response(&client, &response);
    Ok(response)
}

/// An explicit change to a broadcast channel's discussion group link.
#[derive(Clone, Debug)]
pub enum DiscussionGroupChange {
    /// Link a broadcast channel to a discussion supergroup.
    Link {
        broadcast: types::InputChannel,
        group: types::InputChannel,
    },
    /// Remove the link by naming the broadcast channel.
    UnlinkFromChannel(types::InputChannel),
    /// Remove the link by naming the discussion supergroup.
    UnlinkFromGroup(types::InputChannel),
}

/// Change a discussion group link from a user session. Telegram checks
/// permissions and group eligibility. This does not modify history visibility.
pub async fn set_chat_discussion_group(
    client: Arc<Client>,
    change: DiscussionGroupChange,
) -> Result<bool, ClientError> {
    let request = discussion_group_request(client.stored().is_bot, change)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

fn discussion_group_request(
    is_bot: bool,
    change: DiscussionGroupChange,
) -> Result<functions::ChannelsSetDiscussionGroup, ClientError> {
    fn concrete_id(channel: &types::InputChannel) -> Result<i64, ClientError> {
        match channel {
            types::InputChannel::InputChannel(value) => Ok(value.channel_id),
            types::InputChannel::InputChannelFromMessage(value) => Ok(value.channel_id),
            types::InputChannel::InputChannelEmpty(_) => Err(ClientError::InvalidArgument(
                "discussion group changes require concrete channel references",
            )),
        }
    }
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "changing discussion groups requires a user session",
        ));
    }
    let empty = || types::ctor::InputChannelEmpty {}.into();
    let (broadcast, group) = match change {
        DiscussionGroupChange::Link { broadcast, group } => {
            if concrete_id(&broadcast)? == concrete_id(&group)? {
                return Err(ClientError::InvalidArgument(
                    "the broadcast and discussion group must be different chats",
                ));
            }
            (broadcast, group)
        }
        DiscussionGroupChange::UnlinkFromChannel(broadcast) => {
            concrete_id(&broadcast)?;
            (broadcast, empty())
        }
        DiscussionGroupChange::UnlinkFromGroup(group) => {
            concrete_id(&group)?;
            (empty(), group)
        }
    };
    Ok(functions::ChannelsSetDiscussionGroup {
        broadcast: Box::new(broadcast),
        group: Box::new(group),
    })
}

pub async fn get_basic_chats(
    client: Arc<Client>,
    chat_ids: Vec<i64>,
) -> Result<types::MessagesChats, ClientError> {
    let response: types::MessagesChats = client
        .invoke(
            &functions::MessagesGetChats { id: chat_ids },
            Duration::from_secs(20),
        )
        .await?;
    cache_chats_response(&client, &response);
    Ok(response)
}

/// List the channels Telegram allows this user to feature on their profile.
/// This does not update the profile or check public-channel creation limits.
pub async fn get_personal_channels(
    client: Arc<Client>,
) -> Result<types::MessagesChats, ClientError> {
    let request = personal_channels_request(client.stored().is_bot)?;
    let response = client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::RetrySafe)
        .await?;
    cache_chats_response(&client, &response);
    Ok(response)
}

fn personal_channels_request(
    is_bot: bool,
) -> Result<functions::ChannelsGetAdminedPublicChannels, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "listing personal channels requires a user session",
        ));
    }
    Ok(functions::ChannelsGetAdminedPublicChannels {
        by_location: false,
        check_limit: false,
        for_personal: true,
        for_community_peer: false,
    })
}

pub async fn get_channels(
    client: Arc<Client>,
    channels: Vec<types::InputChannel>,
) -> Result<types::MessagesChats, ClientError> {
    let response: types::MessagesChats = client
        .invoke(
            &functions::ChannelsGetChannels { id: channels },
            Duration::from_secs(20),
        )
        .await?;
    cache_chats_response(&client, &response);
    Ok(response)
}

pub async fn get_full_basic_chat(
    client: Arc<Client>,
    chat_id: i64,
) -> Result<types::MessagesChatFull, ClientError> {
    client
        .invoke(
            &functions::MessagesGetFullChat { chat_id },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_full_channel(
    client: Arc<Client>,
    channel: types::InputChannel,
) -> Result<types::MessagesChatFull, ClientError> {
    client
        .invoke(
            &functions::ChannelsGetFullChannel {
                channel: Box::new(channel),
            },
            Duration::from_secs(20),
        )
        .await
}

/// Raw roster and peer records returned for a basic group.
#[derive(Clone, Debug)]
pub struct BasicChatParticipants {
    /// A forbidden roster is distinct from a visible roster with no members.
    pub participants: types::ChatParticipants,
    pub chats: Vec<types::Chat>,
    pub users: Vec<types::User>,
}

/// Fetch the roster of a basic group in one request. Pass its positive bare
/// chat ID. Telegram decides whether the full roster is available.
pub async fn get_basic_chat_participants(
    client: Arc<Client>,
    chat_id: i64,
) -> Result<BasicChatParticipants, ClientError> {
    if chat_id <= 0 {
        return Err(ClientError::InvalidArgument(
            "basic group ID must be positive",
        ));
    }
    let response = get_full_basic_chat(client.clone(), chat_id).await?;
    let roster = basic_chat_participants(response, chat_id)?;
    client.cache_chats(&roster.chats);
    client.cache_users(&roster.users);
    Ok(roster)
}

fn basic_chat_participants(
    response: types::MessagesChatFull,
    chat_id: i64,
) -> Result<BasicChatParticipants, ClientError> {
    let types::MessagesChatFull::MessagesChatFull(page) = response;
    let types::ChatFull::ChatFull(full) = *page.full_chat else {
        return Err(ClientError::UnexpectedResponse);
    };
    let roster_chat_id = match full.participants.as_ref() {
        types::ChatParticipants::ChatParticipants(roster) => roster.chat_id,
        types::ChatParticipants::ChatParticipantsForbidden(roster) => roster.chat_id,
    };
    if full.id != chat_id || roster_chat_id != chat_id {
        return Err(ClientError::UnexpectedResponse);
    }
    Ok(BasicChatParticipants {
        participants: *full.participants,
        chats: page.chats,
        users: page.users,
    })
}

/// Get Telegram's unfiltered member count for a basic group, supergroup, or
/// channel. `None` means Telegram did not expose the count. This is distinct
/// from [`get_participants_count`], which counts results of a filter.
pub async fn get_chat_members_count(
    client: Arc<Client>,
    peer: types::InputPeer,
) -> Result<Option<usize>, ClientError> {
    let chat_id = match &peer {
        types::InputPeer::InputPeerChat(value) if value.chat_id > 0 => {
            let response = get_basic_chats(client, vec![value.chat_id]).await?;
            return basic_chat_member_count(&response, value.chat_id);
        }
        types::InputPeer::InputPeerChannel(value) => value.channel_id,
        types::InputPeer::InputPeerChannelFromMessage(value) => value.channel_id,
        _ => {
            return Err(ClientError::InvalidArgument(
                "member count requires a basic group, supergroup, or channel",
            ));
        }
    };
    let channel = input_channel_from_peer(&peer)
        .filter(|_| chat_id > 0)
        .ok_or(ClientError::InvalidArgument("channel ID must be positive"))?;
    let types::MessagesChatFull::MessagesChatFull(page) =
        get_full_channel(client.clone(), channel).await?;
    let count = channel_member_count(&page.full_chat, chat_id)?;
    client.cache_chats(&page.chats);
    client.cache_users(&page.users);
    Ok(count)
}

fn basic_chat_member_count(
    response: &types::MessagesChats,
    chat_id: i64,
) -> Result<Option<usize>, ClientError> {
    let chats = match response {
        types::MessagesChats::MessagesChats(page) => &page.chats,
        types::MessagesChats::MessagesChatsSlice(page) => &page.chats,
    };
    for chat in chats {
        match chat {
            types::Chat::Chat(value) if value.id == chat_id => {
                return checked_member_count(Some(value.participants_count));
            }
            types::Chat::ChatForbidden(value) if value.id == chat_id => return Ok(None),
            types::Chat::ChatEmpty(value) if value.id == chat_id => return Ok(None),
            _ => {}
        }
    }
    Err(ClientError::UnexpectedResponse)
}

fn channel_member_count(
    full: &types::ChatFull,
    channel_id: i64,
) -> Result<Option<usize>, ClientError> {
    match full {
        types::ChatFull::ChannelFull(value) if value.id == channel_id => {
            checked_member_count(value.participants_count)
        }
        _ => Err(ClientError::UnexpectedResponse),
    }
}

fn checked_member_count(count: Option<i32>) -> Result<Option<usize>, ClientError> {
    count
        .map(usize::try_from)
        .transpose()
        .map_err(|_| ClientError::UnexpectedResponse)
}

pub async fn get_online_count(
    client: Arc<Client>,
    peer: types::InputPeer,
) -> Result<types::ChatOnlines, ClientError> {
    client
        .invoke(
            &functions::MessagesGetOnlines {
                peer: Box::new(peer),
            },
            Duration::from_secs(15),
        )
        .await
}

fn similar_channels_request(
    is_bot: bool,
    peer: &types::InputPeer,
) -> Result<functions::ChannelsGetChannelRecommendations, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "listing similar channels requires a user session",
        ));
    }
    let channel = chat_metadata_channel(peer)?;
    Ok(functions::ChannelsGetChannelRecommendations {
        channel: Some(Box::new(channel)),
    })
}

/// List channels Telegram recommends as similar to the given channel, from
/// a user session. The raw response preserves Telegram's ordering and
/// slice metadata; returned chats are cached. This does not join or rank
/// anything locally.
pub async fn get_similar_channels(
    client: Arc<Client>,
    peer: types::InputPeer,
) -> Result<types::MessagesChats, ClientError> {
    let request = similar_channels_request(client.stored().is_bot, &peer)?;
    let response: types::MessagesChats = client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::RetrySafe)
        .await?;
    cache_chats_response(&client, &response);
    Ok(response)
}

fn chat_online_count_request(
    is_bot: bool,
    peer: &types::InputPeer,
) -> Result<functions::MessagesGetOnlines, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "reading the online member count requires a user session",
        ));
    }
    validate_chat_metadata_peer(peer)?;
    Ok(functions::MessagesGetOnlines {
        peer: Box::new(peer.clone()),
    })
}

/// Get the number of members currently online in a group or supergroup,
/// from a user session. Telegram only tracks this for sufficiently small
/// groups and may return stale or zero values for large ones.
pub async fn get_chat_online_count(
    client: Arc<Client>,
    peer: types::InputPeer,
) -> Result<usize, ClientError> {
    let request = chat_online_count_request(client.stored().is_bot, &peer)?;
    let response: types::ChatOnlines = client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::RetrySafe)
        .await?;
    let types::ChatOnlines::ChatOnlines(value) = response;
    usize::try_from(value.onlines).map_err(|_| ClientError::UnexpectedResponse)
}

fn peer_settings_request(
    is_bot: bool,
    peer: types::InputPeer,
) -> Result<functions::MessagesGetPeerSettings, ClientError> {
    if is_bot || matches!(peer, types::InputPeer::InputPeerEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "chat settings require a user session and concrete peer",
        ));
    }
    Ok(functions::MessagesGetPeerSettings {
        peer: Box::new(peer),
    })
}

/// Read a chat or peer's settings from a user session: report-spam and
/// auto-archiving behavior, geo-distance, contact flags, and business
/// fields as Telegram returns them. Related users and chats are cached.
/// This does not change any setting.
pub async fn get_chat_settings(
    client: Arc<Client>,
    peer: types::InputPeer,
) -> Result<types::MessagesPeerSettings, ClientError> {
    let request = peer_settings_request(client.stored().is_bot, peer)?;
    let response: types::MessagesPeerSettings = client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::RetrySafe)
        .await?;
    let types::MessagesPeerSettings::MessagesPeerSettings(value) = &response;
    client.cache_chats(&value.chats);
    client.cache_users(&value.users);
    Ok(response)
}

/// Which account-owned chats to list with [`get_created_chats`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreatedChatsQuery {
    /// Recently inactive supergroups and channels, useful when Telegram
    /// reports `CHANNELS_TOO_MUCH`.
    Inactive,
    /// Public supergroups and channels the account administers. `by_location`
    /// selects location-based ones, `check_limit` asks Telegram whether the
    /// owned-public-chats limit was reached, and `for_personal` selects the
    /// channels eligible for the profile's personal channel.
    AdminedPublic {
        by_location: bool,
        check_limit: bool,
        for_personal: bool,
    },
}

/// Raw result of [`get_created_chats`]. Inactive chats carry last-activity
/// dates, while administered public chats are a plain chat list.
#[derive(Clone, Debug, PartialEq)]
pub enum CreatedChats {
    Inactive(types::MessagesInactiveChats),
    AdminedPublic(types::MessagesChats),
}

/// List inactive or administered public chats of the account, from a user
/// session. Related users and chats are cached; the lookup does not change
/// any membership or check anything beyond what Telegram reports.
pub async fn get_created_chats(
    client: Arc<Client>,
    query: CreatedChatsQuery,
) -> Result<CreatedChats, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "listing account-owned chats requires a user session",
        ));
    }
    match query {
        CreatedChatsQuery::Inactive => {
            let response: types::MessagesInactiveChats = client
                .invoke_with_retry(
                    &functions::ChannelsGetInactiveChannels {},
                    Duration::from_secs(20),
                    RetryPolicy::RetrySafe,
                )
                .await?;
            let types::MessagesInactiveChats::MessagesInactiveChats(value) = &response;
            client.cache_chats(&value.chats);
            client.cache_users(&value.users);
            Ok(CreatedChats::Inactive(response))
        }
        CreatedChatsQuery::AdminedPublic {
            by_location,
            check_limit,
            for_personal,
        } => {
            let response: types::MessagesChats = client
                .invoke_with_retry(
                    &functions::ChannelsGetAdminedPublicChannels {
                        by_location,
                        check_limit,
                        for_personal,
                        for_community_peer: false,
                    },
                    Duration::from_secs(20),
                    RetryPolicy::RetrySafe,
                )
                .await?;
            cache_chats_response(&client, &response);
            Ok(CreatedChats::AdminedPublic(response))
        }
    }
}

fn chat_metadata_channel(peer: &types::InputPeer) -> Result<types::InputChannel, ClientError> {
    let valid = match peer {
        types::InputPeer::InputPeerChannel(value) => value.channel_id > 0,
        types::InputPeer::InputPeerChannelFromMessage(value) => value.channel_id > 0,
        _ => false,
    };
    if !valid {
        return Err(ClientError::InvalidArgument(
            "operation requires a supergroup or channel reference",
        ));
    }
    input_channel_from_peer(peer).ok_or(ClientError::InvalidArgument(
        "operation requires a concrete channel reference",
    ))
}

fn validate_chat_metadata_peer(peer: &types::InputPeer) -> Result<(), ClientError> {
    let valid = match peer {
        types::InputPeer::InputPeerChat(value) => value.chat_id > 0,
        types::InputPeer::InputPeerChannel(value) => value.channel_id > 0,
        types::InputPeer::InputPeerChannelFromMessage(value) => value.channel_id > 0,
        _ => false,
    };
    if valid {
        Ok(())
    } else {
        Err(ClientError::InvalidArgument(
            "operation requires a basic group, supergroup, or channel",
        ))
    }
}

enum ChatTitleRequest {
    Basic(functions::MessagesEditChatTitle),
    Channel(functions::ChannelsEditTitle),
}

fn chat_title_request(
    peer: &types::InputPeer,
    title: String,
) -> Result<ChatTitleRequest, ClientError> {
    validate_chat_metadata_peer(peer)?;
    match peer {
        types::InputPeer::InputPeerChat(value) => {
            Ok(ChatTitleRequest::Basic(functions::MessagesEditChatTitle {
                chat_id: value.chat_id,
                title,
            }))
        }
        _ => Ok(ChatTitleRequest::Channel(functions::ChannelsEditTitle {
            channel: Box::new(chat_metadata_channel(peer)?),
            title,
        })),
    }
}

async fn invoke_chat_title(
    client: Arc<Client>,
    request: ChatTitleRequest,
) -> Result<types::Updates, ClientError> {
    match request {
        ChatTitleRequest::Basic(request) => {
            client
                .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
                .await
        }
        ChatTitleRequest::Channel(request) => {
            client
                .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
                .await
        }
    }
}

/// Change the title of a basic group, supergroup, or channel. Users and bots
/// can use this operation; Telegram enforces administrator rights and title
/// limits. The raw update envelope is returned without extracting the service
/// message.
pub async fn set_chat_title(
    client: Arc<Client>,
    peer: types::InputPeer,
    title: impl Into<String>,
) -> Result<types::Updates, ClientError> {
    let request = chat_title_request(&peer, title.into())?;
    invoke_chat_title(client, request).await
}

fn chat_description_request(
    peer: types::InputPeer,
    description: String,
) -> Result<functions::MessagesEditChatAbout, ClientError> {
    validate_chat_metadata_peer(&peer)?;
    Ok(functions::MessagesEditChatAbout {
        peer: Box::new(peer),
        about: description,
    })
}

/// Change the description of a basic group, supergroup, or channel. Users and
/// bots can use this operation; Telegram enforces administrator rights and
/// length limits. Mutations are not retried after an ambiguous response.
pub async fn set_chat_description(
    client: Arc<Client>,
    peer: types::InputPeer,
    description: impl Into<String>,
) -> Result<bool, ClientError> {
    let request = chat_description_request(peer, description.into())?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

fn chat_username_request(
    is_bot: bool,
    peer: &types::InputPeer,
    username: Option<String>,
) -> Result<functions::ChannelsUpdateUsername, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "changing a chat username requires a user session",
        ));
    }
    Ok(functions::ChannelsUpdateUsername {
        channel: Box::new(chat_metadata_channel(peer)?),
        username: username.unwrap_or_default(),
    })
}

/// Set or clear the public username of a supergroup or channel. Requires a
/// user session. Pass `None` or an empty string to clear it. Telegram
/// enforces ownership, availability, and username-format rules.
pub async fn set_chat_username(
    client: Arc<Client>,
    peer: types::InputPeer,
    username: Option<String>,
) -> Result<bool, ClientError> {
    let request = chat_username_request(client.stored().is_bot, &peer, username)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

/// Actions non-administrator members are allowed to perform in a group.
///
/// These fields use allow semantics, unlike Telegram's wire
/// `ChatBannedRights`, whose set bits deny actions. The default value fully
/// restricts members. `can_react_to_messages`, `can_edit_tag`, and
/// `can_manage_topics` are optional because Telegram gives them fallbacks;
/// all other permissions default to denied.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ChatPermissions {
    /// Send text messages, rich messages, contacts, invoices, locations, and venues.
    pub can_send_messages: bool,
    pub can_send_audios: bool,
    pub can_send_documents: bool,
    pub can_send_photos: bool,
    pub can_send_videos: bool,
    pub can_send_video_notes: bool,
    pub can_send_voice_notes: bool,
    /// Send polls and checklists.
    pub can_send_polls: bool,
    /// Send animations, games, stickers, widgets, and inline-bot results.
    pub can_send_other_messages: bool,
    pub can_add_web_page_previews: bool,
    /// React to messages. If omitted, this follows the explicitly supplied
    /// `can_send_messages` value, before compatibility implications are applied.
    pub can_react_to_messages: Option<bool>,
    /// Edit one's own member tag. Defaults to `can_pin_messages`.
    pub can_edit_tag: Option<bool>,
    pub can_change_info: bool,
    pub can_invite_users: bool,
    pub can_pin_messages: bool,
    /// Create forum topics. Defaults to `can_pin_messages`.
    pub can_manage_topics: Option<bool>,
}

impl ChatPermissions {
    /// Set all six granular media permissions at once. This is a convenience
    /// for the audios, documents, photos, videos, video-note, and voice-note
    /// fields; it does not add a separate permission kind.
    pub fn with_media_messages(mut self, allowed: bool) -> Self {
        self.can_send_audios = allowed;
        self.can_send_documents = allowed;
        self.can_send_photos = allowed;
        self.can_send_videos = allowed;
        self.can_send_video_notes = allowed;
        self.can_send_voice_notes = allowed;
        self
    }

    fn banned_rights(self, independent: bool) -> types::ChatBannedRights {
        self.banned_rights_until(independent, 0)
    }

    fn banned_rights_until(
        self,
        independent: bool,
        until_date: i32,
    ) -> types::ChatBannedRights {
        let mut can_send_messages = self.can_send_messages;
        let mut can_send_audios = self.can_send_audios;
        let mut can_send_documents = self.can_send_documents;
        let mut can_send_photos = self.can_send_photos;
        let mut can_send_videos = self.can_send_videos;
        let mut can_send_video_notes = self.can_send_video_notes;
        let mut can_send_voice_notes = self.can_send_voice_notes;

        let all_media_allowed = can_send_audios
            && can_send_documents
            && can_send_photos
            && can_send_videos
            && can_send_video_notes
            && can_send_voice_notes;
        if !independent && all_media_allowed {
            can_send_messages = true;
        }
        if !independent && (self.can_send_other_messages || self.can_add_web_page_previews) {
            can_send_messages = true;
            can_send_audios = true;
            can_send_documents = true;
            can_send_photos = true;
            can_send_videos = true;
            can_send_video_notes = true;
            can_send_voice_notes = true;
        }
        if !independent && self.can_send_polls {
            can_send_messages = true;
        }

        let can_react = self.can_react_to_messages.unwrap_or(self.can_send_messages);
        let can_edit_tag = self.can_edit_tag.unwrap_or(self.can_pin_messages);
        let can_manage_topics = self.can_manage_topics.unwrap_or(self.can_pin_messages);
        types::ctor::ChatBannedRights {
            view_messages: false,
            send_messages: false,
            send_media: false,
            send_stickers: !self.can_send_other_messages,
            send_gifs: !self.can_send_other_messages,
            send_games: !self.can_send_other_messages,
            send_inline: !self.can_send_other_messages,
            embed_links: !self.can_add_web_page_previews,
            send_polls: !self.can_send_polls,
            change_info: !self.can_change_info,
            invite_users: !self.can_invite_users,
            pin_messages: !self.can_pin_messages,
            manage_topics: !can_manage_topics,
            send_photos: !can_send_photos,
            send_videos: !can_send_videos,
            send_roundvideos: !can_send_video_notes,
            send_audios: !can_send_audios,
            send_voices: !can_send_voice_notes,
            send_docs: !can_send_documents,
            send_plain: !can_send_messages,
            edit_rank: !can_edit_tag,
            send_reactions: !can_react,
            manage_linked_peers: false,
            until_date,
        }
        .into()
    }
}

fn chat_permissions_request(
    peer: types::InputPeer,
    permissions: ChatPermissions,
    use_independent_chat_permissions: bool,
) -> Result<functions::MessagesEditChatDefaultBannedRights, ClientError> {
    validate_chat_metadata_peer(&peer)?;
    Ok(functions::MessagesEditChatDefaultBannedRights {
        peer: Box::new(peer),
        banned_rights: Box::new(permissions.banned_rights(use_independent_chat_permissions)),
    })
}

/// Set default permissions for non-administrator members of a basic group or
/// supergroup. Users and bots can use this operation; Telegram requires the
/// appropriate administrator right. When `use_independent_chat_permissions`
/// is false, full media permission, other messages, and web previews imply
/// message permission; other messages and web previews also imply media
/// permissions, and polls imply message permission. The conversion uses
/// Telegram's modern granular wire flags rather than the legacy broad
/// `send_messages` and `send_media` flags. The raw update envelope is returned.
pub async fn set_chat_permissions(
    client: Arc<Client>,
    peer: types::InputPeer,
    permissions: ChatPermissions,
    use_independent_chat_permissions: bool,
) -> Result<types::Updates, ClientError> {
    let request = chat_permissions_request(peer, permissions, use_independent_chat_permissions)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

/// Options for removing or banning a chat member.
///
/// `until_timestamp` is a Unix timestamp. Telegram treats bans whose
/// remaining duration is under 30 seconds or over 366 days as permanent;
/// zero is the conventional permanent value. `revoke_messages` applies only
/// when removing a member from a basic group; Telegram determines history
/// deletion for supergroups and channels.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BanChatMemberOptions {
    pub until_timestamp: i32,
    pub revoke_messages: bool,
}

fn validate_member_participant(participant: &types::InputPeer) -> Result<(), ClientError> {
    let valid = match participant {
        types::InputPeer::InputPeerSelf(_) => true,
        types::InputPeer::InputPeerUser(value) => value.user_id > 0,
        types::InputPeer::InputPeerUserFromMessage(value) => value.user_id > 0,
        types::InputPeer::InputPeerChannel(value) => value.channel_id > 0,
        types::InputPeer::InputPeerChannelFromMessage(value) => value.channel_id > 0,
        _ => false,
    };
    if valid {
        Ok(())
    } else {
        Err(ClientError::InvalidArgument(
            "member operation requires a concrete user or channel participant",
        ))
    }
}

fn input_user_from_member_peer(
    participant: &types::InputPeer,
) -> Result<types::InputUser, ClientError> {
    match participant {
        types::InputPeer::InputPeerSelf(_) => Ok(types::ctor::InputUserSelf {}.into()),
        types::InputPeer::InputPeerUser(value) => Ok(types::ctor::InputUser {
            user_id: value.user_id,
            access_hash: value.access_hash,
        }
        .into()),
        types::InputPeer::InputPeerUserFromMessage(value) => {
            Ok(types::ctor::InputUserFromMessage {
                peer: value.peer.clone(),
                msg_id: value.msg_id,
                user_id: value.user_id,
            }
            .into())
        }
        _ => Err(ClientError::InvalidArgument(
            "operation requires a user participant",
        )),
    }
}

enum BanChatMemberRequest {
    Basic(functions::MessagesDeleteChatUser),
    Channel(functions::ChannelsEditBanned),
}

fn ban_chat_member_request(
    peer: types::InputPeer,
    participant: types::InputPeer,
    options: BanChatMemberOptions,
) -> Result<BanChatMemberRequest, ClientError> {
    validate_member_participant(&participant)?;
    match &peer {
        types::InputPeer::InputPeerChat(value) if value.chat_id > 0 => {
            let user_id = input_user_from_member_peer(&participant)?;
            Ok(BanChatMemberRequest::Basic(
                functions::MessagesDeleteChatUser {
                    revoke_history: options.revoke_messages,
                    chat_id: value.chat_id,
                    user_id: Box::new(user_id),
                },
            ))
        }
        types::InputPeer::InputPeerChannel(_)
        | types::InputPeer::InputPeerChannelFromMessage(_) => {
            let channel = chat_metadata_channel(&peer)?;
            Ok(BanChatMemberRequest::Channel(
                functions::ChannelsEditBanned {
                    channel: Box::new(channel),
                    participant: Box::new(participant),
                    banned_rights: Box::new(banned_rights_with_until(
                        true,
                        options.until_timestamp,
                    )),
                },
            ))
        }
        _ => Err(ClientError::InvalidArgument(
            "banning requires a basic group, supergroup, or channel",
        )),
    }
}

async fn invoke_ban_chat_member(
    client: Arc<Client>,
    request: BanChatMemberRequest,
) -> Result<types::Updates, ClientError> {
    match request {
        BanChatMemberRequest::Basic(request) => {
            client
                .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
                .await
        }
        BanChatMemberRequest::Channel(request) => {
            client
                .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
                .await
        }
    }
}

/// Ban or remove a member. Basic groups use member removal, while
/// supergroups and channels use banned rights with `view_messages` denied.
/// Users and bots can call this where Telegram grants administrator rights.
/// The raw update envelope is returned without extracting the service message.
pub async fn ban_chat_member(
    client: Arc<Client>,
    peer: types::InputPeer,
    participant: types::InputPeer,
    options: BanChatMemberOptions,
) -> Result<types::Updates, ClientError> {
    let request = ban_chat_member_request(peer, participant, options)?;
    invoke_ban_chat_member(client, request).await
}

fn unban_chat_member_request(
    peer: types::InputPeer,
    participant: types::InputPeer,
) -> Result<functions::ChannelsEditBanned, ClientError> {
    validate_member_participant(&participant)?;
    let channel = chat_metadata_channel(&peer)?;
    Ok(functions::ChannelsEditBanned {
        channel: Box::new(channel),
        participant: Box::new(participant),
        banned_rights: Box::new(banned_rights(false)),
    })
}

/// Remove a ban in a supergroup or channel without adding the participant
/// back. Users and bots can call this where Telegram grants administrator
/// rights. The raw update envelope is returned.
pub async fn unban_chat_member(
    client: Arc<Client>,
    peer: types::InputPeer,
    participant: types::InputPeer,
) -> Result<types::Updates, ClientError> {
    let request = unban_chat_member_request(peer, participant)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

fn restrict_chat_member_request(
    peer: types::InputPeer,
    participant: types::InputPeer,
    permissions: ChatPermissions,
    use_independent_chat_permissions: bool,
    until_timestamp: i32,
) -> Result<functions::ChannelsEditBanned, ClientError> {
    validate_member_participant(&participant)?;
    let channel = chat_metadata_channel(&peer)?;
    Ok(functions::ChannelsEditBanned {
        channel: Box::new(channel),
        participant: Box::new(participant),
        banned_rights: Box::new(
            permissions.banned_rights_until(use_independent_chat_permissions, until_timestamp),
        ),
    })
}

/// Restrict one member of a supergroup with typed allow-semantics
/// permissions. Pass a fully enabled `ChatPermissions` value to lift
/// restrictions. Users and bots can call this where Telegram grants
/// administrator rights. The raw update envelope is returned.
pub async fn restrict_chat_member(
    client: Arc<Client>,
    peer: types::InputPeer,
    participant: types::InputPeer,
    permissions: ChatPermissions,
    use_independent_chat_permissions: bool,
    until_timestamp: i32,
) -> Result<types::Updates, ClientError> {
    let request = restrict_chat_member_request(
        peer,
        participant,
        permissions,
        use_independent_chat_permissions,
        until_timestamp,
    )?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

/// Privileged actions an administrator can perform in a supergroup or channel.
///
/// The default matches PyroBlack: only `can_manage_chat` is enabled, which
/// keeps the member an administrator without granting another specific
/// privilege. Use [`ChatPrivileges::none`] when demoting a member.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChatPrivileges {
    pub is_anonymous: bool,
    pub can_manage_chat: bool,
    pub can_delete_messages: bool,
    pub can_manage_video_chats: bool,
    pub can_restrict_members: bool,
    pub can_promote_members: bool,
    pub can_change_info: bool,
    pub can_invite_users: bool,
    /// Post messages in a broadcast channel.
    pub can_post_messages: bool,
    /// Edit other administrators' channel posts.
    pub can_edit_messages: bool,
    pub can_pin_messages: bool,
    pub can_post_stories: bool,
    pub can_edit_stories: bool,
    pub can_delete_stories: bool,
    pub can_manage_topics: bool,
    pub can_manage_direct_messages: bool,
    pub can_manage_tags: bool,
}

impl Default for ChatPrivileges {
    fn default() -> Self {
        Self {
            is_anonymous: false,
            can_manage_chat: true,
            can_delete_messages: false,
            can_manage_video_chats: false,
            can_restrict_members: false,
            can_promote_members: false,
            can_change_info: false,
            can_invite_users: false,
            can_post_messages: false,
            can_edit_messages: false,
            can_pin_messages: false,
            can_post_stories: false,
            can_edit_stories: false,
            can_delete_stories: false,
            can_manage_topics: false,
            can_manage_direct_messages: false,
            can_manage_tags: false,
        }
    }
}

impl ChatPrivileges {
    /// Return a value with every privilege disabled, suitable for demotion.
    pub fn none() -> Self {
        Self {
            can_manage_chat: false,
            ..Self::default()
        }
    }

    fn admin_rights(self) -> types::ChatAdminRights {
        types::ctor::ChatAdminRights {
            change_info: self.can_change_info,
            post_messages: self.can_post_messages,
            edit_messages: self.can_edit_messages,
            delete_messages: self.can_delete_messages,
            ban_users: self.can_restrict_members,
            invite_users: self.can_invite_users,
            pin_messages: self.can_pin_messages,
            add_admins: self.can_promote_members,
            anonymous: self.is_anonymous,
            manage_call: self.can_manage_video_chats,
            other: self.can_manage_chat,
            manage_topics: self.can_manage_topics,
            post_stories: self.can_post_stories,
            edit_stories: self.can_edit_stories,
            delete_stories: self.can_delete_stories,
            manage_direct_messages: self.can_manage_direct_messages,
            manage_ranks: self.can_manage_tags,
            manage_linked_peers: false,
            manage_welcome_messages: false,
        }
        .into()
    }
}

fn edit_admin_request(
    channel: types::InputChannel,
    user: types::InputUser,
    admin_rights: types::ChatAdminRights,
    rank: Option<String>,
) -> functions::ChannelsEditAdmin {
    functions::ChannelsEditAdmin {
        channel: Box::new(channel),
        user_id: Box::new(user),
        admin_rights: Box::new(admin_rights),
        rank,
    }
}

fn existing_admin_rank(participant: &types::ChannelParticipant) -> String {
    match participant {
        types::ChannelParticipant::ChannelParticipantAdmin(value) => {
            value.rank.clone().unwrap_or_default()
        }
        _ => String::new(),
    }
}

fn admin_rights_for_title(
    participant: &types::ChannelParticipant,
) -> Result<types::ChatAdminRights, ClientError> {
    match participant {
        types::ChannelParticipant::ChannelParticipantCreator(_) => {
            Ok(ChatPrivileges::none().admin_rights())
        }
        types::ChannelParticipant::ChannelParticipantAdmin(value) => {
            Ok(value.admin_rights.as_ref().clone())
        }
        _ => Err(ClientError::InvalidArgument(
            "custom administrator titles require an owner or administrator",
        )),
    }
}

/// Promote or demote a member of a supergroup or channel with typed
/// privileges. The helper first reads the participant and preserves an
/// existing administrator title; that lookup error is returned rather than
/// silently discarding the title. Users and bots can call this where Telegram
/// grants administrator rights. The raw update envelope is returned.
pub async fn promote_chat_member(
    client: Arc<Client>,
    peer: types::InputPeer,
    participant: types::InputPeer,
    privileges: ChatPrivileges,
) -> Result<types::Updates, ClientError> {
    validate_member_participant(&participant)?;
    let channel = chat_metadata_channel(&peer)?;
    let user = input_user_from_member_peer(&participant)?;
    let existing = get_participant(client.clone(), channel.clone(), participant).await?;
    let rank = existing_admin_rank(&existing);
    let request = edit_admin_request(channel, user, privileges.admin_rights(), Some(rank));
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

/// Set or clear an administrator's custom title. The current administrator
/// rights are preserved; pass an empty title to clear it. Users and bots can
/// call this where Telegram grants the required administrator rights. The raw
/// update envelope is returned.
pub async fn set_administrator_title(
    client: Arc<Client>,
    peer: types::InputPeer,
    participant: types::InputPeer,
    title: impl Into<String>,
) -> Result<types::Updates, ClientError> {
    validate_member_participant(&participant)?;
    let channel = chat_metadata_channel(&peer)?;
    let user = input_user_from_member_peer(&participant)?;
    let existing = get_participant(client.clone(), channel.clone(), participant).await?;
    let admin_rights = admin_rights_for_title(&existing)?;
    let request = edit_admin_request(channel, user, admin_rights, Some(title.into()));
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

fn new_owner_input_user(participant: &types::InputPeer) -> Result<types::InputUser, ClientError> {
    match participant {
        types::InputPeer::InputPeerUser(value) if value.user_id > 0 => Ok(types::ctor::InputUser {
            user_id: value.user_id,
            access_hash: value.access_hash,
        }
        .into()),
        types::InputPeer::InputPeerUserFromMessage(value) if value.user_id > 0 => {
            Ok(types::ctor::InputUserFromMessage {
                peer: value.peer.clone(),
                msg_id: value.msg_id,
                user_id: value.user_id,
            }
            .into())
        }
        _ => Err(ClientError::InvalidArgument(
            "new owner must be a concrete user other than the current account",
        )),
    }
}

fn transfer_chat_ownership_request(
    peer: types::InputPeer,
    user: types::InputUser,
    password: types::InputCheckPasswordSRP,
) -> Result<functions::MessagesEditChatCreator, ClientError> {
    validate_chat_metadata_peer(&peer)?;
    Ok(functions::MessagesEditChatCreator {
        peer: Box::new(peer),
        user_id: Box::new(user),
        password: Box::new(password),
    })
}

/// Transfer ownership of a basic group, supergroup, or channel to another
/// user. This user-only operation fetches the current 2FA password state,
/// computes the SRP password check locally, and then uses Telegram's modern
/// `messages.editChatCreator` method. Telegram enforces ownership, mutual
/// contact, password freshness, session freshness, and new-owner eligibility.
/// The raw update envelope is returned.
pub async fn transfer_chat_ownership(
    client: Arc<Client>,
    peer: types::InputPeer,
    new_owner: types::InputPeer,
    password: &str,
) -> Result<types::Updates, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "ownership transfer requires a user session",
        ));
    }
    validate_chat_metadata_peer(&peer)?;
    let user = new_owner_input_user(&new_owner)?;
    let password_state = crate::methods::account::get_password(client.clone()).await?;
    let types::AccountPassword::AccountPassword(password_state) = password_state;
    let check = crate::password::compute_password_check(&password_state, password)?;
    let request = transfer_chat_ownership_request(peer, user, check)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

fn validate_user_participant(participant: &types::InputPeer) -> Result<(), ClientError> {
    let valid = match participant {
        types::InputPeer::InputPeerSelf(_) => true,
        types::InputPeer::InputPeerUser(value) => value.user_id > 0,
        types::InputPeer::InputPeerUserFromMessage(value) => value.user_id > 0,
        _ => false,
    };
    if valid {
        Ok(())
    } else {
        Err(ClientError::InvalidArgument(
            "member tag operation requires a user participant",
        ))
    }
}

fn chat_member_tag_request(
    peer: types::InputPeer,
    participant: types::InputPeer,
    tag: String,
) -> Result<functions::MessagesEditChatParticipantRank, ClientError> {
    validate_chat_metadata_peer(&peer)?;
    validate_user_participant(&participant)?;
    Ok(functions::MessagesEditChatParticipantRank {
        peer: Box::new(peer),
        participant: Box::new(participant),
        rank: tag,
    })
}

/// Set or clear a regular member's tag in a basic group or supergroup. Pass
/// an empty tag to clear it. Users and bots can call this where Telegram
/// grants the `can_manage_tags` administrator right. The raw update envelope
/// is returned.
pub async fn set_chat_member_tag(
    client: Arc<Client>,
    peer: types::InputPeer,
    participant: types::InputPeer,
    tag: impl Into<String>,
) -> Result<types::Updates, ClientError> {
    let request = chat_member_tag_request(peer, participant, tag.into())?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

pub async fn edit_channel_title(
    client: Arc<Client>,
    channel: types::InputChannel,
    title: String,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::ChannelsEditTitle {
                channel: Box::new(channel),
                title,
            },
            Duration::from_secs(20),
        )
        .await
}

/// Set the accent palette and background pattern of a channel or supergroup.
/// `color_id` is a Telegram palette ID, not RGB; `None` uses the default.
/// Supergroups support only profile palettes. Telegram checks the chat kind,
/// permissions, and boost level. This requires a user session.
pub async fn update_color(
    client: Arc<Client>,
    channel: types::InputChannel,
    target: AccentColorTarget,
    color_id: Option<i32>,
    background_emoji_id: Option<i64>,
) -> Result<types::Updates, ClientError> {
    let request = channel_color_request(
        client.stored().is_bot,
        channel,
        target,
        color_id,
        background_emoji_id,
    )?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

fn channel_color_request(
    is_bot: bool,
    channel: types::InputChannel,
    target: AccentColorTarget,
    color_id: Option<i32>,
    background_emoji_id: Option<i64>,
) -> Result<functions::ChannelsUpdateColor, ClientError> {
    if is_bot || matches!(channel, types::InputChannel::InputChannelEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "changing channel accent colors requires a user session and concrete channel",
        ));
    }
    Ok(functions::ChannelsUpdateColor {
        for_profile: target == AccentColorTarget::Profile,
        channel: Box::new(channel),
        color: color_id,
        background_emoji_id,
    })
}

/// Choose the first tab shown on a channel's profile. Requires a user
/// session. Telegram enforces permissions and tab availability.
pub async fn set_main_profile_tab(
    client: Arc<Client>,
    channel: types::InputChannel,
    tab: types::ProfileTab,
) -> Result<bool, ClientError> {
    let request = channel_profile_tab_request(client.stored().is_bot, channel, tab)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

fn channel_profile_tab_request(
    is_bot: bool,
    channel: types::InputChannel,
    tab: types::ProfileTab,
) -> Result<functions::ChannelsSetMainProfileTab, ClientError> {
    if is_bot || matches!(channel, types::InputChannel::InputChannelEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "changing the main channel profile tab requires a user session and a concrete channel",
        ));
    }
    Ok(functions::ChannelsSetMainProfileTab {
        channel: Box::new(channel),
        tab: Box::new(tab),
    })
}

pub async fn update_channel_username(
    client: Arc<Client>,
    channel: types::InputChannel,
    username: String,
) -> Result<bool, ClientError> {
    if client.stored().is_bot || matches!(channel, types::InputChannel::InputChannelEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "changing a chat username requires a user session and concrete channel",
        ));
    }
    client
        .invoke_with_retry(
            &functions::ChannelsUpdateUsername {
                channel: Box::new(channel),
                username,
            },
            Duration::from_secs(20),
            RetryPolicy::Never,
        )
        .await
}

pub async fn create_basic_chat(
    client: Arc<Client>,
    title: String,
    users: Vec<types::InputUser>,
) -> Result<Option<i64>, ClientError> {
    let invited: types::MessagesInvitedUsers = client
        .invoke(
            &functions::MessagesCreateChat {
                users,
                title,
                ttl_period: None,
            },
            Duration::from_secs(20),
        )
        .await?;
    let types::MessagesInvitedUsers::MessagesInvitedUsers(invited) = invited;
    let updates = *invited.updates;
    let chats = match &updates {
        types::Updates::Updates(value) => {
            client.cache_users(&value.users);
            &value.chats
        }
        types::Updates::UpdatesCombined(value) => {
            client.cache_users(&value.users);
            &value.chats
        }
        _ => return Ok(None),
    };
    client.cache_chats(chats);
    Ok(chats.iter().find_map(|chat| match chat {
        types::Chat::Chat(value) => Some(value.id),
        _ => None,
    }))
}

/// Which pending join requests to list. Telegram does not allow a search
/// query and an invite link together.
#[derive(Clone, Debug, Default)]
pub enum JoinRequestFilter {
    #[default]
    All,
    Search(String),
    InviteLink(String),
}

#[derive(Clone, Copy)]
enum JoinRequestPosition {
    Active,
    Done,
    Stalled,
}

/// Lazy listing of pending join requests from a user session. Telegram
/// decides whether the account has access. Concurrent changes to requests
/// can affect the contents of later pages.
pub struct ChatJoinRequestsPager {
    client: Arc<Client>,
    request: functions::MessagesGetChatInviteImporters,
    position: JoinRequestPosition,
    seen: HashSet<(i32, i64)>,
}

impl ChatJoinRequestsPager {
    /// Start at the first page. The page size must be between 1 and 100.
    /// Construction makes no requests.
    pub fn new(
        client: Arc<Client>,
        peer: types::InputPeer,
        filter: JoinRequestFilter,
        page_size: i32,
    ) -> Result<Self, ClientError> {
        let request = join_requests_request(client.stored().is_bot, peer, filter, page_size)?;
        Ok(Self {
            client,
            request,
            position: JoinRequestPosition::Active,
            seen: HashSet::new(),
        })
    }

    /// Fetch the next raw page. An empty page ends the scan. If a page has no
    /// usable continuation or repeats a cursor, it is still returned, but the
    /// following call fails instead of silently skipping requests or looping.
    pub async fn next_page(
        &mut self,
    ) -> Result<Option<types::ctor::MessagesChatInviteImporters>, ClientError> {
        match self.position {
            JoinRequestPosition::Active => {}
            JoinRequestPosition::Done => return Ok(None),
            JoinRequestPosition::Stalled => return Err(ClientError::UnexpectedResponse),
        }
        let types::MessagesChatInviteImporters::MessagesChatInviteImporters(page) = self
            .client
            .invoke_with_retry(
                &self.request,
                Duration::from_secs(20),
                RetryPolicy::RetrySafe,
            )
            .await?;
        self.client.cache_users(&page.users);
        let Some(types::ChatInviteImporter::ChatInviteImporter(last)) = page.importers.last()
        else {
            self.position = JoinRequestPosition::Done;
            return Ok(None);
        };
        if let Some(((date, _), user)) = join_request_offset(last, &mut self.seen, |id| {
            page.users
                .iter()
                .find_map(|user| match user {
                    types::User::User(user) if user.id == id && !user.min => user.access_hash,
                    _ => None,
                })
                .or_else(
                    || match self.client.input_peer_of_kind(PeerKind::User, id) {
                        Some(types::InputPeer::InputPeerUser(user)) => Some(user.access_hash),
                        _ => None,
                    },
                )
        }) {
            self.request.offset_date = date;
            *self.request.offset_user = user;
        } else {
            self.position = JoinRequestPosition::Stalled;
        }
        Ok(Some(page))
    }
}

fn join_requests_request(
    is_bot: bool,
    peer: types::InputPeer,
    filter: JoinRequestFilter,
    page_size: i32,
) -> Result<functions::MessagesGetChatInviteImporters, ClientError> {
    if is_bot
        || !matches!(
            peer,
            types::InputPeer::InputPeerChat(_)
                | types::InputPeer::InputPeerChannel(_)
                | types::InputPeer::InputPeerChannelFromMessage(_)
        )
    {
        return Err(ClientError::InvalidArgument(
            "listing join requests requires a user session and a group or channel",
        ));
    }
    if !(1..=100).contains(&page_size) {
        return Err(ClientError::InvalidArgument(
            "join request page size must be between 1 and 100",
        ));
    }
    let (link, q) = match filter {
        JoinRequestFilter::All => (None, None),
        JoinRequestFilter::Search(query) => (None, (!query.is_empty()).then_some(query)),
        JoinRequestFilter::InviteLink(link) if !link.trim().is_empty() => (Some(link), None),
        JoinRequestFilter::InviteLink(_) => {
            return Err(ClientError::InvalidArgument(
                "invite link must not be blank",
            ));
        }
    };
    Ok(functions::MessagesGetChatInviteImporters {
        requested: true,
        subscription_expired: false,
        peer: Box::new(peer),
        link,
        q,
        offset_date: 0,
        offset_user: Box::new(types::ctor::InputUserEmpty {}.into()),
        limit: page_size,
    })
}

fn join_request_offset(
    last: &types::ctor::ChatInviteImporter,
    seen: &mut HashSet<(i32, i64)>,
    hash: impl FnOnce(i64) -> Option<i64>,
) -> Option<((i32, i64), types::InputUser)> {
    let key = (last.date, last.user_id);
    if last.date <= 0 || last.user_id <= 0 || seen.contains(&key) {
        return None;
    }
    let access_hash = hash(last.user_id)?;
    seen.insert(key);
    Some((
        key,
        types::ctor::InputUser {
            user_id: last.user_id,
            access_hash,
        }
        .into(),
    ))
}

pub async fn approve_chat_join_request(
    client: Arc<Client>,
    peer: types::InputPeer,
    user: types::InputUser,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::MessagesHideChatJoinRequest {
                approved: true,
                peer: Box::new(peer),
                user_id: Box::new(user),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn decline_chat_join_request(
    client: Arc<Client>,
    peer: types::InputPeer,
    user: types::InputUser,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::MessagesHideChatJoinRequest {
                approved: false,
                peer: Box::new(peer),
                user_id: Box::new(user),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn approve_all_chat_join_requests(
    client: Arc<Client>,
    peer: types::InputPeer,
    link: Option<String>,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::MessagesHideAllChatJoinRequests {
                approved: true,
                peer: Box::new(peer),
                link,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn decline_all_chat_join_requests(
    client: Arc<Client>,
    peer: types::InputPeer,
    link: Option<String>,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::MessagesHideAllChatJoinRequests {
                approved: false,
                peer: Box::new(peer),
                link,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn create_chat_invite_link(
    client: Arc<Client>,
    peer: types::InputPeer,
    expire_date: Option<i32>,
    usage_limit: Option<i32>,
    title: Option<String>,
    request_needed: bool,
) -> Result<types::ExportedChatInvite, ClientError> {
    client
        .invoke(
            &functions::MessagesExportChatInvite {
                legacy_revoke_permanent: false,
                request_needed,
                peer: Box::new(peer),
                expire_date,
                usage_limit,
                title,
                subscription_pricing: None,
            },
            Duration::from_secs(20),
        )
        .await
}

#[allow(clippy::too_many_arguments)]
pub async fn edit_chat_invite_link(
    client: Arc<Client>,
    peer: types::InputPeer,
    link: impl Into<String>,
    expire_date: Option<i32>,
    usage_limit: Option<i32>,
    title: Option<String>,
    request_needed: Option<bool>,
    revoked: bool,
) -> Result<types::MessagesExportedChatInvite, ClientError> {
    client
        .invoke(
            &functions::MessagesEditExportedChatInvite {
                revoked,
                peer: Box::new(peer),
                link: link.into(),
                expire_date,
                usage_limit,
                request_needed,
                title,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn delete_chat_invite_link(
    client: Arc<Client>,
    peer: types::InputPeer,
    link: impl Into<String>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::MessagesDeleteExportedChatInvite {
                peer: Box::new(peer),
                link: link.into(),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_chat_invite_link(
    client: Arc<Client>,
    peer: types::InputPeer,
    link: impl Into<String>,
) -> Result<types::MessagesExportedChatInvite, ClientError> {
    client
        .invoke(
            &functions::MessagesGetExportedChatInvite {
                peer: Box::new(peer),
                link: link.into(),
            },
            Duration::from_secs(20),
        )
        .await
}

fn validate_invite_link_target(peer: &types::InputPeer, link: &str) -> Result<(), ClientError> {
    validate_chat_metadata_peer(peer)?;
    if link.is_empty() {
        return Err(ClientError::InvalidArgument(
            "invite link operations require a nonempty link",
        ));
    }
    Ok(())
}

/// Revoke an invite link, returning Telegram's raw result. When the revoked
/// link was the primary one, the result is `ExportedChatInviteReplaced` and
/// carries the replacement Telegram generated. Users and bots can call this
/// with administrator rights; the mutation is not retried.
pub async fn revoke_chat_invite_link(
    client: Arc<Client>,
    peer: types::InputPeer,
    link: impl Into<String>,
) -> Result<types::MessagesExportedChatInvite, ClientError> {
    let link = link.into();
    validate_invite_link_target(&peer, &link)?;
    client
        .invoke_with_retry(
            &functions::MessagesEditExportedChatInvite {
                revoked: true,
                peer: Box::new(peer),
                link,
                expire_date: None,
                usage_limit: None,
                request_needed: None,
                title: None,
            },
            Duration::from_secs(20),
            RetryPolicy::Never,
        )
        .await
}

fn delete_admin_invite_links_request(
    is_bot: bool,
    peer: &types::InputPeer,
    admin: types::InputUser,
) -> Result<functions::MessagesDeleteRevokedExportedChatInvites, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "deleting an administrator's revoked invite links requires a user session",
        ));
    }
    validate_chat_metadata_peer(peer)?;
    if matches!(
        admin,
        types::InputUser::InputUserEmpty(_) | types::InputUser::InputUserSelf(_)
    ) {
        return Err(ClientError::InvalidArgument(
            "deleting revoked invite links requires an explicit administrator",
        ));
    }
    Ok(functions::MessagesDeleteRevokedExportedChatInvites {
        peer: Box::new(peer.clone()),
        admin_id: Box::new(admin),
    })
}

/// Delete every revoked invite link created by one administrator, from a
/// user session with owner-level rights. Active links are unaffected. The
/// mutation is not retried.
pub async fn delete_chat_admin_invite_links(
    client: Arc<Client>,
    peer: types::InputPeer,
    admin: types::InputUser,
) -> Result<bool, ClientError> {
    let request = delete_admin_invite_links_request(client.stored().is_bot, &peer, admin)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

/// List the administrators who have created invite links in a chat, from a
/// user session. Raw admin IDs are preserved and related users are cached.
pub async fn get_chat_admins_with_invite_links(
    client: Arc<Client>,
    peer: types::InputPeer,
) -> Result<types::MessagesChatAdminsWithInvites, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "listing administrators with invite links requires a user session",
        ));
    }
    validate_chat_metadata_peer(&peer)?;
    let response: types::MessagesChatAdminsWithInvites = client
        .invoke_with_retry(
            &functions::MessagesGetAdminsWithInvites {
                peer: Box::new(peer),
            },
            Duration::from_secs(20),
            RetryPolicy::RetrySafe,
        )
        .await?;
    let types::MessagesChatAdminsWithInvites::MessagesChatAdminsWithInvites(value) = &response;
    client.cache_users(&value.users);
    Ok(response)
}

/// Query parameters for one page of an administrator's invite links.
/// `offset_date` and `offset_link` form Telegram's composite cursor: copy
/// both from the last invite of the previous page, or pass `None` for the
/// first page.
#[derive(Clone, Debug)]
pub struct AdminInviteLinksQuery {
    pub admin: types::InputUser,
    /// List revoked links instead of active ones.
    pub revoked: bool,
    pub offset_date: Option<i32>,
    pub offset_link: Option<String>,
    /// Page size from 1 to 100.
    pub limit: i32,
}

fn admin_invite_links_request(
    is_bot: bool,
    peer: &types::InputPeer,
    query: &AdminInviteLinksQuery,
) -> Result<functions::MessagesGetExportedChatInvites, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "listing an administrator's invite links requires a user session",
        ));
    }
    validate_chat_metadata_peer(peer)?;
    if matches!(query.admin, types::InputUser::InputUserEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "listing invite links requires a concrete administrator",
        ));
    }
    if !(1..=100).contains(&query.limit) {
        return Err(ClientError::InvalidArgument(
            "invite link pages are limited to 1-100 entries",
        ));
    }
    if query.offset_date.is_some() != query.offset_link.is_some() {
        return Err(ClientError::InvalidArgument(
            "the invite link cursor needs both the date and the link",
        ));
    }
    Ok(functions::MessagesGetExportedChatInvites {
        revoked: query.revoked,
        peer: Box::new(peer.clone()),
        admin_id: Box::new(query.admin.clone()),
        offset_date: query.offset_date,
        offset_link: query.offset_link.clone(),
        limit: query.limit,
    })
}

/// Fetch one raw page of invite links created by an administrator, from a
/// user session. Owners can list everyone's links; other administrators can
/// only list their own. The page preserves Telegram's count and users.
/// Continue pagination by copying `date` and `link` from the page's last
/// invite into the next query.
pub async fn get_chat_admin_invite_links_page(
    client: Arc<Client>,
    peer: types::InputPeer,
    query: AdminInviteLinksQuery,
) -> Result<types::MessagesExportedChatInvites, ClientError> {
    let request = admin_invite_links_request(client.stored().is_bot, &peer, &query)?;
    let response: types::MessagesExportedChatInvites = client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::RetrySafe)
        .await?;
    let types::MessagesExportedChatInvites::MessagesExportedChatInvites(value) = &response;
    client.cache_users(&value.users);
    Ok(response)
}

/// Count an administrator's active or revoked invite links without scanning
/// pages, using Telegram's server-reported total.
pub async fn get_chat_admin_invite_links_count(
    client: Arc<Client>,
    peer: types::InputPeer,
    admin: types::InputUser,
    revoked: bool,
) -> Result<usize, ClientError> {
    let query = AdminInviteLinksQuery {
        admin,
        revoked,
        offset_date: None,
        offset_link: None,
        limit: 1,
    };
    let page = get_chat_admin_invite_links_page(client, peer, query).await?;
    let types::MessagesExportedChatInvites::MessagesExportedChatInvites(value) = page;
    usize::try_from(value.count).map_err(|_| ClientError::UnexpectedResponse)
}

/// Query parameters for one page of members who joined through invite
/// links. `offset_date` and `offset_user` form the composite cursor: copy
/// both from the last importer of the previous page, or use 0 and
/// `InputUserEmpty` for the first page.
#[derive(Clone, Debug)]
pub struct InviteLinkJoinersQuery {
    /// Restrict to one invite link; `None` covers every link of the chat.
    pub link: Option<String>,
    /// List pending join requests instead of approved joiners. For pending
    /// requests, prefer [`ChatJoinRequestsPager`], which handles cursor
    /// continuation automatically.
    pub requested: bool,
    /// Search joiners by name or username.
    pub query: Option<String>,
    pub offset_date: i32,
    pub offset_user: types::InputUser,
    /// Page size from 1 to 100.
    pub limit: i32,
}

fn invite_link_joiners_request(
    is_bot: bool,
    peer: &types::InputPeer,
    query: &InviteLinkJoinersQuery,
) -> Result<functions::MessagesGetChatInviteImporters, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "listing invite link joiners requires a user session",
        ));
    }
    validate_chat_metadata_peer(peer)?;
    if !(1..=100).contains(&query.limit) {
        return Err(ClientError::InvalidArgument(
            "joiner pages are limited to 1-100 entries",
        ));
    }
    if query.offset_date < 0 {
        return Err(ClientError::InvalidArgument(
            "the joiner cursor date cannot be negative",
        ));
    }
    if let Some(link) = &query.link {
        if link.is_empty() {
            return Err(ClientError::InvalidArgument(
                "the invite link filter cannot be empty",
            ));
        }
    }
    Ok(functions::MessagesGetChatInviteImporters {
        requested: query.requested,
        subscription_expired: false,
        peer: Box::new(peer.clone()),
        link: query.link.clone(),
        q: query.query.clone(),
        offset_date: query.offset_date,
        offset_user: Box::new(query.offset_user.clone()),
        limit: query.limit,
    })
}

/// Fetch one raw page of members who joined a chat through invite links,
/// from a user session. The page preserves Telegram's count, per-joiner
/// dates, and related users, which are also cached. Continue pagination by
/// copying `date` and `user_id` from the last importer into the next query.
pub async fn get_chat_invite_link_joiners_page(
    client: Arc<Client>,
    peer: types::InputPeer,
    query: InviteLinkJoinersQuery,
) -> Result<types::MessagesChatInviteImporters, ClientError> {
    let request = invite_link_joiners_request(client.stored().is_bot, &peer, &query)?;
    let response: types::MessagesChatInviteImporters = client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::RetrySafe)
        .await?;
    let types::MessagesChatInviteImporters::MessagesChatInviteImporters(value) = &response;
    client.cache_users(&value.users);
    Ok(response)
}

/// Count the members who joined through one invite link, or through any
/// link when `link` is `None`, using Telegram's server-reported total.
pub async fn get_chat_invite_link_joiners_count(
    client: Arc<Client>,
    peer: types::InputPeer,
    link: Option<String>,
) -> Result<usize, ClientError> {
    let query = InviteLinkJoinersQuery {
        link,
        requested: false,
        query: None,
        offset_date: 0,
        offset_user: types::ctor::InputUserEmpty {}.into(),
        limit: 1,
    };
    let page = get_chat_invite_link_joiners_page(client, peer, query).await?;
    let types::MessagesChatInviteImporters::MessagesChatInviteImporters(value) = page;
    usize::try_from(value.count).map_err(|_| ClientError::UnexpectedResponse)
}

/// Raw full-chat information returned by [`get_chat`]; the wire shape
/// depends on the peer kind.
#[derive(Clone, Debug, PartialEq)]
pub enum ChatFullInfo {
    User(types::UsersUserFull),
    Chat(types::MessagesChatFull),
}

enum FullChatRequest {
    User(functions::UsersGetFullUser),
    BasicGroup(functions::MessagesGetFullChat),
    Channel(functions::ChannelsGetFullChannel),
}

fn full_chat_request(peer: &types::InputPeer) -> Result<FullChatRequest, ClientError> {
    if let Some(channel) = input_channel_from_peer(peer) {
        return Ok(FullChatRequest::Channel(
            functions::ChannelsGetFullChannel {
                channel: Box::new(channel),
            },
        ));
    }
    if let types::InputPeer::InputPeerChat(value) = peer {
        if value.chat_id > 0 {
            return Ok(FullChatRequest::BasicGroup(
                functions::MessagesGetFullChat {
                    chat_id: value.chat_id,
                },
            ));
        }
    }
    if let Ok(user) = input_user_from_member_peer(peer) {
        return Ok(FullChatRequest::User(functions::UsersGetFullUser {
            id: Box::new(user),
        }));
    }
    Err(ClientError::InvalidArgument(
        "full chat lookup requires a concrete user, basic group, or channel peer",
    ))
}

fn cache_chat_full(client: &Client, full: &types::MessagesChatFull) {
    let types::MessagesChatFull::MessagesChatFull(value) = full;
    client.cache_users(&value.users);
    client.cache_chats(&value.chats);
}

/// Fetch full information for a user, basic group, supergroup, or channel
/// in one typed lookup. Users route through `users.getFullUser`, while
/// groups and channels return the shared `messages.ChatFull` shape.
/// Associated users and chats are cached.
pub async fn get_chat(
    client: Arc<Client>,
    peer: types::InputPeer,
) -> Result<ChatFullInfo, ClientError> {
    match full_chat_request(&peer)? {
        FullChatRequest::User(request) => {
            let response: types::UsersUserFull = client
                .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::RetrySafe)
                .await?;
            let types::UsersUserFull::UsersUserFull(value) = &response;
            client.cache_users(&value.users);
            client.cache_chats(&value.chats);
            Ok(ChatFullInfo::User(response))
        }
        FullChatRequest::BasicGroup(request) => {
            let response: types::MessagesChatFull = client
                .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::RetrySafe)
                .await?;
            cache_chat_full(&client, &response);
            Ok(ChatFullInfo::Chat(response))
        }
        FullChatRequest::Channel(request) => {
            let response: types::MessagesChatFull = client
                .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::RetrySafe)
                .await?;
            cache_chat_full(&client, &response);
            Ok(ChatFullInfo::Chat(response))
        }
    }
}

/// One chat member returned by [`get_chat_member`]; the wire shape depends
/// on the chat type.
#[derive(Clone, Debug, PartialEq)]
pub enum ChatMember {
    Channel(types::ChannelParticipant),
    BasicGroup(types::ChatParticipant),
}

fn member_lookup_user_id(member: &types::InputPeer, self_id: u64) -> Result<i64, ClientError> {
    match member {
        types::InputPeer::InputPeerSelf(_) => i64::try_from(self_id).map_err(|_| {
            ClientError::InvalidArgument("the session user id does not fit the member wire id")
        }),
        types::InputPeer::InputPeerUser(value) if value.user_id > 0 => Ok(value.user_id),
        types::InputPeer::InputPeerUserFromMessage(value) if value.user_id > 0 => Ok(value.user_id),
        _ => Err(ClientError::InvalidArgument(
            "member lookup requires a concrete user member",
        )),
    }
}

fn basic_participant_user_id(participant: &types::ChatParticipant) -> i64 {
    match participant {
        types::ChatParticipant::ChatParticipant(value) => value.user_id,
        types::ChatParticipant::ChatParticipantCreator(value) => value.user_id,
        types::ChatParticipant::ChatParticipantAdmin(value) => value.user_id,
    }
}

fn find_basic_group_member(
    participants: &types::ChatParticipants,
    user_id: i64,
) -> Option<types::ChatParticipant> {
    let types::ChatParticipants::ChatParticipants(list) = participants else {
        return None;
    };
    list.participants
        .iter()
        .find(|participant| basic_participant_user_id(participant) == user_id)
        .cloned()
}

/// Look up one member of a basic group, supergroup, or channel. Channels
/// answer through `channels.getParticipant`, whose `USER_NOT_PARTICIPANT`
/// error propagates. Basic groups have no per-member wire lookup, so the
/// full participant list is scanned locally and `None` means the user is
/// not in the list Telegram returned.
pub async fn get_chat_member(
    client: Arc<Client>,
    chat: types::InputPeer,
    member: types::InputPeer,
) -> Result<Option<ChatMember>, ClientError> {
    if let types::InputPeer::InputPeerChat(value) = &chat {
        if value.chat_id == 0 {
            return Err(ClientError::InvalidArgument(
                "member lookup requires a concrete basic group",
            ));
        }
        let user_id = member_lookup_user_id(&member, client.stored().user_id)?;
        let response: types::MessagesChatFull = client
            .invoke_with_retry(
                &functions::MessagesGetFullChat {
                    chat_id: value.chat_id,
                },
                Duration::from_secs(20),
                RetryPolicy::RetrySafe,
            )
            .await?;
        cache_chat_full(&client, &response);
        let types::MessagesChatFull::MessagesChatFull(full) = &response;
        let types::ChatFull::ChatFull(chat_full) = &*full.full_chat else {
            return Err(ClientError::UnexpectedResponse);
        };
        return Ok(
            find_basic_group_member(&chat_full.participants, user_id).map(ChatMember::BasicGroup)
        );
    }
    if let Some(channel) = input_channel_from_peer(&chat) {
        input_user_from_member_peer(&member)?;
        let participant = get_participant(client, channel, member).await?;
        return Ok(Some(ChatMember::Channel(participant)));
    }
    Err(ClientError::InvalidArgument(
        "member lookup requires a basic group, supergroup, or channel",
    ))
}

/// Enable or disable paid direct messages for a broadcast channel and set
/// the per-message price in Telegram Stars. Direct messages from outside
/// the channel land in the linked monoforum as topics; disabling stops new
/// ones but does not delete existing topic history. Telegram enforces
/// administrator permissions and monetization eligibility. Requires a user
/// session; the mutation is not retried.
pub async fn set_direct_messages_price(
    client: Arc<Client>,
    channel: types::InputChannel,
    enabled: bool,
    stars_per_message: i64,
) -> Result<types::Updates, ClientError> {
    let request =
        direct_messages_price_request(client.stored().is_bot, channel, enabled, stars_per_message)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), RetryPolicy::Never)
        .await
}

fn direct_messages_price_request(
    is_bot: bool,
    channel: types::InputChannel,
    enabled: bool,
    stars_per_message: i64,
) -> Result<functions::ChannelsUpdatePaidMessagesPrice, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "direct-message pricing requires a user session",
        ));
    }
    if stars_per_message < 0 {
        return Err(ClientError::InvalidArgument(
            "direct-message price must not be negative",
        ));
    }
    Ok(functions::ChannelsUpdatePaidMessagesPrice {
        broadcast_messages_allowed: enabled,
        channel: Box::new(channel),
        send_paid_messages_stars: stars_per_message,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tl::{TlRead, TlWrite};
    use types::ctor;

    #[test]
    fn direct_messages_price_validates_and_builds_wire() {
        use crate::tl::{TlRead, TlWrite};
        let channel: types::InputChannel = ctor::InputChannel {
            channel_id: 9_000_000_001,
            access_hash: -9,
        }
        .into();
        assert!(direct_messages_price_request(true, channel.clone(), true, 5).is_err());
        assert!(direct_messages_price_request(false, channel.clone(), true, -1).is_err());
        let request = direct_messages_price_request(false, channel, true, 5).unwrap();
        assert!(request.broadcast_messages_allowed);
        assert_eq!(request.send_paid_messages_stars, 5);
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ChannelsUpdatePaidMessagesPrice::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert!(decoded.broadcast_messages_allowed);
        assert_eq!(decoded.send_paid_messages_stars, 5);
    }

    #[test]
    fn full_chat_request_routes_every_peer_kind() {
        use types::ctor;
        let channel: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 9_000_000_030,
            access_hash: 4,
        }
        .into();
        assert!(matches!(
            full_chat_request(&channel),
            Ok(FullChatRequest::Channel(_))
        ));
        let group: types::InputPeer = ctor::InputPeerChat { chat_id: 77 }.into();
        assert!(matches!(
            full_chat_request(&group),
            Ok(FullChatRequest::BasicGroup(_))
        ));
        let user: types::InputPeer = ctor::InputPeerUser {
            user_id: 4_000_000_030,
            access_hash: 1,
        }
        .into();
        assert!(matches!(
            full_chat_request(&user),
            Ok(FullChatRequest::User(_))
        ));
        let self_peer: types::InputPeer = ctor::InputPeerSelf {}.into();
        assert!(matches!(
            full_chat_request(&self_peer),
            Ok(FullChatRequest::User(_))
        ));
        let empty: types::InputPeer = ctor::InputPeerEmpty {}.into();
        assert!(full_chat_request(&empty).is_err());
        let empty_chat: types::InputPeer = ctor::InputPeerChat { chat_id: 0 }.into();
        assert!(full_chat_request(&empty_chat).is_err());
    }

    #[test]
    fn basic_group_member_scan_resolves_self_and_foreign_ids() {
        use types::ctor;
        let self_peer: types::InputPeer = ctor::InputPeerSelf {}.into();
        assert_eq!(member_lookup_user_id(&self_peer, 555).unwrap(), 555);
        let user: types::InputPeer = ctor::InputPeerUser {
            user_id: 777,
            access_hash: 1,
        }
        .into();
        assert_eq!(member_lookup_user_id(&user, 555).unwrap(), 777);
        let channel_peer: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 9_000_000_030,
            access_hash: 4,
        }
        .into();
        assert!(member_lookup_user_id(&channel_peer, 555).is_err());

        let participants: types::ChatParticipants = ctor::ChatParticipants {
            chat_id: 77,
            participants: vec![
                ctor::ChatParticipant {
                    user_id: 111,
                    inviter_id: 111,
                    date: 1,
                    rank: None,
                }
                .into(),
                ctor::ChatParticipantCreator {
                    user_id: 555,
                    rank: None,
                }
                .into(),
                ctor::ChatParticipantAdmin {
                    user_id: 777,
                    inviter_id: 555,
                    date: 2,
                    rank: None,
                }
                .into(),
            ],
            version: 1,
        }
        .into();
        assert!(matches!(
            find_basic_group_member(&participants, 555),
            Some(types::ChatParticipant::ChatParticipantCreator(_))
        ));
        assert!(matches!(
            find_basic_group_member(&participants, 111),
            Some(types::ChatParticipant::ChatParticipant(_))
        ));
        assert!(find_basic_group_member(&participants, 999).is_none());
    }

    #[test]
    fn invite_link_admin_requests_validate_and_preserve_wire_values() {
        let peer: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 9_000_000_010,
            access_hash: 2,
        }
        .into();
        let admin: types::InputUser = ctor::InputUser {
            user_id: 4_000_000_010,
            access_hash: 6,
        }
        .into();

        let bytes = delete_admin_invite_links_request(false, &peer, admin.clone())
            .unwrap()
            .write_vec();
        let mut body = bytes.as_slice();
        let decoded =
            functions::MessagesDeleteRevokedExportedChatInvites::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.admin_id, admin.clone());
        assert!(delete_admin_invite_links_request(true, &peer, admin.clone()).is_err());
        let self_user: types::InputUser = ctor::InputUserSelf {}.into();
        assert!(delete_admin_invite_links_request(false, &peer, self_user).is_err());

        let query = AdminInviteLinksQuery {
            admin: admin.clone(),
            revoked: true,
            offset_date: Some(1_700_000_000),
            offset_link: Some("link".into()),
            limit: 50,
        };
        let bytes = admin_invite_links_request(false, &peer, &query)
            .unwrap()
            .write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesGetExportedChatInvites::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert!(decoded.revoked);
        assert_eq!(decoded.offset_date, Some(1_700_000_000));
        assert_eq!(decoded.offset_link.as_deref(), Some("link"));
        assert_eq!(decoded.limit, 50);
        let half_cursor = AdminInviteLinksQuery {
            offset_link: None,
            ..query.clone()
        };
        assert!(admin_invite_links_request(false, &peer, &half_cursor).is_err());
        let bad_limit = AdminInviteLinksQuery {
            limit: 0,
            ..query.clone()
        };
        assert!(admin_invite_links_request(false, &peer, &bad_limit).is_err());
        assert!(admin_invite_links_request(true, &peer, &query).is_err());

        let joiners = InviteLinkJoinersQuery {
            link: Some("abc".into()),
            requested: false,
            query: None,
            offset_date: 0,
            offset_user: ctor::InputUserEmpty {}.into(),
            limit: 100,
        };
        let bytes = invite_link_joiners_request(false, &peer, &joiners)
            .unwrap()
            .write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesGetChatInviteImporters::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert!(!decoded.requested);
        assert_eq!(decoded.link.as_deref(), Some("abc"));
        assert_eq!(decoded.limit, 100);
        let empty_link = InviteLinkJoinersQuery {
            link: Some(String::new()),
            ..joiners.clone()
        };
        assert!(invite_link_joiners_request(false, &peer, &empty_link).is_err());
        assert!(invite_link_joiners_request(true, &peer, &joiners).is_err());
    }

    #[test]
    fn chat_settings_and_created_chats_requests_validate_sessions() {
        let peer: types::InputPeer = ctor::InputPeerChat { chat_id: 21 }.into();
        let bytes = peer_settings_request(false, peer.clone())
            .unwrap()
            .write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesGetPeerSettings::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.peer, peer);
        assert!(peer_settings_request(true, peer).is_err());
        let empty: types::InputPeer = ctor::InputPeerEmpty {}.into();
        assert!(peer_settings_request(false, empty).is_err());

        let request = functions::ChannelsGetAdminedPublicChannels {
            by_location: true,
            check_limit: false,
            for_personal: false,
            for_community_peer: false,
        };
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ChannelsGetAdminedPublicChannels::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert!(decoded.by_location);
        assert!(!decoded.for_personal);
    }

    #[test]
    fn discovery_requests_validate_sessions_and_preserve_wire_targets() {
        let channel: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 9_000_000_003,
            access_hash: 8,
        }
        .into();
        let bytes = similar_channels_request(false, &channel)
            .unwrap()
            .write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ChannelsGetChannelRecommendations::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        let types::InputChannel::InputChannel(value) = *decoded.channel.unwrap() else {
            panic!("expected concrete channel");
        };
        assert_eq!(value.channel_id, 9_000_000_003);
        assert!(similar_channels_request(true, &channel).is_err());
        let basic: types::InputPeer = ctor::InputPeerChat { chat_id: 3 }.into();
        assert!(similar_channels_request(false, &basic).is_err());

        let bytes = chat_online_count_request(false, &basic)
            .unwrap()
            .write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesGetOnlines::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.peer, basic);
        assert!(chat_online_count_request(true, &basic).is_err());
        let empty: types::InputPeer = ctor::InputPeerEmpty {}.into();
        assert!(chat_online_count_request(false, &empty).is_err());
    }

    #[test]
    fn add_chat_members_validates_targets_and_preserves_wire_values() {
        let user: types::InputUser = ctor::InputUser {
            user_id: 4_000_000_003,
            access_hash: 11,
        }
        .into();
        let basic: types::InputPeer = ctor::InputPeerChat { chat_id: 77 }.into();
        let channel: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 9_000_000_002,
            access_hash: 5,
        }
        .into();

        assert!(validate_add_members_target(false, &basic, &[user.clone()], 100).is_ok());
        assert!(validate_add_members_target(false, &channel, &[user.clone()], 0).is_ok());
        assert!(validate_add_members_target(true, &basic, &[user.clone()], 0).is_err());
        assert!(validate_add_members_target(false, &basic, &[], 0).is_err());
        assert!(validate_add_members_target(false, &basic, &[user.clone()], -1).is_err());
        let empty_user: types::InputUser = ctor::InputUserEmpty {}.into();
        assert!(validate_add_members_target(false, &basic, &[empty_user], 0).is_err());
        let user_peer: types::InputPeer = ctor::InputPeerUser {
            user_id: 1,
            access_hash: 1,
        }
        .into();
        assert!(validate_add_members_target(false, &user_peer, &[user.clone()], 0).is_err());

        let request = add_chat_member_request(77, user.clone(), 25);
        assert_eq!(request.chat_id, 77);
        assert_eq!(request.fwd_limit, 25);
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesAddChatUser::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.chat_id, 77);
        assert_eq!(decoded.fwd_limit, 25);
        assert_eq!(*decoded.user_id, user);

        let converted = chat_metadata_channel(&channel).unwrap();
        let invite = functions::ChannelsInviteToChannel {
            channel: Box::new(converted),
            users: vec![user.clone()],
        };
        let bytes = invite.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ChannelsInviteToChannel::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.users, vec![user]);
    }

    #[test]
    fn group_lifecycle_requests_validate_sessions_targets_and_wire_values() {
        let user: types::InputUser = ctor::InputUser {
            user_id: 4_000_000_001,
            access_hash: -7,
        }
        .into();
        let request =
            create_group_request(false, "Group".into(), vec![user.clone()], 86_400).unwrap();
        assert_eq!(request.title, "Group");
        assert_eq!(request.ttl_period, Some(86_400));
        assert_eq!(request.users, vec![user.clone()]);
        let body = request.write_vec();
        let mut slice = body.as_slice();
        let decoded = functions::MessagesCreateChat::read_body(&mut slice).unwrap();
        assert!(slice.is_empty());
        assert_eq!(decoded.ttl_period, Some(86_400));

        let no_ttl = create_group_request(false, "Group".into(), vec![], 0).unwrap();
        assert_eq!(no_ttl.ttl_period, None);
        assert!(create_group_request(true, "Group".into(), vec![], 0).is_err());
        assert!(create_group_request(false, String::new(), vec![], 0).is_err());
        assert!(create_group_request(false, "Group".into(), vec![], -1).is_err());
        let empty_user: types::InputUser = ctor::InputUserEmpty {}.into();
        assert!(create_group_request(false, "Group".into(), vec![empty_user], 0).is_err());

        let peer: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 9_000_000_001,
            access_hash: 3,
        }
        .into();
        let bytes = delete_supergroup_request(false, &peer).unwrap().write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ChannelsDeleteChannel::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        let types::InputChannel::InputChannel(channel) = *decoded.channel else {
            panic!("expected concrete channel");
        };
        assert_eq!(channel.channel_id, 9_000_000_001);
        assert!(delete_supergroup_request(true, &peer).is_err());
        let basic: types::InputPeer = ctor::InputPeerChat { chat_id: 5 }.into();
        assert!(delete_supergroup_request(false, &basic).is_err());

        let participant: types::InputPeer = ctor::InputPeerUser {
            user_id: 4_000_000_002,
            access_hash: 9,
        }
        .into();
        let bytes = delete_user_history_request(false, &peer, participant.clone())
            .unwrap()
            .write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ChannelsDeleteParticipantHistory::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.participant, participant);
        assert!(delete_user_history_request(true, &peer, participant.clone()).is_err());
        let empty: types::InputPeer = ctor::InputPeerEmpty {}.into();
        assert!(delete_user_history_request(false, &peer, empty).is_err());
    }

    #[test]
    fn chat_permissions_default_denies_every_exposed_action() {
        let types::ChatBannedRights::ChatBannedRights(rights) =
            ChatPermissions::default().banned_rights(true);
        assert!(!rights.send_messages && !rights.send_media);
        assert!(rights.send_stickers && rights.send_gifs);
        assert!(rights.send_games && rights.send_inline);
        assert!(rights.embed_links && rights.send_polls);
        assert!(rights.change_info && rights.invite_users && rights.pin_messages);
        assert!(rights.manage_topics);
        assert!(rights.send_photos && rights.send_videos && rights.send_roundvideos);
        assert!(rights.send_audios && rights.send_voices && rights.send_docs);
        assert!(rights.edit_rank && rights.send_reactions);
        assert!(!rights.view_messages && !rights.manage_linked_peers);
        assert!(rights.send_plain);
        assert_eq!(rights.until_date, 0);
    }

    #[test]
    fn chat_permissions_preserve_granular_media_and_implication_rules() {
        let granular = ChatPermissions {
            can_send_photos: true,
            can_send_videos: true,
            ..ChatPermissions::default()
        }
        .banned_rights(true);
        let types::ChatBannedRights::ChatBannedRights(granular) = granular;
        assert!(!granular.send_media);
        assert!(!granular.send_photos && !granular.send_videos);
        assert!(granular.send_audios && granular.send_docs);
        assert!(granular.send_roundvideos && granular.send_voices);

        let all_media = ChatPermissions::default()
            .with_media_messages(true)
            .banned_rights(true);
        let types::ChatBannedRights::ChatBannedRights(all_media) = all_media;
        assert!(!all_media.send_media);
        assert!(!all_media.send_photos && !all_media.send_videos);
        assert!(!all_media.send_audios && !all_media.send_docs);
        assert!(!all_media.send_roundvideos && !all_media.send_voices);

        let permissions = ChatPermissions {
            can_send_other_messages: true,
            ..ChatPermissions::default()
        };
        let types::ChatBannedRights::ChatBannedRights(implied) = permissions.banned_rights(false);
        assert!(!implied.send_messages);
        assert!(!implied.send_media);
        assert!(!implied.send_photos && !implied.send_audios && !implied.send_docs);
        assert!(implied.send_reactions);
        assert!(!implied.send_plain);
        assert!(implied.manage_topics);

        let types::ChatBannedRights::ChatBannedRights(media_implied) = ChatPermissions::default()
            .with_media_messages(true)
            .banned_rights(false);
        assert!(!media_implied.send_messages);
        assert!(!media_implied.send_plain);
        assert!(media_implied.send_reactions);

        let types::ChatBannedRights::ChatBannedRights(independent) =
            permissions.banned_rights(true);
        assert!(!independent.send_messages && !independent.send_media);
        assert!(independent.send_plain);
        assert!(independent.send_photos && independent.send_audios);
        assert!(independent.send_reactions);
    }

    #[test]
    fn chat_permissions_request_preserves_peer_and_encoded_rights() {
        let peer: types::InputPeer = ctor::InputPeerChat { chat_id: 81 }.into();
        let permissions = ChatPermissions {
            can_send_messages: true,
            can_pin_messages: true,
            can_manage_topics: Some(false),
            ..ChatPermissions::default()
        }
        .with_media_messages(true);
        let bytes = chat_permissions_request(peer.clone(), permissions, true)
            .unwrap()
            .write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesEditChatDefaultBannedRights::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.peer, peer);
        let types::ChatBannedRights::ChatBannedRights(rights) = *decoded.banned_rights;
        assert!(!rights.send_messages && !rights.pin_messages);
        assert!(rights.manage_topics);
        assert!(!rights.send_media && !rights.send_photos && !rights.send_audios);

        let user: types::InputPeer = ctor::InputPeerUser {
            user_id: 4_000_000_001,
            access_hash: -4,
        }
        .into();
        assert!(chat_permissions_request(user, permissions, true).is_err());
    }

    #[test]
    fn chat_privileges_defaults_and_wire_mapping_match_admin_semantics() {
        let types::ChatAdminRights::ChatAdminRights(default) =
            ChatPrivileges::default().admin_rights();
        assert!(default.other);
        assert!(!default.change_info && !default.post_messages && !default.edit_messages);
        assert!(!default.delete_messages && !default.ban_users && !default.invite_users);
        assert!(!default.pin_messages && !default.add_admins && !default.anonymous);
        assert!(!default.manage_call && !default.manage_topics);
        assert!(!default.post_stories && !default.edit_stories && !default.delete_stories);
        assert!(!default.manage_direct_messages && !default.manage_ranks);
        assert!(!default.manage_linked_peers && !default.manage_welcome_messages);

        let types::ChatAdminRights::ChatAdminRights(none) = ChatPrivileges::none().admin_rights();
        assert!(!none.other && !none.change_info && !none.ban_users);

        let custom = ChatPrivileges {
            is_anonymous: true,
            can_manage_chat: true,
            can_delete_messages: true,
            can_manage_video_chats: true,
            can_restrict_members: true,
            can_promote_members: true,
            can_change_info: true,
            can_invite_users: true,
            can_post_messages: true,
            can_edit_messages: true,
            can_pin_messages: true,
            can_post_stories: true,
            can_edit_stories: true,
            can_delete_stories: true,
            can_manage_topics: true,
            can_manage_direct_messages: true,
            can_manage_tags: true,
        };
        let types::ChatAdminRights::ChatAdminRights(rights) = custom.admin_rights();
        assert!(rights.anonymous && rights.other && rights.delete_messages && rights.manage_call);
        assert!(rights.ban_users && rights.add_admins && rights.change_info);
        assert!(rights.invite_users && rights.post_messages && rights.edit_messages);
        assert!(rights.pin_messages && rights.post_stories && rights.edit_stories);
        assert!(rights.delete_stories && rights.manage_topics);
        assert!(rights.manage_direct_messages && rights.manage_ranks);
        assert!(!rights.manage_linked_peers && !rights.manage_welcome_messages);
    }

    #[test]
    fn admin_edit_and_member_tag_requests_preserve_rights_and_titles() {
        let channel: types::InputChannel = ctor::InputChannel {
            channel_id: 9_000_000_001,
            access_hash: -9,
        }
        .into();
        let user: types::InputUser = ctor::InputUser {
            user_id: 4_000_000_001,
            access_hash: -4,
        }
        .into();
        let rights = ChatPrivileges {
            can_delete_messages: true,
            can_pin_messages: true,
            ..ChatPrivileges::default()
        }
        .admin_rights();
        let bytes = edit_admin_request(
            channel.clone(),
            user.clone(),
            rights.clone(),
            Some("Lead".into()),
        )
        .write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ChannelsEditAdmin::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.channel, channel);
        assert_eq!(*decoded.user_id, user);
        assert_eq!(*decoded.admin_rights, rights);
        assert_eq!(decoded.rank.as_deref(), Some("Lead"));

        let peer: types::InputPeer = ctor::InputPeerChat { chat_id: 81 }.into();
        let participant: types::InputPeer = ctor::InputPeerUser {
            user_id: 4_000_000_001,
            access_hash: -4,
        }
        .into();
        let bytes = chat_member_tag_request(peer.clone(), participant.clone(), "Helper".into())
            .unwrap()
            .write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesEditChatParticipantRank::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.peer, peer);
        assert_eq!(*decoded.participant, participant);
        assert_eq!(decoded.rank, "Helper");

        let channel_participant: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 9_000_000_002,
            access_hash: -8,
        }
        .into();
        assert!(chat_member_tag_request(peer, channel_participant, "x".into()).is_err());
    }

    #[test]
    fn admin_title_rules_preserve_existing_rights_and_reject_regular_members() {
        let admin_rights = ChatPrivileges {
            can_delete_messages: true,
            ..ChatPrivileges::default()
        }
        .admin_rights();
        let admin: types::ChannelParticipant = ctor::ChannelParticipantAdmin {
            can_edit: false,
            self_: false,
            user_id: 4_000_000_001,
            inviter_id: None,
            promoted_by: 4_000_000_000,
            date: 100,
            admin_rights: Box::new(admin_rights.clone()),
            rank: Some("Lead".into()),
        }
        .into();
        assert_eq!(existing_admin_rank(&admin), "Lead");
        assert_eq!(admin_rights_for_title(&admin).unwrap(), admin_rights);

        let creator: types::ChannelParticipant = ctor::ChannelParticipantCreator {
            user_id: 4_000_000_000,
            admin_rights: Box::new(admin_rights),
            rank: Some("Owner".into()),
        }
        .into();
        let types::ChatAdminRights::ChatAdminRights(creator_rights) =
            admin_rights_for_title(&creator).unwrap();
        assert!(!creator_rights.other && !creator_rights.delete_messages);
        assert_eq!(existing_admin_rank(&creator), "");

        let regular: types::ChannelParticipant = ctor::ChannelParticipant {
            user_id: 4_000_000_002,
            date: 100,
            subscription_until_date: None,
            rank: Some("Member".into()),
        }
        .into();
        assert!(admin_rights_for_title(&regular).is_err());
    }

    #[test]
    fn ownership_transfer_request_preserves_modern_peer_user_and_password() {
        let owner_peer: types::InputPeer = ctor::InputPeerUserFromMessage {
            peer: Box::new(ctor::InputPeerChat { chat_id: 11 }.into()),
            msg_id: 51,
            user_id: 4_000_000_001,
        }
        .into();
        let user = new_owner_input_user(&owner_peer).unwrap();
        let expected_user: types::InputUser = ctor::InputUserFromMessage {
            peer: Box::new(ctor::InputPeerChat { chat_id: 11 }.into()),
            msg_id: 51,
            user_id: 4_000_000_001,
        }
        .into();
        assert_eq!(user, expected_user);

        let peer: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 9_000_000_001,
            access_hash: -9,
        }
        .into();
        let password: types::InputCheckPasswordSRP = ctor::InputCheckPasswordEmpty {}.into();
        let bytes = transfer_chat_ownership_request(peer.clone(), user, password)
            .unwrap()
            .write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesEditChatCreator::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.peer, peer);
        assert_eq!(*decoded.user_id, expected_user);
        assert!(matches!(
            *decoded.password,
            types::InputCheckPasswordSRP::InputCheckPasswordEmpty(_)
        ));

        let direct_owner: types::InputPeer = ctor::InputPeerUser {
            user_id: 4_000_000_001,
            access_hash: -4,
        }
        .into();
        assert!(new_owner_input_user(&direct_owner).is_ok());
        assert!(new_owner_input_user(&ctor::InputPeerSelf {}.into()).is_err());
        let channel_owner: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 9_000_000_002,
            access_hash: -8,
        }
        .into();
        assert!(new_owner_input_user(&channel_owner).is_err());

        let user_target: types::InputPeer = ctor::InputPeerUser {
            user_id: 4_000_000_002,
            access_hash: -3,
        }
        .into();
        let password: types::InputCheckPasswordSRP = ctor::InputCheckPasswordEmpty {}.into();
        assert!(transfer_chat_ownership_request(
            user_target,
            ctor::InputUserSelf {}.into(),
            password
        )
        .is_err());
    }

    #[test]
    fn join_chat_requests_enforce_users_and_preserve_target_shape() {
        let peer: types::InputPeer = ctor::InputPeerChannelFromMessage {
            peer: Box::new(ctor::InputPeerChat { chat_id: 11 }.into()),
            msg_id: 51,
            channel_id: 9_000_000_001,
        }
        .into();
        let JoinChatRequest::Channel(request) =
            join_chat_request(false, ChatJoinTarget::Peer(peer)).unwrap()
        else {
            panic!("resolved channels must use channels.joinChannel");
        };
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ChannelsJoinChannel::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        let expected: types::InputChannel = ctor::InputChannelFromMessage {
            peer: Box::new(ctor::InputPeerChat { chat_id: 11 }.into()),
            msg_id: 51,
            channel_id: 9_000_000_001,
        }
        .into();
        assert_eq!(*decoded.channel, expected);

        let JoinChatRequest::Invite(request) =
            join_chat_request(false, ChatJoinTarget::InviteHash("AbCdEf0123456789".into()))
                .unwrap()
        else {
            panic!("invite hashes must use messages.importChatInvite");
        };
        assert_eq!(request.hash, "AbCdEf0123456789");

        assert!(join_chat_request(true, ChatJoinTarget::InviteHash("x".into())).is_err());
        assert!(join_chat_request(false, ChatJoinTarget::InviteHash(" ".into())).is_err());
        let basic: types::InputPeer = ctor::InputPeerChat { chat_id: 81 }.into();
        assert!(join_chat_request(false, ChatJoinTarget::Peer(basic)).is_err());
    }

    #[test]
    fn leave_chat_plans_route_channels_and_optional_basic_history_deletion() {
        let channel_peer: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 9_000_000_001,
            access_hash: -9,
        }
        .into();
        let plan = leave_chat_plan(channel_peer, true).unwrap();
        assert!(plan.delete_history.is_none());
        let LeaveChatRequest::Channel(request) = plan.request else {
            panic!("channels must use channels.leaveChannel");
        };
        assert!(matches!(
            *request.channel,
            types::InputChannel::InputChannel(_)
        ));

        let basic_peer: types::InputPeer = ctor::InputPeerChat { chat_id: 81 }.into();
        let plan = leave_chat_plan(basic_peer.clone(), true).unwrap();
        let LeaveChatRequest::Basic(request) = plan.request else {
            panic!("basic groups must remove the current user");
        };
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesDeleteChatUser::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.chat_id, 81);
        assert!(!decoded.revoke_history);
        assert!(matches!(
            *decoded.user_id,
            types::InputUser::InputUserSelf(_)
        ));

        let history = plan.delete_history.unwrap();
        let bytes = history.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesDeleteHistory::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.peer, basic_peer);
        assert_eq!(decoded.max_id, 0);
        assert!(!decoded.just_clear && !decoded.revoke);
        assert_eq!((decoded.min_date, decoded.max_date), (None, None));

        let plan = leave_chat_plan(ctor::InputPeerChat { chat_id: 81 }.into(), false).unwrap();
        assert!(plan.delete_history.is_none());
        let user: types::InputPeer = ctor::InputPeerUser {
            user_id: 4_000_000_001,
            access_hash: -4,
        }
        .into();
        assert!(leave_chat_plan(user, false).is_err());
    }

    #[test]
    fn mark_chat_unread_wraps_the_peer_without_touching_read_positions() {
        let peer: types::InputPeer = ctor::InputPeerChat { chat_id: 81 }.into();
        let bytes = mark_chat_unread_request(false, peer.clone())
            .unwrap()
            .write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesMarkDialogUnread::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert!(decoded.unread);
        assert_eq!(decoded.parent_peer, None);
        let types::InputDialogPeer::InputDialogPeer(dialog) = *decoded.peer else {
            panic!("chat unread marker must wrap one concrete peer");
        };
        assert_eq!(*dialog.peer, peer);

        assert!(mark_chat_unread_request(true, peer.clone()).is_err());
        assert!(mark_chat_unread_request(false, ctor::InputPeerEmpty {}.into()).is_err());
    }

    #[test]
    fn member_ban_unban_and_restriction_requests_preserve_wire_semantics() {
        let channel_peer: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 9_000_000_001,
            access_hash: -9,
        }
        .into();
        let participant: types::InputPeer = ctor::InputPeerUser {
            user_id: 4_000_000_001,
            access_hash: -4,
        }
        .into();
        let options = BanChatMemberOptions {
            until_timestamp: 1_800_000_123,
            revoke_messages: true,
        };
        let BanChatMemberRequest::Channel(request) =
            ban_chat_member_request(channel_peer.clone(), participant.clone(), options).unwrap()
        else {
            panic!("channels must use channels.editBanned");
        };
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ChannelsEditBanned::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        let expected_channel: types::InputChannel = ctor::InputChannel {
            channel_id: 9_000_000_001,
            access_hash: -9,
        }
        .into();
        assert_eq!(*decoded.channel, expected_channel);
        assert_eq!(*decoded.participant, participant);
        let types::ChatBannedRights::ChatBannedRights(rights) = *decoded.banned_rights;
        assert!(rights.view_messages);
        assert!(!rights.send_messages && !rights.send_media && !rights.send_plain);
        assert_eq!(rights.until_date, 1_800_000_123);

        let basic_peer: types::InputPeer = ctor::InputPeerChat { chat_id: 81 }.into();
        let BanChatMemberRequest::Basic(request) =
            ban_chat_member_request(basic_peer.clone(), participant.clone(), options).unwrap()
        else {
            panic!("basic groups must use messages.deleteChatUser");
        };
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesDeleteChatUser::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.chat_id, 81);
        assert!(decoded.revoke_history);
        let expected_user: types::InputUser = ctor::InputUser {
            user_id: 4_000_000_001,
            access_hash: -4,
        }
        .into();
        assert_eq!(*decoded.user_id, expected_user);

        let permissions = ChatPermissions {
            can_send_messages: true,
            can_send_photos: true,
            ..ChatPermissions::default()
        };
        let request = restrict_chat_member_request(
            channel_peer.clone(),
            participant.clone(),
            permissions,
            true,
            1_800_000_555,
        )
        .unwrap();
        let types::ChatBannedRights::ChatBannedRights(rights) = *request.banned_rights;
        assert!(!rights.view_messages);
        assert!(!rights.send_plain && !rights.send_photos);
        assert!(rights.send_videos && rights.send_audios);
        assert_eq!(rights.until_date, 1_800_000_555);

        let request = unban_chat_member_request(channel_peer.clone(), participant.clone()).unwrap();
        let types::ChatBannedRights::ChatBannedRights(rights) = *request.banned_rights;
        assert!(!rights.view_messages && !rights.send_plain && !rights.send_photos);
        assert_eq!(rights.until_date, 0);

        let channel_participant: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 9_000_000_002,
            access_hash: -8,
        }
        .into();
        assert!(ban_chat_member_request(basic_peer, channel_participant, options).is_err());
        assert!(unban_chat_member_request(channel_peer, ctor::InputPeerEmpty {}.into()).is_err());
        let user_target: types::InputPeer = ctor::InputPeerUser {
            user_id: 4_000_000_002,
            access_hash: -3,
        }
        .into();
        assert!(
            restrict_chat_member_request(user_target, participant, permissions, true, 0).is_err()
        );
    }

    #[test]
    fn chat_title_routes_basic_groups_and_channels_to_their_methods() {
        let title = "New title".to_string();
        let basic: types::InputPeer = ctor::InputPeerChat { chat_id: 81 }.into();
        let ChatTitleRequest::Basic(request) = chat_title_request(&basic, title.clone()).unwrap()
        else {
            panic!("basic groups must use messages.editChatTitle");
        };
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesEditChatTitle::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.chat_id, 81);
        assert_eq!(decoded.title, title);

        let channel_peer: types::InputPeer = ctor::InputPeerChannelFromMessage {
            peer: Box::new(ctor::InputPeerChat { chat_id: 11 }.into()),
            msg_id: 51,
            channel_id: 9_000_000_001,
        }
        .into();
        let ChatTitleRequest::Channel(request) =
            chat_title_request(&channel_peer, title.clone()).unwrap()
        else {
            panic!("channels must use channels.editTitle");
        };
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ChannelsEditTitle::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        let expected_channel: types::InputChannel = ctor::InputChannelFromMessage {
            peer: Box::new(ctor::InputPeerChat { chat_id: 11 }.into()),
            msg_id: 51,
            channel_id: 9_000_000_001,
        }
        .into();
        assert_eq!(*decoded.channel, expected_channel);
        assert_eq!(decoded.title, title);

        let user: types::InputPeer = ctor::InputPeerUser {
            user_id: 4_000_000_001,
            access_hash: -4,
        }
        .into();
        assert!(chat_title_request(&user, "ignored".into()).is_err());
    }

    #[test]
    fn chat_description_and_username_preserve_targets_and_session_rules() {
        let peer: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 9_000_000_001,
            access_hash: -9,
        }
        .into();
        let bytes = chat_description_request(peer.clone(), "About the chat".into())
            .unwrap()
            .write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesEditChatAbout::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.peer, peer);
        assert_eq!(decoded.about, "About the chat");

        let bytes = chat_username_request(false, &peer, Some("example_chat".into()))
            .unwrap()
            .write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ChannelsUpdateUsername::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        let expected_channel: types::InputChannel = ctor::InputChannel {
            channel_id: 9_000_000_001,
            access_hash: -9,
        }
        .into();
        assert_eq!(*decoded.channel, expected_channel);
        assert_eq!(decoded.username, "example_chat");
        assert_eq!(
            chat_username_request(false, &peer, None).unwrap().username,
            ""
        );
        assert!(chat_username_request(true, &peer, Some("example_chat".into())).is_err());

        let basic: types::InputPeer = ctor::InputPeerChat { chat_id: 81 }.into();
        assert!(chat_username_request(false, &basic, Some("example_chat".into())).is_err());
        let user: types::InputPeer = ctor::InputPeerUser {
            user_id: 4_000_000_001,
            access_hash: -4,
        }
        .into();
        assert!(chat_description_request(user, "ignored".into()).is_err());
    }

    #[test]
    fn slow_mode_maps_disabled_to_zero_and_preserves_positive_delays() {
        let channel: types::InputChannel = ctor::InputChannel {
            channel_id: 9_000_000_001,
            access_hash: -9,
        }
        .into();
        for (seconds, expected) in [(None, 0), (Some(0), 0), (Some(60), 60)] {
            let bytes = slow_mode_request(false, channel.clone(), seconds)
                .unwrap()
                .write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::ChannelsToggleSlowMode::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!(*decoded.channel, channel);
            assert_eq!(decoded.seconds, expected);
        }
        assert!(slow_mode_request(false, channel.clone(), Some(-1)).is_err());
        assert!(slow_mode_request(true, channel, Some(60)).is_err());
        assert!(slow_mode_request(false, ctor::InputChannelEmpty {}.into(), None).is_err());
    }

    #[test]
    fn admin_log_request_preserves_filters_admins_and_exclusive_bounds() {
        let channel: types::InputChannel = ctor::InputChannel {
            channel_id: 9_000_000_001,
            access_hash: -9,
        }
        .into();
        let admin: types::InputUser = ctor::InputUser {
            user_id: 4_000_000_001,
            access_hash: -4,
        }
        .into();
        let query = AdminLogQuery {
            search: " permission change ".into(),
            filter: Some(AdminLogEventFilter {
                new_restrictions: true,
                new_privileges: true,
                new_members: true,
                chat_info: true,
                chat_settings: true,
                invite_links: true,
                deleted_messages: true,
                edited_messages: true,
                pinned_messages: true,
                leaving_members: true,
                video_chats: true,
                forum_changes: true,
                subscription_extensions: true,
                member_tag_changes: true,
                sent_messages: true,
            }),
            admins: Some(vec![admin.clone()]),
            max_id: 90,
        };
        let bytes = admin_log_request(false, channel.clone(), query, 100)
            .unwrap()
            .write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ChannelsGetAdminLog::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.channel, channel);
        assert_eq!(decoded.q, " permission change ");
        assert_eq!(decoded.admins, Some(vec![admin]));
        assert_eq!(
            (decoded.max_id, decoded.min_id, decoded.limit),
            (90, 0, 100)
        );
        let types::ChannelAdminLogEventsFilter::ChannelAdminLogEventsFilter(filter) =
            *decoded.events_filter.expect("explicit filter");
        assert!(
            filter.join
                && filter.leave
                && filter.invite
                && filter.ban
                && filter.unban
                && filter.kick
                && filter.unkick
                && filter.promote
                && filter.demote
                && filter.info
                && filter.settings
                && filter.pinned
                && filter.edit
                && filter.delete
                && filter.group_call
                && filter.invites
                && filter.send
                && filter.forums
                && filter.sub_extend
                && filter.edit_rank
        );

        let bytes = admin_log_request(false, channel.clone(), AdminLogQuery::default(), 1)
            .unwrap()
            .write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ChannelsGetAdminLog::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert!(decoded.events_filter.is_none() && decoded.admins.is_none());
        assert_eq!((decoded.max_id, decoded.min_id, decoded.limit), (0, 0, 1));
        assert!(admin_log_request(true, channel.clone(), AdminLogQuery::default(), 1).is_err());
        assert!(
            admin_log_request(
                false,
                ctor::InputChannelEmpty {}.into(),
                AdminLogQuery::default(),
                1
            )
            .is_err()
        );
        assert!(admin_log_request(false, channel.clone(), AdminLogQuery::default(), 0).is_err());
        assert!(admin_log_request(false, channel.clone(), AdminLogQuery::default(), 101).is_err());
        assert!(
            admin_log_request(
                false,
                channel.clone(),
                AdminLogQuery {
                    max_id: -1,
                    ..AdminLogQuery::default()
                },
                1
            )
            .is_err()
        );
        assert!(
            admin_log_request(
                false,
                channel,
                AdminLogQuery {
                    admins: Some(vec![ctor::InputUserEmpty {}.into()]),
                    ..AdminLogQuery::default()
                },
                1
            )
            .is_err()
        );
    }

    #[test]
    fn admin_log_filter_groups_map_to_their_wire_actions() {
        let filter = AdminLogEventFilter {
            new_restrictions: true,
            new_privileges: true,
            new_members: true,
            leaving_members: true,
            sent_messages: true,
            ..AdminLogEventFilter::default()
        }
        .write();
        assert!(filter.ban && filter.unban && filter.kick && filter.unkick);
        assert!(filter.promote && filter.demote);
        assert!(filter.join && filter.invite && filter.leave && filter.send);
        assert!(
            !filter.info
                && !filter.settings
                && !filter.pinned
                && !filter.edit
                && !filter.delete
                && !filter.group_call
                && !filter.invites
                && !filter.forums
                && !filter.sub_extend
                && !filter.edit_rank
        );
        let empty = AdminLogEventFilter::default().write();
        assert!(
            !empty.join
                && !empty.leave
                && !empty.invite
                && !empty.ban
                && !empty.unban
                && !empty.kick
                && !empty.unkick
                && !empty.promote
                && !empty.demote
                && !empty.info
                && !empty.settings
                && !empty.pinned
                && !empty.edit
                && !empty.delete
                && !empty.group_call
                && !empty.invites
                && !empty.send
                && !empty.forums
                && !empty.sub_extend
                && !empty.edit_rank
        );
    }

    #[test]
    fn admin_log_cursor_must_be_positive_and_strictly_decreasing() {
        assert_eq!(admin_log_next_max_id(0, 90), Some(90));
        assert_eq!(admin_log_next_max_id(90, 89), Some(89));
        assert_eq!(admin_log_next_max_id(90, 90), None);
        assert_eq!(admin_log_next_max_id(90, 91), None);
        assert_eq!(admin_log_next_max_id(0, 0), None);
        assert_eq!(admin_log_next_max_id(0, -1), None);
    }

    #[test]
    fn join_request_filters_use_only_the_pending_list_and_one_filter() {
        let peer: types::InputPeer = ctor::InputPeerChat { chat_id: 19 }.into();
        for (filter, link, query) in [
            (JoinRequestFilter::All, None, None),
            (
                JoinRequestFilter::Search(" Ada ".into()),
                None,
                Some(" Ada "),
            ),
            (
                JoinRequestFilter::InviteLink("https://t.me/+abc".into()),
                Some("https://t.me/+abc"),
                None,
            ),
        ] {
            let bytes = join_requests_request(false, peer.clone(), filter, 100)
                .unwrap()
                .write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::MessagesGetChatInviteImporters::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!(*decoded.peer, peer);
            assert!(decoded.requested && !decoded.subscription_expired);
            assert_eq!(
                (decoded.link.as_deref(), decoded.q.as_deref()),
                (link, query)
            );
            assert_eq!((decoded.offset_date, decoded.limit), (0, 100));
            assert!(matches!(
                *decoded.offset_user,
                types::InputUser::InputUserEmpty(_)
            ));
        }
        assert!(join_requests_request(true, peer.clone(), JoinRequestFilter::All, 1).is_err());
        assert!(join_requests_request(false, peer, JoinRequestFilter::All, 101).is_err());
    }

    #[test]
    fn join_request_offsets_distinguish_same_date_users_and_detect_cycles() {
        let importer = |user_id| ctor::ChatInviteImporter {
            requested: true,
            via_chatlist: false,
            user_id,
            date: 100,
            about: None,
            approved_by: None,
        };
        let mut seen = HashSet::new();
        assert!(join_request_offset(&importer(9), &mut seen, |_| None).is_none());
        for id in [9, 10] {
            assert_eq!(
                join_request_offset(&importer(id), &mut seen, |_| Some(-7)),
                Some((
                    (100, id),
                    ctor::InputUser {
                        user_id: id,
                        access_hash: -7
                    }
                    .into()
                ))
            );
        }
        assert!(
            join_request_offset(&importer(9), &mut seen, |_| panic!("repeated cursor")).is_none()
        );
    }

    #[test]
    fn channel_signatures_keep_profiles_dependent_on_signatures() {
        let channel: types::InputChannel = ctor::InputChannel {
            channel_id: 9_000_000_001,
            access_hash: -9,
        }
        .into();
        for (mode, expected) in [
            (ChannelSignatures::Disabled, (false, false)),
            (ChannelSignatures::Names, (true, false)),
            (ChannelSignatures::Profiles, (true, true)),
        ] {
            let bytes = channel_signatures_request(false, channel.clone(), mode)
                .unwrap()
                .write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::ChannelsToggleSignatures::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!(*decoded.channel, channel);
            assert_eq!(
                (decoded.signatures_enabled, decoded.profiles_enabled),
                expected
            );
        }
    }

    #[test]
    fn group_setting_target_accepts_a_resolved_channel_but_not_empty_or_bot() {
        let channel: types::InputChannel = ctor::InputChannelFromMessage {
            peer: Box::new(ctor::InputPeerChat { chat_id: 11 }.into()),
            msg_id: 51,
            channel_id: 9_000_000_001,
        }
        .into();
        assert_eq!(
            *channel_setting_target(false, channel.clone()).unwrap(),
            channel
        );
        assert!(channel_setting_target(true, channel).is_err());
        assert!(channel_setting_target(false, ctor::InputChannelEmpty {}.into()).is_err());
    }

    #[test]
    fn channel_profile_tab_preserves_channel_and_tab() {
        let channel: types::InputChannel = ctor::InputChannel {
            channel_id: 9_000_000_001,
            access_hash: -9,
        }
        .into();
        let tab: types::ProfileTab = ctor::ProfileTabGifts {}.into();
        let bytes = channel_profile_tab_request(false, channel.clone(), tab.clone())
            .unwrap()
            .write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ChannelsSetMainProfileTab::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.channel, channel);
        assert_eq!(*decoded.tab, tab);
        assert!(channel_profile_tab_request(true, channel, tab.clone()).is_err());
        assert!(
            channel_profile_tab_request(false, ctor::InputChannelEmpty {}.into(), tab).is_err()
        );
    }

    #[test]
    fn discussion_group_change_sets_only_the_requested_endpoints() {
        let broadcast: types::InputChannel = ctor::InputChannel {
            channel_id: 9_000_000_001,
            access_hash: -9,
        }
        .into();
        let group: types::InputChannel = ctor::InputChannelFromMessage {
            peer: Box::new(ctor::InputPeerChat { chat_id: 11 }.into()),
            msg_id: 51,
            channel_id: 9_000_000_002,
        }
        .into();
        let empty: types::InputChannel = ctor::InputChannelEmpty {}.into();
        for (change, expected) in [
            (
                DiscussionGroupChange::Link {
                    broadcast: broadcast.clone(),
                    group: group.clone(),
                },
                (broadcast.clone(), group.clone()),
            ),
            (
                DiscussionGroupChange::UnlinkFromChannel(broadcast.clone()),
                (broadcast.clone(), empty.clone()),
            ),
            (
                DiscussionGroupChange::UnlinkFromGroup(group.clone()),
                (empty.clone(), group.clone()),
            ),
        ] {
            let bytes = discussion_group_request(false, change).unwrap().write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::ChannelsSetDiscussionGroup::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!((*decoded.broadcast, *decoded.group), expected);
        }
        assert!(
            discussion_group_request(true, DiscussionGroupChange::UnlinkFromGroup(group)).is_err()
        );
        assert!(
            discussion_group_request(false, DiscussionGroupChange::UnlinkFromChannel(empty))
                .is_err()
        );
        let same_channel: types::InputChannel = ctor::InputChannelFromMessage {
            peer: Box::new(ctor::InputPeerChat { chat_id: 11 }.into()),
            msg_id: 51,
            channel_id: 9_000_000_001,
        }
        .into();
        assert!(
            discussion_group_request(
                false,
                DiscussionGroupChange::Link {
                    broadcast,
                    group: same_channel
                }
            )
            .is_err()
        );
    }

    #[test]
    fn personal_channel_discovery_sets_only_the_personal_filter() {
        let bytes = personal_channels_request(false).unwrap().write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ChannelsGetAdminedPublicChannels::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert!(decoded.for_personal);
        assert!(!decoded.by_location && !decoded.check_limit && !decoded.for_community_peer);
        assert!(personal_channels_request(true).is_err());
    }

    #[test]
    fn channel_color_keeps_default_and_explicit_zero_distinct() {
        let channel: types::InputChannel = ctor::InputChannel {
            channel_id: 81,
            access_hash: 9,
        }
        .into();
        for color in [None, Some(0)] {
            let bytes = channel_color_request(
                false,
                channel.clone(),
                AccentColorTarget::Profile,
                color,
                Some(9_000_000_001),
            )
            .unwrap()
            .write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::ChannelsUpdateColor::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!(*decoded.channel, channel);
            assert!(decoded.for_profile);
            assert_eq!(decoded.color, color);
            assert_eq!(decoded.background_emoji_id, Some(9_000_000_001));
        }
        assert!(
            channel_color_request(true, channel, AccentColorTarget::Messages, None, None).is_err()
        );
    }

    #[test]
    fn send_as_discovery_uses_only_the_requested_context_flag() {
        let peer: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 81,
            access_hash: 9,
        }
        .into();
        for (context, paid, live) in [
            (SendAsContext::Messages, false, false),
            (SendAsContext::PaidReactions, true, false),
            (SendAsContext::LiveStories, false, true),
        ] {
            let request = send_as_chats_request(false, peer.clone(), context).unwrap();
            let bytes = request.write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::ChannelsGetSendAs::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!(*decoded.peer, peer);
            assert_eq!(
                (decoded.for_paid_reactions, decoded.for_live_stories),
                (paid, live)
            );
        }
        assert!(send_as_chats_request(true, peer, SendAsContext::Messages).is_err());
        assert!(
            send_as_chats_request(
                false,
                ctor::InputPeerEmpty {}.into(),
                SendAsContext::Messages
            )
            .is_err()
        );
    }

    #[test]
    fn default_send_as_keeps_the_destination_and_sender_separate() {
        let peer: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 81,
            access_hash: 9,
        }
        .into();
        let sender: types::InputPeer = ctor::InputPeerSelf {}.into();
        let empty: types::InputPeer = ctor::InputPeerEmpty {}.into();
        let request = default_send_as_request(false, peer.clone(), sender.clone()).unwrap();
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesSaveDefaultSendAs::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.peer, peer);
        assert_eq!(*decoded.send_as, sender);
        assert!(default_send_as_request(true, peer.clone(), sender.clone()).is_err());
        assert!(default_send_as_request(false, peer, empty.clone()).is_err());
        assert!(default_send_as_request(false, empty, sender).is_err());
    }

    fn channel(hash: Option<i64>, min: bool) -> types::Chat {
        let flags = (u32::from(hash.is_some()) << 13) | (u32::from(min) << 12);
        let mut body = Vec::new();
        flags.write_body(&mut body);
        0u32.write_body(&mut body); // flags2
        42i64.write_body(&mut body);
        if let Some(hash) = hash {
            hash.write_body(&mut body);
        }
        "Test channel".to_owned().write_body(&mut body);
        types::ChatPhoto::ChatPhotoEmpty(types::ctor::ChatPhotoEmpty {}).write_body(&mut body);
        0i32.write_body(&mut body); // date
        types::Chat::Channel(types::ctor::Channel::read_body(&mut body.as_slice()).unwrap())
    }

    #[test]
    fn only_full_channels_with_a_hash_produce_direct_inputs() {
        assert!(input_channel_from_chat(&channel(Some(99), true)).is_none());
        assert!(input_channel_from_chat(&channel(None, false)).is_none());
        assert!(matches!(input_channel_from_chat(&channel(Some(99), false)),
            Some(types::InputChannel::InputChannel(p)) if p.channel_id == 42 && p.access_hash == 99));
    }

    #[test]
    fn participant_request_keeps_filter_and_channel() {
        let channel: types::InputChannel = types::ctor::InputChannel {
            channel_id: 42,
            access_hash: 99,
        }
        .into();
        let filter: types::ChannelParticipantsFilter =
            types::ctor::ChannelParticipantsSearch { q: "alice".into() }.into();
        let request = participants_request(channel.clone(), filter.clone(), 26, 200).unwrap();
        assert_eq!(*request.channel, channel);
        assert_eq!(*request.filter, filter);
        assert_eq!((request.offset, request.limit, request.hash), (26, 200, 0));
        assert!(participants_request(channel.clone(), filter.clone(), -1, 1).is_err());
        assert!(participants_request(channel, filter.clone(), 0, 201).is_err());
        assert!(
            participants_request(types::ctor::InputChannelEmpty {}.into(), filter, 0, 1).is_err()
        );
    }

    #[test]
    fn participant_offsets_use_raw_page_length_and_detect_overflow() {
        assert_eq!(
            ParticipantCursor::after(26, 3),
            ParticipantCursor::Offset(29)
        );
        assert_eq!(ParticipantCursor::after(29, 0), ParticipantCursor::Done);
        assert_eq!(
            ParticipantCursor::after(i32::MAX - 1, 1),
            ParticipantCursor::Offset(i32::MAX)
        );
        assert_eq!(
            ParticipantCursor::after(i32::MAX, 1),
            ParticipantCursor::Stalled
        );
    }

    fn basic_full(participants: types::ChatParticipants) -> types::MessagesChatFull {
        let mut body = Vec::new();
        0u32.write_body(&mut body);
        42i64.write_body(&mut body);
        String::new().write_body(&mut body);
        participants.write_body(&mut body);
        let notify = ctor::PeerNotifySettings::read_body(&mut &0u32.to_le_bytes()[..]).unwrap();
        types::PeerNotifySettings::from(notify).write_body(&mut body);
        let full = ctor::ChatFull::read_body(&mut body.as_slice()).unwrap();
        ctor::MessagesChatFull {
            full_chat: Box::new(full.into()),
            users: vec![],
            chats: vec![],
        }
        .into()
    }

    #[test]
    fn basic_roster_distinguishes_visible_empty_and_forbidden() {
        let visible: types::ChatParticipants = ctor::ChatParticipants {
            chat_id: 42,
            participants: vec![],
            version: 4,
        }
        .into();
        assert_eq!(
            basic_chat_participants(basic_full(visible.clone()), 42)
                .unwrap()
                .participants,
            visible
        );
        let hidden: types::ChatParticipants = ctor::ChatParticipantsForbidden {
            chat_id: 42,
            self_participant: Some(Box::new(
                ctor::ChatParticipantCreator {
                    user_id: 6,
                    rank: None,
                }
                .into(),
            )),
        }
        .into();
        assert_eq!(
            basic_chat_participants(basic_full(hidden.clone()), 42)
                .unwrap()
                .participants,
            hidden
        );
        assert!(matches!(
            basic_chat_participants(
                basic_full(
                    ctor::ChatParticipantsForbidden {
                        chat_id: 99,
                        self_participant: None,
                    }
                    .into()
                ),
                42
            ),
            Err(ClientError::UnexpectedResponse)
        ));
    }

    #[test]
    fn basic_group_count_uses_only_the_exact_basic_group_record() {
        let mut chat = ctor::Chat {
            creator: false,
            left: false,
            deactivated: false,
            call_active: false,
            call_not_empty: false,
            noforwards: false,
            id: 42,
            title: "group".into(),
            photo: Box::new(ctor::ChatPhotoEmpty {}.into()),
            participants_count: 7,
            date: 0,
            version: 0,
            migrated_to: None,
            admin_rights: None,
            default_banned_rights: None,
        };
        let reply = |chats| -> types::MessagesChats { ctor::MessagesChats { chats }.into() };
        assert_eq!(
            basic_chat_member_count(
                &reply(vec![ctor::ChatEmpty { id: 5 }.into(), chat.clone().into()]),
                42
            )
            .unwrap(),
            Some(7)
        );
        assert_eq!(
            basic_chat_member_count(
                &reply(vec![
                    ctor::ChatForbidden {
                        id: 42,
                        title: "hidden".into(),
                    }
                    .into()
                ]),
                42
            )
            .unwrap(),
            None
        );
        assert!(matches!(
            basic_chat_member_count(&reply(vec![chat.clone().into()]), 99),
            Err(ClientError::UnexpectedResponse)
        ));
        chat.participants_count = -1;
        assert!(matches!(
            basic_chat_member_count(&reply(vec![chat.into()]), 42),
            Err(ClientError::UnexpectedResponse)
        ));
    }

    fn full_channel(count: Option<i32>) -> types::ChatFull {
        let mut body = Vec::new();
        u32::from(count.is_some()).write_body(&mut body);
        0u32.write_body(&mut body);
        42i64.write_body(&mut body);
        String::new().write_body(&mut body);
        if let Some(count) = count {
            count.write_body(&mut body);
        }
        for _ in 0..3 {
            0i32.write_body(&mut body);
        }
        types::Photo::from(ctor::PhotoEmpty { id: 0 }).write_body(&mut body);
        let notify = ctor::PeerNotifySettings::read_body(&mut &0u32.to_le_bytes()[..]).unwrap();
        types::PeerNotifySettings::from(notify).write_body(&mut body);
        Vec::<types::BotInfo>::new().write_body(&mut body);
        0i32.write_body(&mut body);
        ctor::ChannelFull::read_body(&mut body.as_slice())
            .unwrap()
            .into()
    }

    #[test]
    fn total_channel_count_distinguishes_zero_absent_invalid_and_mismatched() {
        assert_eq!(
            channel_member_count(&full_channel(Some(0)), 42).unwrap(),
            Some(0)
        );
        assert_eq!(channel_member_count(&full_channel(None), 42).unwrap(), None);
        assert!(matches!(
            channel_member_count(&full_channel(Some(-1)), 42),
            Err(ClientError::UnexpectedResponse)
        ));
        assert!(matches!(
            channel_member_count(&full_channel(Some(8)), 99),
            Err(ClientError::UnexpectedResponse)
        ));
    }
}
