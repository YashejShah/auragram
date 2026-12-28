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

Send methods
============

Coming from PyroBlack? Start with the method name you know and choose the corresponding auragram helper. These are equivalents for the common operation, not drop-in matches for every Python argument. For destination resolution and a first text or photo example, see :doc:`../start/sending`.

.. toctree::
   :maxdepth: 1

   send-document

.. list-table:: PyroBlack to auragram
   :header-rows: 1
   :widths: 24 43 33

   * - PyroBlack
     - auragram
     - What to pass
   * - ``send_message``
     - `Client::send_message_to <../rustdoc/auragram/client/struct.Client.html#method.send_message_to>`__ or `messages::send_text <../rustdoc/auragram/methods/messages/fn.send_text.html>`__
     - An ``InputPeer`` and plain text. Use ``messages::send_markdown`` or ``messages::send_html`` for formatting.
   * - ``send_document``
     - :doc:`send-document`
     - A local path or a separately uploaded file; pass the MIME type explicitly.
   * - ``send_photo``
     - `send_photo_to <../rustdoc/auragram/transfers/fn.send_photo_to.html>`__
     - A local image, destination, and caption.
   * - ``send_video``
     - `send_video_to <../rustdoc/auragram/transfers/fn.send_video_to.html>`__
     - A local video with MIME type, duration in seconds, dimensions, and a streaming flag.
   * - ``send_audio``
     - `send_audio_to <../rustdoc/auragram/transfers/fn.send_audio_to.html>`__
     - A local audio file with MIME type, duration in seconds, and optional title and performer.
   * - ``send_voice``
     - `send_voice_to <../rustdoc/auragram/transfers/fn.send_voice_to.html>`__
     - A local Ogg voice file, duration in seconds, and optional encoded waveform. The helper does not transcode.
   * - ``send_animation``
     - `send_uploaded_animation_to_with_caption <../rustdoc/auragram/transfers/fn.send_uploaded_animation_to_with_caption.html>`__
     - Call ``upload_file`` first. Supply the MIME type, duration, and dimensions.
   * - ``send_video_note``
     - `transfers::send_uploaded_video_note_to <../rustdoc/auragram/transfers/fn.send_uploaded_video_note_to.html>`__
     - Call ``upload_file`` first. Supply the duration and square frame size.
   * - ``send_sticker``
     - `send_uploaded_sticker <../rustdoc/auragram/transfers/fn.send_uploaded_sticker.html>`__
     - Call ``upload_file`` first. Supply sticker dimensions and an emoji.
   * - ``send_media_group``
     - `transfers::send_media_group <../rustdoc/auragram/transfers/fn.send_media_group.html>`__
     - A list of ``MediaGroupItem`` values holding Telegram ``InputMedia`` and optional caption entities. This helper does not upload local paths.
   * - ``send_location`` / ``send_contact`` / ``send_dice``
     - `messages::send_location <../rustdoc/auragram/methods/messages/fn.send_location.html>`__ / `messages::send_contact <../rustdoc/auragram/methods/messages/fn.send_contact.html>`__ / `messages::send_dice <../rustdoc/auragram/methods/messages/fn.send_dice.html>`__
     - The destination plus coordinates, contact details, or a dice emoji, respectively.

HTML formatting details
-----------------------

``messages::send_html`` additionally understands expandable ``<blockquote expandable>`` markup, custom emoji through ``<tg-emoji emoji-id=...>`` or ``<emoji id=...>`` with positive document IDs, ``<span class="tg-spoiler">``, and ``<pre><code class="language-...">`` language detection. ``<tg-time unix=... format=...>`` accepts nonnegative Unix timestamps and Telegram's ``r|w?[dD]?[tT]?`` format grammar; an empty format is valid. Telegram does not permit formatted-date entities to overlap other entities, so the parser drops only the invalid nested date while retaining the text and other entities.

The standalone HTML and Markdown parsers do not resolve users: a
``tg://user?id=123`` link initially becomes an ordinary text URL. Formatted
send and edit helpers use the account's peer cache and, on a miss, try
``users.getUsers`` to convert a numeric link into a Telegram mention. If the
user cannot be resolved, the label stays as plain text; other lookup errors
are returned to the caller. Explicit entity APIs do not rewrite their input.

Use ``auragram::entities::unparse_html`` to render message text and its existing
Telegram entities back to HTML. It escapes text and attributes, maps UTF-16
ranges without splitting emoji, and leaves text visible when an entity cannot
be rendered. A numeric text mention renders as a ``tg://user`` link; parsing
it again with a standalone parser does not resolve the referenced account.
Unsupported entities and text URL schemes outside the documented allowlist
remain plain text.

Markdown dialects
-----------------

The existing Markdown send and edit helpers keep Auragram's ``_italic_`` and
``__underline__`` syntax. If you are porting PyroBlack text, parse it with
``auragram::entities::parse_pyroblack_markdown`` to use ``__italic__`` and
``--underline--``, then pass the resulting text and entities to an explicit
entity helper. Consecutive lines starting with ``>`` form a blockquote. A
line starting with ``**>`` starts a new blockquote, which is expandable if
its final quoted line ends with ``||``. Use ``|>`` for a literal line-leading
``>``. Quote markers inside code remain literal. This is not MarkdownV2 or
mixed HTML and Markdown.

Both parsers support ``![emoji](tg://emoji?id=123)`` and
``![label](tg://time?unix=1700000000&format=wDT)``. Invalid attributes leave
plain labels; a formatted date nested in another style keeps that style but
loses the date entity. Code keeps these expressions literal.

Use ``auragram::entities::parse_pyroblack_mixed`` to opt in to HTML and
PyroBlack Markdown in the same string, for example ``<b>__both__</b>``. Tag
attributes and code are not scanned for Markdown. This is an offline parser;
pass its output to the explicit-entity helpers. The existing send and edit
defaults stay unchanged.

For sending or editing with automatic numeric mention resolution, use
``messages::send_formatted_text`` or ``messages::edit_formatted_text`` with
``messages::TextFormat::PyroBlackMixed`` (or ``PyroBlackMarkdown`` for
Markdown only). Both accept optional reply markup. The edit helper also
works on media captions; ``messages::send_input_media_formatted`` applies
the same format selection to captions when sending an existing ``InputMedia``.

Use ``auragram::entities::unparse_pyroblack_markdown`` to render text and
Telegram entities in the opt-in dialect. It escapes literal markup and
preserves supported inline styles, code, links, mentions, emoji, dates, and
regular or expandable blockquotes that align to line boundaries. Formatting
that crosses a quote boundary or cannot be represented is omitted without
dropping text. Use ``unparse_html`` for mid-line blockquotes. Numeric mention
links are not resolved by the standalone Markdown parser.

Reply or send to a forum topic
------------------------------

Use ``messages::send_text_with_options`` with ``SendTextOptions::reply`` to
reply to a message in the destination chat, or use ``TextReply::ForumTopic``
to send a new message to a forum topic. For a reply within a topic, include
its ``forum_topic_id``. For channel comments, use the peer and message ID
returned together by ``messages::get_discussion_root``, not the broadcast
channel's original post ID.

``ReplyQuote`` takes an exact excerpt of the original message and an optional
UTF-16 position. Its entities describe the excerpt, not the outgoing text.
Telegram validates the quote and permissions. The outgoing text can use a
``TextFormat`` or explicit entities, but not both.

Use ``TextReply::CrossChatMessage`` for a reply to a message in another chat,
or ``TextReply::Story`` to reference a story. The source peer in the reply
is separate from the send destination. Cross-chat replies do not override
Telegram's restrictions on protected chats or messages.

To address a channel direct-message topic as an administrator, send to the
linked direct-message group (monoforum), not the broadcast channel. Use
``TextReply::DirectMessageTopic`` to send into the topic or
``TextReply::DirectMessage`` to reply to a particular message there. Pass the
resolved topic peer (the message's ``saved_peer_id``), not a forum topic ID.
Telegram checks permissions and which targets are supported for each send.

Use ``TextReply::ChecklistTask`` or ``TextReply::PollOption`` to reply to
a specific task or answer in a message in the destination chat. Supply
its parent message ID and the task ID or raw poll answer ``option``
bytes, not the answer text or position. Set ``forum_topic_id`` when
replying within a known forum topic.

The same reply options are available for an existing ``InputMedia``
via ``messages::send_input_media_with_options`` and ``SendMediaOptions``. Set
caption formatting, reply markup, or a send schedule without reuploading the
media. A returned scheduled message ID refers to the queue, not to the
eventual posted message.

For albums, use ``transfers::send_media_group_with_options`` with two to ten
prepared items and ``SendMediaGroupOptions``. It accepts the same reply and
forum topic targets, plus scheduling. The returned slots follow the input
order; ``None`` means Telegram did not provide an unambiguous ID mapping for
that item, not that it failed to send. For a queued album, IDs refer to the
scheduled queue. To prepare an uploaded or external photo or document, call
``transfers::prepare_album_media`` with the same destination, then put the
returned reference in a ``MediaGroupItem``. For a local file or buffer, call
``upload_file`` or ``upload_bytes`` first and pass its ``input_file`` in the
uploaded-media input. Preparation registers the media with Telegram without
posting a message. File references can expire; raw uploaded-media inputs are
not accepted by Telegram's album send call.

Set ``send_as`` in ``SendTextOptions``, ``SendMediaOptions``, or
``SendMediaGroupOptions`` to request an eligible sender for that text,
media, or album request. Use ``channels::get_send_as_chats`` with
``SendAsContext::Messages`` to discover eligible senders for the
destination. When ``send_as`` is omitted, Telegram chooses the sender as
usual. These helpers do not call ``channels::set_send_as_chat`` or retry
a send with a different identity.

Use ``messages::get_available_effects`` from a user session to discover
animated effects. Pass ``0`` for the catalog and reuse its hash to check
for changes; a not-modified result keeps the previous catalog. The raw
result includes Premium requirements and asset documents. Pass the
effect's ID (not its document ID) in ``SendTextOptions``,
``SendMediaOptions``, or ``SendMediaGroupOptions``. Omitting it sends no
effect. Telegram controls where effects are available and whether the
account can use them.

Locations
---------

Use ``messages::send_location_with_options`` for a map point with an
accuracy radius and delivery options such as reply routing, silent
delivery, and scheduling. ``messages::send_live_location`` starts an
immediate live location, and ``messages::edit_live_location`` updates the
coordinates on the same message. Call ``messages::stop_live_location``
when finished. Auragram does not collect coordinates or update them in
the background.

Explicit link previews
----------------------

Use ``messages::send_web_page`` to send a preview of an explicit URL. The
message text may be empty, and the URL need not occur in it.
``SendWebPageOptions`` controls preview size and placement and reuses
``SendMediaOptions`` for formatting, replies, and scheduling. Telegram
generates the preview; Auragram does not fetch the URL. Set ``optional``
to allow sending the text when no preview is available. If there is
neither text nor a preview, Telegram can still reject the request.

Rich messages
-------------

Use ``messages::send_rich_message`` from a bot session to post a prepared
``InputRichMessage``. Telegram accepts structured blocks, HTML, or
Markdown in this field; this helper does not parse them locally or upload
files. For a temporary preview in a private chat, call
``messages::send_rich_message_draft`` with the same nonzero draft ID for
each update. A preview is not a posted message or a cloud draft; post the
completed message separately.

Checklists
----------

Use ``messages::send_checklist`` to send a checklist with styled titles
and task IDs. Telegram enforces Premium, permissions, and checklist
limits. ``messages::edit_message_checklist`` replaces the list. Keep the
IDs of retained tasks to preserve their completion state. Omit the
caption to leave it unchanged. To add tasks with a service message or
change their completion state, use ``messages::append_todo_list`` or
``messages::toggle_todo_completed`` instead.

Polls and quizzes
-----------------

Use ``messages::send_poll_with_options`` for styled questions and
answers, optional prepared media, quiz explanations, and voting controls
such as shuffling answers or disabling revotes. The message description
is separate from the question. Pass ``SendMediaOptions`` for description
formatting, replies, scheduling, or an explicit sender. This does not
upload files.

Use ``messages::send_open_poll`` to create a poll that can accept new
answers. The existing ``messages::send_poll`` and ``PollOptions`` are
unchanged. From a user session, ``messages::add_poll_option`` accepts a
typed answer with styled text and optional prepared media.
``messages::delete_poll_option`` takes the raw ``option`` bytes from
Telegram's answer, not the answer text or list position. Telegram controls
who can modify the poll. Both changes return raw updates and are not
automatically retried after an ambiguous failure.

Post and share stories
----------------------

Use ``stories::send_story_with_options`` to post a story from a user
session with prepared photo or video media and explicit privacy rules.
``SendStoryOptions`` supports formatted captions or explicit entities,
media areas, album IDs, a background music document, content protection,
and story lifetime. The helper does not upload media or choose who can
view the story. The existing ``send_story`` API is unchanged.

Use ``stories::edit_story_with_options`` to replace a story's media, media
areas, caption, privacy rules, or background music. Omitted fields are not
sent, so editing the caption does not replace the privacy rules. Pass an
empty caption to clear it. Captions accept a formatting dialect or explicit
entities, not both. The existing ``edit_story`` API is unchanged.

Use ``stories::export_story_link`` to request Telegram's link for a story.
Telegram decides whether a link is available; the call does not change
visibility. To publish a new story with attribution to an existing story,
use ``stories::repost_story`` from a user session. Pass the original peer
and story ID separately from the posting peer, and supply the media
explicitly. Set ``media_modified`` only when you have changed the media,
not when only the caption changes. Telegram enforces posting and forwarding
restrictions.

Use ``stories::share_story`` to send an existing story as a chat message
instead of publishing a new story. Pass the destination and the original
poster separately. The helper sends a story reference, not a copy of the
media. ``ShareStoryOptions`` supports replies, topics, silent delivery,
scheduling, and explicit paid delivery options. Paid broadcast and
per-message content protection require a bot session. Nothing authorizes
payment by default. Telegram still enforces forwarding and visibility
rules.

Use ``stories::send_story_reaction`` from a user session to set an emoji or
custom emoji reaction on a story. Pass ``ReactionEmpty`` to clear it.
Telegram decides which reactions are available.

Inspect or forward media groups
-------------------------------

`messages::get_media_group <../rustdoc/auragram/methods/messages/fn.get_media_group.html>`__ returns the discovered album members containing one anchor message. Discovery is bounded to nineteen neighboring direct IDs plus one nearby history window when needed; Telegram does not provide a bounded lookup that can prove membership across arbitrary history gaps, so the result is best-effort rather than a completeness guarantee. An ungrouped anchor is an ``InvalidArgument`` error for this lookup API.

`messages::copy_media_group <../rustdoc/auragram/methods/messages/fn.copy_media_group.html>`__ uses that bounded discovery and preserves the existing single-message copy behavior for an ungrouped anchor. When the exact member IDs are already known, prefer `messages::copy_media_group_with_ids <../rustdoc/auragram/methods/messages/fn.copy_media_group_with_ids.html>`__: it requires two to ten distinct positive IDs, verifies that every message exists in the source peer and shares one ``grouped_id``, and does not guess across arbitrary gaps.

Use ``messages::forward_media_group`` to forward discovered album members
in one request, retaining attribution by default. It rejects ungrouped
messages and needs at least two discovered items. Use
``messages::forward_messages_with_options`` with explicit IDs to avoid
the scan. Both accept destination topics and delivery options and return
raw updates, including scheduled-message records when present. Neither
authorizes paid delivery.

Edit or delete a sent message
-----------------------------

Keep the returned message ID if you need to edit or delete the message later. Use `messages::edit_text <../rustdoc/auragram/methods/messages/fn.edit_text.html>`__ for text or `messages::edit_message_caption <../rustdoc/auragram/methods/messages/fn.edit_message_caption.html>`__ for media captions. Use `messages::delete_messages <../rustdoc/auragram/methods/messages/fn.delete_messages.html>`__ for non-channel message IDs and `channels::delete_messages <../rustdoc/auragram/methods/chats/channels/fn.delete_messages.html>`__ for channel or supergroup messages.
