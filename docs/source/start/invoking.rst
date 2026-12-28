..
   auragram - Telegram MTProto API Client Library for Rust
   Copyright (C) 2026-present irisXDR <https://github.com/irisXDR>

   This file is part of auragram.

   auragram is free software: you can redistribute it and/or modify
   it under the terms of the GNU Affero General Public License v3.0 as published
   by the Free Software Foundation, either version 3 of the License, or
   (at your option) any later version.

   auragram is distributed in the hope that it will be useful,
   but WITHOUT ANY WARRANTY; without even the implied warranty of
   MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
   GNU Affero General Public License v3.0 for more details.

   auragram is inspired from Pyroblack <https://github.com/eymarv/pyroblack>

   You should have received a copy of the GNU Affero General Public License v3.0
   along with auragram.  If not, see <http://www.gnu.org/licenses/>.

Invoking methods
================

Start with ``Client`` and the helpers under ``auragram::methods``, for example ``methods::messages`` or ``methods::chats::channels``. Existing aliases such as ``auragram::messages`` continue to work.

Use ``Client::resolve_peer_ref`` to resolve a username or known peer before passing an ``InputPeer`` to a method. Telegram may require an account-specific access hash; a numeric ID alone does not always resolve.

On a numeric cache miss, resolution queries the corresponding Telegram
endpoint for a user, basic group, or channel. Use a positive user ID, a
negative basic-group ID, or a signed channel ID from ``signed_channel_id``.
User sessions retain a first-dialog-page fallback; bot sessions do not
request dialogs. Telegram still decides which peers the account can access.

For a phone number, use ``contacts::resolve_phone`` explicitly with a user
session and international digits (an initial ``+`` is optional). Numeric strings
passed to ``resolve_peer_ref`` are still peer IDs. Telegram applies the target's
privacy settings, so no result is not proof the number is unregistered. The
helper does not store phone numbers and waits at least three seconds between
an attempt ending and the next starting on the same client.

Every typed invoke response feeds the peer cache automatically:
top-level ``users`` and ``chats`` carried by a response, including entities
nested one level down inside an embedded updates object, are stored without
manual extraction. Creating a chat or fetching a participant list therefore
makes the involved peers resolvable immediately. Byte-level
``invoke_serialized`` calls cannot be scanned and do not populate the cache.

Partial Telegram user and channel objects (``min``) do not populate or
replace the general-purpose peer cache. A peer seen only as a partial object
may still need to be resolved, for example by username. This rule applies to
new cache writes; existing entries are replaced when a full record is learned.

If a user session saw a partial peer in an accessible message, create a
``messages::MessagePeerContext`` from that message's chat and ID, then build
an ``InputPeer``, ``InputUser``, or ``InputChannel`` for the target. For
example, pass the result of ``context.input_user(user_id)`` to
``contacts::get_users_with_inputs``. The reference is scoped to the same
account and message; Telegram validates it and may refuse it if the message
is unavailable. Bots should not rely on ``FromMessage`` constructors.

Use ``contacts::get_common_chats`` from a user session to fetch the first
page of chats you share with a resolved ``InputUser`` (up to 100 entries).
``contacts::get_common_chats_page`` retains the raw response and any reported
total. Its ``max_id`` is a bare Telegram chat ID, not a signed peer ID; pass
0 for the initial page.

Use ``contacts::search_contacts`` to query Telegram for matching peers
without searching the local address book. It preserves the server's
separate result lists and related peers. ``contacts::get_contacts_count``
counts records in the account's returned contact list. Use
``contacts::set_contact_note`` to replace a private note with styled
text, or pass ``None`` to clear it. All three helpers require a user
session.

Use ``contacts::BlocklistPager`` from a user session to read the main or
story blocklist. It preserves Telegram's block timestamps, user and chat
records, and any reported count. You can start at an offset and cap the
number of records returned. Changes to the blocklist can shift the
offsets between requests. ``contacts::get_blocked`` still fetches one
page.

Use ``account::update_birthday`` to set a profile birthday with or
without a year, or pass ``None`` to remove it. This does not change
birthday visibility. From a user session,
``account::set_main_profile_tab`` and
``channels::set_main_profile_tab`` choose which tab opens first on your
own or a channel's profile, respectively. Telegram checks which tabs
are available and whether you can change the channel.

Use ``account::add_profile_audio`` to put an existing Telegram audio
document first on your profile, ``account::remove_profile_audio`` to
remove it, or ``account::set_profile_audio_position`` to move it after
another saved track. ``account::update_profile_audio`` is the shared
lower-level form. An anchor must already be on the profile. These
user-session helpers do not upload local files or change music privacy.
``account::get_profile_audio_page`` returns the ordered documents
visible to the session without downloading files.
``account::get_profile_audio_ids`` returns the account's own unordered
IDs. Both lookups preserve Telegram's not-modified responses.

For local audio, use ``transfers::upload_file`` or
``transfers::upload_bytes`` and pass the upload to
``transfers::add_uploaded_profile_audio``. Supply the filename, MIME
type, and duration, plus optional title, performer, and an uploaded
thumbnail. This registers the audio and places it first on your
profile without sending a chat message.

Use ``chats::set_direct_messages_price`` to enable paid direct messages
for a broadcast channel and set the per-message Stars price. Disabling
stops new direct messages without deleting existing topic history.
Telegram enforces administrator permissions and monetization eligibility.

Use ``messages::SavedDialogPager`` with the linked direct-message
group as the parent peer to list the topics inside a channel's
direct-message group lazily. Each sender appears as one topic with raw
unread state, paid-message exceptions, and top message preserved;
cursor anomalies fail explicitly instead of looping. Use
``messages::read_direct_message_topic``,
``messages::mark_direct_message_topic_unread``, and
``messages::get_saved_dialogs_by_id`` for the remaining topic
operations. Use ``messages::compose_text_with_ai`` to rewrite styled text with
Telegram's AI writing assistant, optionally translating, adding emoji,
or applying a named tone. ``messages::fix_text_with_ai`` proofreads
without other composition controls. Both require a user session and
never modify messages.

Use ``messages::delete_saved_history`` to delete a Saved Messages
dialog's history or, with the monoforum as parent, a direct-message
topic's history. ``max_id`` is the inclusive upper bound and zero
deletes everything; deletion is destructive and not retried. All
require a user session.

Use ``chats::get_chat`` for a unified full-information lookup: users
route through their native method, while groups and channels return the
shared full-chat shape with associated entities cached.
``chats::get_chat_member`` looks up one member of a basic group,
supergroup, or channel. Channels answer through their per-member wire
method and propagate ``USER_NOT_PARTICIPANT``; basic groups are scanned
locally from the full participant list, where ``None`` means the user is
not in the returned list.

Use ``messages::delete_chat_history`` from a user session to delete a
chat's history up to a message cutoff. Channels and supergroups route to
their native deletion, while private chats and basic groups additionally
support clearing only the current user's view and date bounds. Options a
chat type cannot represent are rejected locally, and the mutation is not
retried.

Use ``bots::answer_web_app_query`` to answer a Web App query with a
prepared inline result sent back to the originating chat. The query ID
is short-lived, so the request is not retried; bots only.

Use ``stories::activate_story_stealth_mode`` from a user session to
hide story views: erasing the last 30 minutes of view records, hiding
new views for the next hour, or both. Telegram's cooldown state is
preserved in the returned updates, and the mutation is not retried.

Bots can now invoke any query scoped to a business connection with
``client.invoke_with_business_connection``, exactly as if the connected
business account performed it; use the ``_and_retry`` variant with
``RetryPolicy::Never`` for mutations. Built on it,
``business::get_business_account_star_balance`` reads the connected
account's Stars balance, and ``payments::transfer_business_account_stars``
moves Stars from the business account to the bot through the safe
composed payment flow.

``business::delete_business_messages`` deletes business chat messages
for everyone through the connection, never retried.

Use ``messages::send_paid_media`` to post media behind a Stars
paywall: callers upload or construct the extended media first, buyers
pay the price to reveal it, and the opaque payload echoes back in
purchase updates for reconciliation. The mutation is not retried.

Use ``bots::answer_chat_join_request_query`` for a bot to approve,
decline, queue, or continue a join request in a web view. Query
identifiers are short-lived and answers are not retried. Use
``payments::edit_user_star_subscription`` for a bot to cancel or restore
a user's Stars subscription by charge identifier; neither operation
refunds past payments.

Use ``bots::answer_guest_query`` to answer guest-chat queries from a
channel's direct messages with prepared inline results. Query
identifiers are short-lived and answers are not retried.

Use ``bots::get_collectible_item_info`` to look up Fragment purchase
information for a collectible username or anonymous phone number,
preserving purchase date, fiat and crypto amounts, and the Fragment URL.

Use ``payments::send_invoice`` to send payment invoices with validated
line items, purchase-data collection flags, tips, and recurring
subscription periods. Stars invoices use the ``XTR`` currency with an
empty provider; the payload is required for payment reconciliation, and
the send composes the existing media pipeline.

Use ``payments::send_gift_purchase_offer`` to make a binding timed
offer on someone's unique gift, ``payments::process_gift_purchase_offer``
to accept or decline a received one, and ``payments::get_ton_balance``
for the account's TON balance, which Telegram exposes only through the
transaction-list method.

Use ``payments::get_star_gift_active_auctions`` and
``payments::get_star_gift_auction_state`` for auction discovery and live
state with version-based refreshes, ``payments::place_gift_auction_bid``
for new bids with optional sender hiding and a recipient message, and
``payments::increase_gift_auction_bid`` to raise an existing bid.
Bidding payments are never retried; after a timeout, check the auction
state before trying again.

Use ``payments::search_gifts_for_resale`` to browse resale listings
with ordering, currency, crafting, and attribute filters while
preserving Telegram's continuation token, and
``payments::set_star_gift_resale_price`` to list one of your unique
gifts or delist it with ``None``.

Use ``payments::get_star_gift_upgrade_preview`` and
``payments::get_star_gift_upgrade_variants`` to inspect upgrade outcomes
before paying, ``payments::get_unique_star_gift_value_info`` for a unique
gift's value information, ``payments::drop_star_gift_original_details``
to irreversibly remove original purchase details for a Stars fee, and
``payments::suggest_birthday`` to prompt a contact to share their
birthday without changing it directly.

Use ``payments::gift_premium_with_stars`` to gift Telegram Premium paid
in Stars, ``payments::set_star_subscription_canceled`` to cancel or
resume a Stars subscription, and ``payments::reuse_star_subscription``
to pay a failed renewal. Payment operations are never retried.

Use ``messages::send_paid_reaction`` from a user session to add a paid
Stars reaction to a message, optionally hiding the sender or appearing
as a channel. It spends Stars and is never retried, so after a timeout
check the message reactions before trying again.

Use ``payments::send_star_gift`` to send a catalog gift to a user or
channel. The required payment-form step is composed internally, and the
payment itself is never retried because it spends Stars; after a
timeout, check recent transactions before trying again. Optional sender
hiding, upgrade payment, and a styled message are supported.

Use ``payments::hide_star_gift`` and ``payments::show_star_gift`` to
control whether a saved star gift appears on a profile, and
``payments::set_pinned_star_gifts`` to replace the pinned set with an
exact ordered list. None of these transfer, convert, or discard gifts,
and none are retried.

Use ``account::get_password_hint`` for the current hint,
``account::send_recovery_code`` to email a recovery code to the account's
recovery address, and ``account::recover_password`` to exchange that
single-use code for a login authorization. Emailing and redeeming codes
are real side effects, so neither request is retried; after recovery, set
a new password with ``account::enable_cloud_password``.

Use ``account::enable_cloud_password`` to turn on two-step verification
with an optional public hint and recovery email,
``account::change_cloud_password`` to replace the password and hint, and
``account::remove_cloud_password`` to turn it off. All three fetch the
live password state, generate fresh KDF salts locally, and prove the
current password through SRP where one exists; passwords never leave
the client. Enabling fails locally when a password is already set, and
changing or removing fails when none is. These user-only mutations are
not retried.

Use ``account::get_default_emoji_statuses`` from a user session to fetch
the default profile emoji status catalog. Reuse the returned hash to
check for changes. ``account::set_emoji_status`` accepts a custom emoji
or an already owned collectible gift with optional expiration in Unix
seconds. Pass ``None`` to clear the status. Telegram enforces eligibility
and ownership.

Use ``account::get_accent_colors`` to fetch Telegram's message or
profile palettes, keeping a separate cache hash for each catalog. Pass a
palette ID, not an RGB value, to ``account::update_color`` or
``channels::update_color``. Account message accents can use an eligible
collectible gift; collectible profile palettes are set through emoji
status instead. Changing a profile palette may remove a collectible
emoji status. Supergroups support only profile palettes. Telegram checks
Premium, permissions, and boost requirements.

Use ``channels::get_personal_channels`` from a user session to list the
public broadcast channels Telegram allows you to feature on your
profile. Pass an eligible channel to ``account::set_personal_channel``,
or pass ``None`` to remove the profile link. Removing the link does not
change or delete the channel.

Use ``photos::UserPhotoPager`` to read profile photo history for a resolved
``InputUser`` one page at a time. Raw pages include video variants and
related user records. ``photos::get_user_photos_count`` returns Telegram's
reported visible count. For a group or channel,
``photos::get_chat_photo_changes_count`` returns the search counter for
photo-change messages, including its ``inexact`` flag; it is not a count of
unique photos. User sessions can browse the corresponding service messages
with ``ChatSearchPager`` and ``InputMessagesFilterChatPhotos``.

Use ``photos::get_current_chat_photo`` for the current group or channel
photo. ``photos::ChatPhotoHistory`` yields that photo first, then older
photo changes for user sessions. It skips removed photos and repeated
references to the current photo. For bots it only fetches the current photo.

Use ``photos::set_chat_photo`` to replace a group or channel photo with an
existing ``InputChatPhoto`` reference, and ``photos::delete_chat_photo`` to
remove it. Users and bots can call both operations; Telegram enforces
administrator rights. For new local media,
``transfers::set_chat_photo_from_file`` and
``transfers::set_chat_video_from_file`` upload static or square-video
avatars. To use bytes or explicit progress and cancellation, upload first,
then pass ``transfers::uploaded_chat_photo`` or
``transfers::uploaded_chat_video`` to ``photos::set_chat_photo``. A static
file, video, or sticker markup is mutually exclusive on the wire.

Use ``stories::StoryFeedPager`` to read the active story feed from a user
session. Choose ``StoryFeed::Main`` or ``StoryFeed::Hidden`` and call
``next_page`` until it returns ``None``. Pages preserve raw story entries
grouped by peer, including skipped and deleted entries. Save the final
page's state to check for membership changes with
``StoryFeedPager::refresh`` on the same account and feed; a refresh does not
replace live story updates. Reading the feed does not mark stories read or
viewed.

Use ``stories::StoryArchivePager`` to browse archived stories for yourself
or a channel where Telegram allows you to edit stories. It follows the last
story ID until Telegram returns an empty page. Raw pages preserve skipped
and deleted stories. A stalled cursor reports an error rather than silently
ending the scan. ``stories::get_archived_stories`` still fetches one page.

Use ``stories::PinnedStoryPager`` to browse a profile's pinned stories.
Pages preserve Telegram's display order and featured IDs. Pagination skips
featured IDs when choosing its next offset. If a small first page contains
only featured stories, the pager may repeat it with a larger limit before
continuing. ``stories::get_pinned_stories`` still fetches one page.

Use ``stories::set_featured_stories`` from a user session to replace the
ordered list at the top of a profile. The stories must already be on the
profile. An empty list clears only the featured section. Use
``stories::set_stories_pinned`` to add or remove stories from the profile
itself.

Use ``stories::StoryViewsPager`` to browse interactions on a story you
posted as a user. ``StoryViewsOptions`` supports contacts-only filtering,
search, and prioritizing reactions or forwards. Pages preserve Telegram's
counters, viewer records, public forwards and reposts. The pager follows
Telegram's opaque offsets; it does not mark stories read or viewed.
Telegram controls who can see viewer records and how long those records
are available.

For a channel or supergroup story, admins can use
``stories::StoryReactionsPager`` to browse reactions, public forwards and
reposts. It supports filtering by reaction and prioritizing forwards. It
does not return viewer records.

Use ``stories::view_stories`` from a user session to report stories the user
actually watched. Pass up to 200 distinct story IDs from a single poster.
This does not advance the read position; use ``stories::read_stories`` for
that. Listing stories does neither. View reports are not automatically
retried after an ambiguous transport failure.

To list more than one page of dialogs from a user session, construct
``methods::chats::dialogs::DialogPager::new(client, Some(0), 100)`` and call
``next_page().await?`` until it returns ``None``. Use ``Some(1)`` for archived
dialogs. Each page retains Telegram's raw dialogs and related records. The
list can change between requests; entries may repeat and the pager is not a
snapshot. If the server provides no usable continuation or repeats a cursor,
the last page remains available and the next call returns an error. The
existing ``contacts::get_dialogs`` still fetches a single page.

Use ``methods::chats::dialogs::get_dialogs_count`` to count main or archived
entries without scanning pages. Its ``pinned_only`` option counts the entries
returned by ``folders::get_pinned_dialogs``. For specific peers, use
``methods::chats::dialogs::get_peer_dialogs`` with explicit ``InputDialogPeer``
values. These read helpers are for user sessions and do not advance the
client's update checkpoints.

Use ``folders::create_folder`` from a user session to create a chat
folder from a ``folders::FolderDefinition``; Auragram allocates the first
free ID in Telegram's 2-255 custom range and returns it. The definition
covers a plain or styled title, custom-emoji animation, icon, color,
pinned/included/excluded peers, category flags, and exclusion flags.
``folders::update_folder`` replaces a folder's full definition rather
than merging fields, ``folders::get_folders`` lists custom folders and
resolves their referenced peers in chunks of 100 to warm the cache,
``folders::delete_folder`` removes one without archiving its chats, and
``folders::reorder_folders`` replaces the display order.
``folders::toggle_folder_tags`` controls the Premium colored-tags
preference account-wide. All of these are user-only; mutations are not
retried.

Use ``folders::create_folder_invite_link`` to share part of a folder,
passing the eligible chats and a name of at most 32 characters.
``folders::get_chats_for_folder_invite_link`` returns the pinned and
included peers of an eligible folder, or an empty list when exclusion
or category flags make it ineligible. Existing links are managed with
``folders::edit_folder_invite_link`` (omitted fields stay unchanged),
``folders::delete_folder_invite_link``, and
``folders::get_folder_invite_links``; ``folders::export_folder_link``
shares every pinned and included chat in one call. Recipients use
``folders::check_folder_invite`` to inspect a link without joining,
``folders::join_folder`` to add every covered chat, and
``folders::leave_folder`` with the ``keep_chats`` choice. All of these
take the bare invite slug rather than a full URL.

Use ``messages::ChatHistory::with_options`` with ``messages::HistoryOptions``
to read chat history newest first in bounded pages. Set ``total_limit`` for
a cap across all pages, ``min_id`` and ``max_id`` for exclusive ID bounds,
and ``offset_id``, ``offset_date``, or ``add_offset`` to position the first
request. An overlapping page skips already passed IDs; a page that cannot
advance is an error. The existing ``messages::history`` function still
interprets its limit as the page size, not a total cap.

For oldest-first traversal, use ``ChatHistory::with_order`` with
``messages::HistoryOrder::OldestFirst``. It still fetches one page at a time.
A nonzero ``offset_id`` starts on its newer side, before applying
``add_offset``. With no explicit ID, ``offset_date`` positions the initial
window by date instead. ID bounds remain exclusive in either direction.

Use ``messages::ChatHistory::replies`` to traverse a discussion thread or a
channel post's comments from newest to oldest. Pass the resolved peer that
contains the root message or post, and its message ID. The iterator keeps
that root fixed and continues using the returned reply IDs. ``HistoryOptions``
controls the starting offsets, ID bounds, and total cap. This is a user-session
operation; the existing ``messages::get_replies`` still fetches one page.

Use ``channels::set_chat_title`` and ``channels::set_chat_description``
for basic groups, supergroups, and channels. Users and bots can call them;
Telegram enforces administrator rights and length limits.
``channels::set_chat_username`` is user-only and accepts ``None`` or an
empty string to clear a supergroup or channel username.

Use ``channels::set_chat_permissions`` to replace the default permissions
of a basic group or supergroup. ``channels::ChatPermissions`` uses allow
semantics and starts fully restricted; enable individual actions or use
``with_media_messages`` for all media kinds. When independent permissions
are disabled, Auragram applies Telegram's compatibility implications and
encodes the result with modern granular wire flags rather than legacy broad
deny flags.

Use ``channels::create_group`` from a user session to create a basic
group with an initial member list, which may be empty. The optional
message auto-delete time is in seconds; pass 0 to leave it disabled.
Use ``channels::create_supergroup`` or ``channels::create_channel`` for
channel types instead. ``channels::delete_supergroup`` irreversibly
deletes a supergroup or channel you own, and
``channels::delete_user_history`` removes every message one participant
sent in a supergroup without banning them. Telegram does not error when
nothing is deleted: inspect ``pts_count`` in the raw result, where zero
means no messages were removed. All three mutations are user-only,
non-retrying, and return raw Telegram results.

Use ``channels::add_chat_members`` to add users to a basic group,
supergroup, or channel. Basic groups invite each user with a separate
request, where ``forward_limit`` controls how many recent messages new
members can see; supergroups and channels invite everyone in one
request and ignore that limit. One raw result is returned per request.
A per-user error stops the sequence, so earlier users may already have
been added. This user-only mutation is not retried.

Use ``channels::join_chat`` with ``ChatJoinTarget::Peer`` or
``InviteHash`` to join a supergroup or channel. This is user-only. Auragram
does not resolve usernames or URLs implicitly, and preserves Telegram's
join-result webview instead of opening it automatically. Use
``channels::leave_chat`` to leave a basic group, supergroup, or channel. For
a basic group, ``delete`` also deletes local history after leaving; if that
second user-only request fails, the leave has already happened.
``channels::mark_chat_unread`` marks a dialog unread without changing
message read positions.

Use ``channels::ban_chat_member`` to ban or remove a member. Basic groups
use member removal, and ``BanChatMemberOptions::revoke_messages`` controls
history deletion only there. Supergroups and channels deny message viewing
until ``until_timestamp``; Telegram treats short or very long durations as
permanent. Use ``channels::unban_chat_member`` to remove a supergroup or
channel ban without adding the participant back, and
``channels::restrict_chat_member`` with ``ChatPermissions`` to restrict or
restore individual actions. Users and bots can call these where Telegram
grants administrator rights. Raw update envelopes are returned.

Use ``channels::promote_chat_member`` with ``channels::ChatPrivileges``
to promote or demote a supergroup or channel administrator. The default
privileges enable only general management; ``ChatPrivileges::none`` is
suitable for demotion. Promotion first reads the participant and preserves
an existing administrator title, returning lookup errors instead of silently
clearing it. Use ``channels::set_administrator_title`` to change an owner or
administrator title without changing rights, and
``channels::set_chat_member_tag`` for a regular member tag. Raw update
envelopes are returned.

Use ``channels::transfer_chat_ownership`` from a user session to transfer
a basic group, supergroup, or channel to another user. Auragram fetches the
account's current 2FA password state with ``account::get_password`` and
computes the SRP check locally before invoking Telegram's modern
``messages.editChatCreator`` method. Telegram enforces ownership, mutual
contact, password and session freshness, and new-owner eligibility. The raw
update envelope is returned and the mutation is not retried.

Use ``messages::pin_chat_message`` to pin one message from a user or bot
session where Telegram grants permission. ``PinMessageOptions`` can disable
the member notification or pin a private-chat message for both sides; by
default private pins are local to the current account. Use
``messages::unpin_chat_message`` for one message, with ``None`` selecting
the most recently pinned message, or ``unpin_all_chat_messages`` to clear a
chat or one forum topic. These helpers return raw Telegram results and do
not extract or synthesize service messages.

Use ``messages::delete_message_reaction`` to remove one participant's
reaction from a message, or ``messages::delete_all_message_reactions``
to remove up to 10,000 recent reactions by that participant.
``messages::ReactionParticipant`` keeps user actors and channel actors
distinct. Users and bots can call these where Telegram grants the
required administrator right.

Use ``channels::get_similar_channels`` from a user session to list
channels Telegram recommends as similar to a given channel, preserving
the server's ordering. ``channels::get_chat_online_count`` reads how
many members are currently online in a group; Telegram only tracks this
for smaller groups. Use ``contacts::get_top_chats_page`` with a typed
``contacts::TopChatCategory`` for frequently-used-chat listings,
reusing the server hash for cached refreshes; a disabled or
not-modified result is preserved rather than treated as empty.
``contacts::get_nearby_chats`` queries location-based supergroups
without broadcasting the account's own location, though Telegram has
disabled that feature server-side. All four lookups are user-only and
read-only.

Use ``notifications::update_chat_notifications`` with a
``notifications::ChatNotificationUpdate`` to mute or unmute one chat,
optionally until a Unix timestamp, and to toggle story notifications,
sender hiding, or message previews independently. Changing only
unrelated settings never rewrites an existing mute expiry.
``channels::get_chat_settings`` reads a peer's raw settings without
changing them, and ``channels::get_created_chats`` lists either
recently inactive chats or administered public channels through
``channels::CreatedChatsQuery``. All three are user-only operations.

Use ``channels::get_suitable_discussion_chats`` from a user session to
list discussion group candidates. ``channels::set_chat_discussion_group``
links a broadcast to a supergroup or unlinks it from either side.
Linking lets Telegram automatically forward new channel posts to the
discussion group. Basic groups must be upgraded first, and the group
must allow new members to see old messages. Auragram does not migrate
groups or change history visibility automatically.

Use ``channels::toggle_join_to_send`` with ``true`` to require
membership before commenting in a discussion group. This is separate
from approving join requests. ``channels::toggle_pre_history_hidden``
and ``channels::toggle_participants_hidden`` control whether new
members can see earlier history and whether the member list is
visible, respectively. These user-session helpers return Telegram's
updates or errors, including permission and eligibility errors.

Use ``channels::revoke_chat_invite_link`` to revoke a link; when it was
the primary link, the raw result carries Telegram's replacement.
``channels::get_chat_admins_with_invite_links`` lists administrators who
created links, ``channels::get_chat_admin_invite_links_page`` reads one
page of an administrator's active or revoked links with the composite
date-and-link cursor in ``channels::AdminInviteLinksQuery``, and
``channels::get_chat_admin_invite_links_count`` reads the server total.
``channels::delete_chat_admin_invite_links`` removes every revoked link
of one administrator. For joiners, ``channels::get_chat_invite_link_joiners_page``
and ``channels::get_chat_invite_link_joiners_count`` use the composite
date-and-user cursor in ``channels::InviteLinkJoinersQuery``. Link
management is user-only except revocation, which bots may also call
with administrator rights.

Use ``channels::ChatJoinRequestsPager`` from a user session to read
pending join requests for a group or channel. You can search by user
or scope the list to one invite link, but not both. Raw pages preserve
request descriptions, associated users, and Telegram's count. The
pager uses the last request's date and user together and continues
past short pages. It never approves or declines a request.

Use ``channels::ChannelAdminLogPager`` from a user session to read a
channel or supergroup's recent admin log. ``AdminLogQuery`` can search
text, restrict the high-level event categories in ``AdminLogEventFilter``,
limit events to selected administrators, or start before an exclusive event
ID. Raw pages preserve the event actions plus associated users and chats.
The pager follows strictly decreasing event IDs and never changes the log.
Telegram limits retention and enforces administrator access.

From a user session, ``channels::toggle_anti_spam`` controls
Telegram's native supergroup filter. Use ``channels::toggle_signatures``
for channel post attribution, ``channels::toggle_auto_translation``
for channel-wide translation, and
``channels::restrict_sponsored_messages`` to disable or re-enable ads
on an eligible channel. Telegram enforces permissions, participant
counts, and boost requirements where applicable. By contrast,
``channels::toggle_view_forum_as_messages`` only changes the current
account's synced forum view, not forum mode or other members' views.

Use ``channels::set_slow_mode`` from a user session to change a
supergroup's slow-mode delay; pass ``None`` or zero seconds to disable it.
Use ``messages::set_chat_message_auto_delete_time`` to change chat-wide
automatic deletion, with zero disabling deletion. Use
``messages::set_chat_protected_content`` to enable or disable chat-wide
content protection. In a private chat, disabling protection enabled by
the other user can send a request instead of changing the state
immediately. These helpers return Telegram's raw updates and do not
interpret or synthesize the resulting service messages.

In a private chat, use
``messages::process_chat_protected_content_disable_request`` with
``ContentProtectionRequestDecision::Accept`` or ``Refuse`` to answer a
request to disable protection. Accepting sends ``enabled = false``;
refusing sends ``enabled = true``. Telegram expires the request after a
successful answer and rejects reused or expired request message IDs.

Use ``messages::get_discussion_root`` to find the thread starter for a channel
post or discussion thread. The returned peer and message ID are a pair: for
channel comments they refer to the linked group, not the original post. The
helper does not join any chat or change posting permissions. Use
``messages::get_discussion_message`` for the raw response and read metadata.

Use ``stickers::get_saved_gifs`` from a user session to list saved
animations. Pass ``0`` for the full list, or reuse the returned hash to
check for changes. A not-modified response leaves the caller's cached
list current. ``stickers::save_gif_from_document`` saves or removes a
received document using its existing file reference without downloading
it. If Telegram reports an expired reference, fetch the document again
before retrying.

Use ``business::get_business_connection`` when a bot receives a business
update but has not seen the corresponding connection update. Pass the
connection ID exactly as received. The returned record includes the
rights, disabled state, and data center. Track later
``UpdateBotBusinessConnect`` updates instead of polling. The lookup does
not dispatch the returned update or advance update checkpoints.

Use ``messages::get_message_by_link`` for public or private ``t.me``
message links, including forum topic paths. With a user session, a
``?comment=`` link fetches the specified comment in the linked
discussion group. An unrelated or missing comment is not replaced with
the original post. The lookup does not join either chat. Links to other
Telegram objects are not supported. Use ``messages::export_message_link`` from a
user session to get Telegram's link and embed HTML for a channel or
supergroup message. ``MessageLinkOptions`` can include the album or
thread context. Exporting does not change access.

For user sessions, ``messages::get_history_count`` and
``messages::get_replies_count`` return Telegram's reported chat or thread
count with a single request. Treat this as server-reported, not an exact
scan; Telegram can undercount private and basic group histories. Use
``messages::get_scheduled_history`` for the whole scheduled queue, or
``messages::get_scheduled_messages`` to look up specific scheduled IDs in
that chat. Sent message IDs are not scheduled IDs.

Use ``messages::edit_scheduled_text`` to change the text or caption of a
queued message. Pass the queue ID and the desired Unix timestamp in seconds
(the existing timestamp to keep the send time). You can select a text format
or provide explicit entities. Use ``messages::send_scheduled_messages_now``
to send immediately instead.

Use ``messages::get_message_read_participants`` from a user session to
fetch reader IDs and timestamps for a message in an eligible group or
supergroup. Telegram limits this to small groups and recent messages. For
an outgoing private message, ``messages::get_outbox_read_date`` returns
the exact read time in Unix seconds when available. Privacy restrictions,
expired receipts, and unread private messages remain Telegram RPC errors.
Neither lookup marks a message as read.

Use ``messages::MessageReactionsPager`` and ``messages::PollVotesPager``
from a user session to read who reacted or voted where Telegram exposes
those records. You can filter by reaction or by the poll answer's raw
option bytes. Pages preserve raw records, counts, and related peers;
resume with a continuation token only for the same account, chat,
message, and filter. Privacy and eligibility errors remain Telegram RPC
errors. Neither pager changes votes or marks anything read.

Use ``messages::GlobalSearchPager`` with ``messages::GlobalSearchOptions``
to search across chats from a user session. Options support a message filter,
main/archive selection, a chat type, and date bounds. Call ``next_page()``
to get raw Telegram result pages, including related users and chats. Search
results can change between pages. If the last result cannot provide a usable
continuation or the cursor repeats, the pager returns that page but reports
an error on the next call. ``messages::search_global_count`` returns the
server-reported count without walking the pages; it can be inexact. The
existing ``messages::search_global`` remains a single-page helper.

For a specific chat, use ``messages::ChatSearchPager`` with
``messages::ChatSearchOptions`` to search by sender, forum topic, Saved
Messages dialog or reaction tags, media filter, and date or ID bounds.
Telegram determines which filter combinations it supports. The pager starts
at the newest match unless positioned with ``with_offset``; the relative
offset applies only to the first request. It returns raw pages and reports a
stalled offset on the next call. ``messages::search_messages_count`` uses the
same filters without walking the pages. The existing
``messages::search_messages`` remains a single-page helper.

Use ``topics::toggle_forum_topics`` from a user session to enable or
disable forum mode for a supergroup. ``ForumMode::Enabled`` takes the
tab and sidebar settings supported by the bundled layer. This changes
the group setting, not an individual topic. Telegram enforces ownership
and group eligibility, and RPC errors are returned unchanged.

Use ``topics::edit_general_topic`` to rename a forum's built-in General
topic, and ``close_general_topic``, ``reopen_general_topic``,
``hide_general_topic``, or ``unhide_general_topic`` to change its state.
These helpers always use Telegram's fixed ``GENERAL_TOPIC_ID`` and do not
affect other topics or forum mode. Users and bots can call them; Telegram
enforces administrator rights.

Use ``topics::get_forum_topic_icon_stickers`` to get Telegram's default
topic icons with their sticker set metadata. Reuse the sticker set hash
to check for changes. Use ``stickers::get_custom_emoji_stickers`` to
look up as many as 200 custom emoji document IDs at once. Both work for
users and bots and return metadata without downloading files.

Use ``topics::ForumTopicPager`` to list or search a forum's topics from a
user session. ``topics::ForumTopicFilters`` can match a title, custom emoji
icon, or open/closed status. Pages preserve Telegram's raw records and can
be smaller than requested. Pagination uses the ordering returned by Telegram;
topics may move or repeat while the forum changes. If a cursor stalls, the
last page is preserved and the next call returns an error.
``topics::get_forum_topics_count`` reports the matching count without scanning
pages. The existing ``topics::get_forum_topics`` still fetches one page.

Use ``messages::ChatHistory::saved`` to read a Saved Messages dialog or a
channel direct-message topic from a user session. Pass ``None`` for the
parent when reading Saved Messages, or ``Some(monoforum_peer)`` for the
channel's linked direct-message group, not the broadcast channel itself.
Pass the dialog or topic peer separately. The traversal uses the same
history bounds, total limit, and ordering controls as ordinary chat history.
``messages::get_saved_history_count`` returns Telegram's reported count, and
``messages::get_saved_dialogs_by_id`` fetches metadata for selected peers
without scanning the dialog list.

To discover the peers to pass to those helpers, use
``messages::SavedDialogPager`` with the same parent scope. It preserves raw
Saved Messages dialogs or channel direct-message topics. Pinned dialogs are
included on the first page only. The list can change between requests; an
unusable or repeated continuation is reported on the next call, after the
last page is delivered. ``messages::get_saved_dialogs_count`` returns the
server-reported dialog or topic count without scanning pages.

Use ``messages::read_direct_message_topic`` to mark messages read through a
specific ID in a direct-message topic (or pass 0 for the whole topic).
``messages::mark_direct_message_topic_unread`` sets or clears the manual
unread mark without advancing the read position. Use
``messages::get_dialog_unread_marks`` with the monoforum peer to list manually
marked topics, or with ``None`` for ordinary dialogs. These methods require a
user session; Telegram enforces administrator permissions for channel topics.

Use ``channels::get_send_as_chats`` from a user session to discover who
can appear as the sender in a chat. Choose ``SendAsContext::Messages``,
``PaidReactions``, or ``LiveStories``. The raw result retains Telegram's
Premium requirements; discovery does not change settings or spend Stars.
``channels::set_send_as_chat`` saves the default sending identity for the
destination chat. It is not a per-message override.

Use ``channels::ChannelParticipantsPager`` to list channel or supergroup
participants with a Telegram ``ChannelParticipantsFilter``, such as name
search, administrators, or bots. Pages preserve participant, user, and chat
records. Telegram enforces membership visibility and administrator permissions;
this is not a snapshot of the member list. ``channels::get_participants``
fetches a single page, and ``channels::get_participants_count`` returns the
server-reported count for that filter.

For basic groups, ``channels::get_basic_chat_participants`` fetches the
roster in one call using the positive bare group ID. A forbidden roster is
returned as such, not as an empty list. For an unfiltered total, use
``channels::get_chat_members_count`` with a resolved basic-group,
supergroup, or channel peer. ``None`` means Telegram did not expose a count;
it does not mean the group is empty.

For operations without a helper, call ``Client::invoke`` with a ``raw::functions`` request, an explicit response type, and a timeout. Raw request and response definitions follow the Telegram TL layer shipped with the crate.

Retry behavior is deliberately conservative. ``Client::invoke`` uses a small allowlist of read-only or server-deduplicated requests that may be retried with identical bytes; all other requests use `RetryPolicy::Never <../rustdoc/auragram/mtproto/reliable/enum.RetryPolicy.html>`__. Raw serialized requests also default to ``Never`` because their constructor and idempotency are unknown. Callers that know an operation is safe can opt in through `Client::invoke_with_retry <../rustdoc/auragram/client/struct.Client.html#method.invoke_with_retry>`__ or `Client::invoke_serialized_with_retry <../rustdoc/auragram/client/struct.Client.html#method.invoke_serialized_with_retry>`__:

.. code-block:: rust

   use auragram::{RetryPolicy, raw};
   use auragram::tl::TlObject;
   use std::time::Duration;

   let query = raw::functions::MessagesGetMessages {
       id: vec![raw::types::InputMessage::InputMessageID(
           raw::types::ctor::InputMessageID { id: message_id },
       )],
   };
   let messages: raw::types::MessagesMessages = client
       .invoke_with_retry(&query, Duration::from_secs(20), RetryPolicy::RetrySafe)
       .await?;

   let body = query.object_vec();
   let bytes = client
       .invoke_serialized_with_retry(&body, true, Duration::from_secs(20), RetryPolicy::RetrySafe)
       .await?;

``RetrySafe`` is an attestation, not a guarantee of delivery. If the network fails after bytes may have been sent and the bounded retry budget is exhausted, or a later retry stops after an earlier ambiguous attempt, the error is ``SessionError::OutcomeUnknown``. Reconcile server state before repeating that operation yourself; do not indiscriminately call a send helper again after this terminal error.

For ``Client``-level invocations, a ``FLOOD_WAIT`` or ``FLOOD_PREMIUM_WAIT`` of up to ten seconds sleeps and retries automatically, matching PyroBlack's default. A different cumulative per-invocation budget can be set explicitly:

.. code-block:: rust

   client.set_flood_wait_threshold(15);

A nonzero threshold permits at most three explicit ``FLOOD_WAIT`` or ``FLOOD_PREMIUM_WAIT`` waits, each at least one second, as long as their total duration fits within the configured number of seconds; a wait that does not fit surfaces as an error. Setting the threshold to zero surfaces every flood wait immediately. The setting applies only to the ``Client`` invocation methods; media transfer and connection-pool behavior are separate. It does not reinterpret or retry ``SessionError::OutcomeUnknown`` because a later flood response says nothing about whether an earlier ambiguous attempt was applied.

``Client::invoke_without_updates`` wraps one explicitly supplied request in Telegram's per-request no-updates wrapper. It only suppresses updates generated in direct response to that request; it does not disable unsolicited session updates, dispatcher recovery, or updates generated by other calls.

Account takeout is also explicit and is limited to user sessions. Call ``begin_takeout`` with ``raw::functions::AccountInitTakeoutSession``, pass the returned ID to selected ``invoke_with_takeout`` calls, and finish it with ``finish_takeout``. When ``files`` is enabled, ``file_max_size`` must be present and positive because both values share Telegram's file flag. Bot sessions are rejected. Auragram does not store takeout IDs automatically, enable takeout for unrelated helper calls, or provide automatic global ``no_updates``/``skip_updates`` behavior.
