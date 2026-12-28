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

use super::formatting::{TextFormat, parse_and_resolve, resolve_mentions};
use crate::entities::{parse_html, parse_markdown};
use crate::{Client, ClientError};
use crate::tl::generated::{functions, types};
use std::sync::Arc;
use std::time::Duration;
use super::forward::extract_message_id;

pub async fn send_text(
    client: Arc<Client>,
    peer: types::InputPeer,
    message: impl Into<String>,
) -> Result<Option<i32>, ClientError> {
    send_message_internal(client, peer, message.into(), None, None, None).await
}

pub fn inline_url_markup(rows: Vec<Vec<(String, String)>>) -> types::ReplyMarkup {
    types::ReplyMarkup::ReplyInlineMarkup(types::ctor::ReplyInlineMarkup {
        force_reply: false,
        rows: rows
            .into_iter()
            .map(|row| {
                types::KeyboardInlineButtonRow::KeyboardInlineButtonRow(
                    types::ctor::KeyboardInlineButtonRow {
                        buttons: row
                            .into_iter()
                            .map(|(text, url)| {
                                types::KeyboardInlineButton::KeyboardInlineButton(
                                    types::ctor::KeyboardInlineButton {
                                        style: None,
                                        text,
                                        r#type: Box::new(
                                            types::InlineButtonType::InlineButtonTypeUrl(
                                                types::ctor::InlineButtonTypeUrl { url },
                                            ),
                                        ),
                                    },
                                )
                            })
                            .collect(),
                    },
                )
            })
            .collect(),
    })
}

pub async fn send_text_with_markup(
    client: Arc<Client>,
    peer: types::InputPeer,
    message: impl Into<String>,
    reply_markup: types::ReplyMarkup,
) -> Result<Option<i32>, ClientError> {
    send_message_internal(client, peer, message.into(), Some(reply_markup), None, None).await
}

pub async fn send_text_with_entities(
    client: Arc<Client>,
    peer: types::InputPeer,
    message: impl Into<String>,
    entities: Vec<types::MessageEntity>,
) -> Result<Option<i32>, ClientError> {
    send_message_internal(client, peer, message.into(), None, Some(entities), None).await
}

pub async fn send_text_with_entities_and_markup(
    client: Arc<Client>,
    peer: types::InputPeer,
    message: impl Into<String>,
    entities: Vec<types::MessageEntity>,
    reply_markup: types::ReplyMarkup,
) -> Result<Option<i32>, ClientError> {
    send_message_internal(
        client,
        peer,
        message.into(),
        Some(reply_markup),
        Some(entities),
        None,
    )
    .await
}

pub async fn send_markdown(
    client: Arc<Client>,
    peer: types::InputPeer,
    markdown: impl AsRef<str>,
) -> Result<Option<i32>, ClientError> {
    let parsed = resolve_mentions(&client, parse_markdown(markdown.as_ref())).await?;
    send_message_internal(client, peer, parsed.text, None, Some(parsed.entities), None).await
}

pub async fn send_markdown_with_markup(
    client: Arc<Client>,
    peer: types::InputPeer,
    markdown: impl AsRef<str>,
    reply_markup: types::ReplyMarkup,
) -> Result<Option<i32>, ClientError> {
    let parsed = resolve_mentions(&client, parse_markdown(markdown.as_ref())).await?;
    send_message_internal(
        client,
        peer,
        parsed.text,
        Some(reply_markup),
        Some(parsed.entities),
        None,
    )
    .await
}

pub async fn send_html(
    client: Arc<Client>,
    peer: types::InputPeer,
    html: impl AsRef<str>,
) -> Result<Option<i32>, ClientError> {
    let parsed = resolve_mentions(&client, parse_html(html.as_ref())).await?;
    send_message_internal(client, peer, parsed.text, None, Some(parsed.entities), None).await
}

pub async fn send_html_with_markup(
    client: Arc<Client>,
    peer: types::InputPeer,
    html: impl AsRef<str>,
    reply_markup: types::ReplyMarkup,
) -> Result<Option<i32>, ClientError> {
    let parsed = resolve_mentions(&client, parse_html(html.as_ref())).await?;
    send_message_internal(
        client,
        peer,
        parsed.text,
        Some(reply_markup),
        Some(parsed.entities),
        None,
    )
    .await
}

/// Send text using an explicit formatting dialect and optional reply markup.
/// Numeric `tg://user` links are resolved like those in [`send_html`].
pub async fn send_formatted_text(
    client: Arc<Client>,
    peer: types::InputPeer,
    text: impl AsRef<str>,
    format: TextFormat,
    reply_markup: Option<types::ReplyMarkup>,
) -> Result<Option<i32>, ClientError> {
    let parsed = parse_and_resolve(&client, text.as_ref(), format).await?;
    send_message_internal(
        client,
        peer,
        parsed.text,
        reply_markup,
        Some(parsed.entities),
        None,
    )
    .await
}

pub async fn send_text_scheduled(
    client: Arc<Client>,
    peer: types::InputPeer,
    message: impl Into<String>,
    schedule_date: i32,
) -> Result<Option<i32>, ClientError> {
    send_message_internal(
        client,
        peer,
        message.into(),
        None,
        None,
        Some(schedule_date),
    )
    .await
}

/// A selected excerpt of the message being replied to.
#[derive(Clone, Debug)]
pub struct ReplyQuote {
    /// Exact quoted text from the original message.
    pub text: String,
    /// Optional entities relative to the quote, not the outgoing message.
    pub entities: Option<Vec<types::MessageEntity>>,
    /// The quote's position in the original message, in UTF-16 code units.
    pub offset: Option<i32>,
}

/// A reply target or topic routing for an outgoing message.
#[derive(Clone, Debug)]
pub enum TextReply {
    /// Start a message in the specified forum topic (1 is General).
    ForumTopic { topic_id: i32 },
    /// Reply to a message in the destination peer.
    Message {
        message_id: i32,
        /// Set this when replying within a known forum topic.
        forum_topic_id: Option<i32>,
        quote: Option<ReplyQuote>,
    },
    /// Reply to a task in a checklist message in the destination peer.
    ChecklistTask {
        message_id: i32,
        forum_topic_id: Option<i32>,
        task_id: i32,
    },
    /// Reply to an answer in a poll message in the destination peer.
    PollOption {
        message_id: i32,
        forum_topic_id: Option<i32>,
        /// Raw `option` bytes from Telegram's poll answer, not its text or index.
        option: Vec<u8>,
    },
    /// Reply to a message from a different chat. Telegram enforces protection rules.
    CrossChatMessage {
        /// Resolved peer of the original message, not the send destination.
        source_peer: types::InputPeer,
        message_id: i32,
        /// Destination forum topic, if applicable.
        forum_topic_id: Option<i32>,
        quote: Option<ReplyQuote>,
    },
    /// Reply to a story owned by the given peer.
    Story {
        peer: types::InputPeer,
        story_id: i32,
    },
    /// Send into a channel direct-message topic. The destination is the monoforum.
    DirectMessageTopic { topic_peer: types::InputPeer },
    /// Reply to a message inside a channel direct-message topic.
    DirectMessage {
        topic_peer: types::InputPeer,
        message_id: i32,
        quote: Option<ReplyQuote>,
    },
}

/// Optional formatting and routing for [`send_text_with_options`].
#[derive(Clone, Debug, Default)]
pub struct SendTextOptions {
    /// Parse the text and resolve numeric mentions. Mutually exclusive with `entities`.
    pub format: Option<TextFormat>,
    /// Use these entities verbatim instead of parsing the text.
    pub entities: Option<Vec<types::MessageEntity>>,
    pub reply: Option<TextReply>,
    pub reply_markup: Option<types::ReplyMarkup>,
    pub schedule_date: Option<i32>,
    /// Explicit sender identity for this request. Telegram checks eligibility.
    pub send_as: Option<types::InputPeer>,
    /// Animated message effect ID from Telegram's catalog, not a document ID.
    pub effect: Option<i64>,
}

/// Send text with optional formatting, reply or topic routing, and scheduling.
/// For a channel comment, use the peer and message ID from the same
/// [`super::DiscussionRoot`] as the destination and `TextReply::Message` target.
pub async fn send_text_with_options(
    client: Arc<Client>,
    peer: types::InputPeer,
    message: impl Into<String>,
    options: SendTextOptions,
) -> Result<Option<i32>, ClientError> {
    let format = options.format;
    let mut request = text_request(
        client.params().disable_web_page_preview,
        peer,
        message.into(),
        options,
    )?;
    if let Some(format) = format {
        let parsed = parse_and_resolve(&client, &request.message, format).await?;
        request.message = parsed.text;
        request.entities = Some(parsed.entities);
    }
    let response: types::Updates = client.invoke(&request, Duration::from_secs(20)).await?;
    Ok(sent_message_id(
        &response,
        request.schedule_date.is_some(),
        request.random_id,
    ))
}

/// Routing and delivery options for [`send_rich_message`].
#[derive(Clone, Debug, Default)]
pub struct SendRichMessageOptions {
    pub reply: Option<TextReply>,
    pub reply_markup: Option<types::ReplyMarkup>,
    /// Animated message effect ID from Telegram's catalog.
    pub effect: Option<i64>,
    /// Send without a notification sound.
    pub silent: bool,
    /// Request Telegram's protection against forwarding and saving.
    pub protect_content: bool,
}

/// Post a prepared rich message as a bot. The rich content is sent as-is,
/// without the plain-text parser or any implicit file uploads.
pub async fn send_rich_message(
    client: Arc<Client>,
    peer: types::InputPeer,
    rich_message: types::InputRichMessage,
    options: SendRichMessageOptions,
) -> Result<Option<i32>, ClientError> {
    let request = rich_message_request(client.stored().is_bot, peer, rich_message, options)?;
    let response = client.invoke(&request, Duration::from_secs(20)).await?;
    Ok(sent_message_id(&response, false, request.random_id))
}

fn rich_message_request(
    is_bot: bool,
    peer: types::InputPeer,
    rich_message: types::InputRichMessage,
    options: SendRichMessageOptions,
) -> Result<functions::MessagesSendMessage, ClientError> {
    if !is_bot || matches!(peer, types::InputPeer::InputPeerEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "sending a rich message requires a bot session and a concrete peer",
        ));
    }
    let mut request = text_request(
        false,
        peer,
        String::new(),
        SendTextOptions {
            reply: options.reply,
            reply_markup: options.reply_markup,
            effect: options.effect,
            ..Default::default()
        },
    )?;
    request.silent = options.silent;
    request.noforwards = options.protect_content;
    request.rich_message = Some(Box::new(rich_message));
    Ok(request)
}

pub(in crate::methods) fn sent_message_id(
    response: &types::Updates,
    scheduled: bool,
    random_id: i64,
) -> Option<i32> {
    if scheduled {
        let updates = match response {
            types::Updates::Updates(value) => value.updates.as_slice(),
            types::Updates::UpdatesCombined(value) => value.updates.as_slice(),
            types::Updates::UpdateShort(value) => std::slice::from_ref(value.update.as_ref()),
            _ => &[],
        };
        if let Some(id) = updates.iter().find_map(|update| match update {
            types::Update::UpdateMessageID(value)
                if value.random_id == random_id && value.id > 0 =>
            {
                Some(value.id)
            }
            _ => None,
        }) {
            return Some(id);
        }
        let mut queued = updates.iter().filter_map(|update| match update {
            types::Update::UpdateNewScheduledMessage(value) => match value.message.as_ref() {
                types::Message::Message(message) if message.id > 0 => Some(message.id),
                _ => None,
            },
            _ => None,
        });
        if let Some(id) = queued.next() {
            return queued.all(|other| other == id).then_some(id);
        }
    }
    extract_message_id(response)
}

fn concrete_reply_peer(peer: types::InputPeer) -> Result<Box<types::InputPeer>, ClientError> {
    if matches!(peer, types::InputPeer::InputPeerEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "reply target requires a concrete peer",
        ));
    }
    Ok(Box::new(peer))
}

enum ReplyItem {
    Task(i32),
    PollOption(crate::tl::primitives::TlBytes),
}

pub(crate) fn text_reply_input(
    reply: TextReply,
) -> Result<Option<types::InputReplyTo>, ClientError> {
    let mut item = None;
    let (id, topic, quote, source, monoforum) = match reply {
        TextReply::ForumTopic { topic_id: 1 } => return Ok(None),
        TextReply::ForumTopic { topic_id } => (topic_id, None, None, None, None),
        TextReply::Message {
            message_id,
            forum_topic_id,
            quote,
        } => (message_id, forum_topic_id, quote, None, None),
        TextReply::ChecklistTask {
            message_id,
            forum_topic_id,
            task_id,
        } => {
            if task_id <= 0 {
                return Err(ClientError::InvalidArgument(
                    "checklist reply task ID must be positive",
                ));
            }
            item = Some(ReplyItem::Task(task_id));
            (message_id, forum_topic_id, None, None, None)
        }
        TextReply::PollOption {
            message_id,
            forum_topic_id,
            option,
        } => {
            if option.is_empty() {
                return Err(ClientError::InvalidArgument(
                    "poll reply option ID must not be empty",
                ));
            }
            item = Some(ReplyItem::PollOption(crate::tl::primitives::TlBytes(
                option,
            )));
            (message_id, forum_topic_id, None, None, None)
        }
        TextReply::CrossChatMessage {
            source_peer,
            message_id,
            forum_topic_id,
            quote,
        } => (
            message_id,
            forum_topic_id,
            quote,
            Some(concrete_reply_peer(source_peer)?),
            None,
        ),
        TextReply::Story { peer, story_id } => {
            if story_id <= 0 {
                return Err(ClientError::InvalidArgument(
                    "story reply ID must be positive",
                ));
            }
            return Ok(Some(
                types::ctor::InputReplyToStory {
                    peer: concrete_reply_peer(peer)?,
                    story_id,
                }
                .into(),
            ));
        }
        TextReply::DirectMessageTopic { topic_peer } => {
            return Ok(Some(
                types::ctor::InputReplyToMonoForum {
                    monoforum_peer_id: concrete_reply_peer(topic_peer)?,
                }
                .into(),
            ));
        }
        TextReply::DirectMessage {
            topic_peer,
            message_id,
            quote,
        } => (
            message_id,
            None,
            quote,
            None,
            Some(concrete_reply_peer(topic_peer)?),
        ),
    };
    if id <= 0 || topic.is_some_and(|topic| topic <= 0) {
        return Err(ClientError::InvalidArgument(
            "reply and forum topic IDs must be positive",
        ));
    }
    if quote
        .as_ref()
        .is_some_and(|quote| quote.text.is_empty() || quote.offset.is_some_and(|offset| offset < 0))
    {
        return Err(ClientError::InvalidArgument(
            "reply quote requires text and a nonnegative offset when specified",
        ));
    }
    let (quote_text, quote_entities, quote_offset) = match quote {
        Some(quote) => (Some(quote.text), quote.entities, quote.offset),
        None => (None, None, None),
    };
    let (todo_item_id, poll_option) = match item {
        Some(ReplyItem::Task(id)) => (Some(id), None),
        Some(ReplyItem::PollOption(option)) => (None, Some(option)),
        None => (None, None),
    };
    Ok(Some(
        types::ctor::InputReplyToMessage {
            reply_to_msg_id: id,
            top_msg_id: topic.filter(|topic| *topic != 1 && (source.is_some() || *topic != id)),
            reply_to_peer_id: source,
            quote_text,
            quote_entities,
            quote_offset,
            monoforum_peer_id: monoforum,
            todo_item_id,
            poll_option,
            quote_rich: None,
        }
        .into(),
    ))
}

fn validate_send_format(format: Option<TextFormat>, has_entities: bool) -> Result<(), ClientError> {
    if format.is_some() && has_entities {
        return Err(ClientError::InvalidArgument(
            "text format and explicit entities are mutually exclusive",
        ));
    }
    Ok(())
}

pub(crate) fn send_as_input(
    peer: Option<types::InputPeer>,
) -> Result<Option<Box<types::InputPeer>>, ClientError> {
    if matches!(peer, Some(types::InputPeer::InputPeerEmpty(_))) {
        return Err(ClientError::InvalidArgument(
            "send-as requires a concrete peer",
        ));
    }
    Ok(peer.map(Box::new))
}

fn text_request(
    no_webpage: bool,
    peer: types::InputPeer,
    message: String,
    options: SendTextOptions,
) -> Result<functions::MessagesSendMessage, ClientError> {
    validate_send_format(options.format, options.entities.is_some())?;
    let reply_to = options.reply.map(text_reply_input).transpose()?.flatten();
    Ok(functions::MessagesSendMessage {
        no_webpage,
        silent: false,
        background: false,
        clear_draft: false,
        noforwards: false,
        update_stickersets_order: false,
        invert_media: false,
        allow_paid_floodskip: false,
        peer: Box::new(peer),
        reply_to: reply_to.map(Box::new),
        message,
        random_id: rand::random(),
        reply_markup: options.reply_markup.map(Box::new),
        entities: options.entities,
        schedule_date: options.schedule_date,
        schedule_repeat_period: None,
        send_as: send_as_input(options.send_as)?,
        quick_reply_shortcut: None,
        effect: options.effect,
        allow_paid_stars: None,
        suggested_post: None,
        rich_message: None,
    })
}

async fn send_message_internal(
    client: Arc<Client>,
    peer: types::InputPeer,
    message: String,
    reply_markup: Option<types::ReplyMarkup>,
    entities: Option<Vec<types::MessageEntity>>,
    schedule_date: Option<i32>,
) -> Result<Option<i32>, ClientError> {
    send_text_with_options(
        client,
        peer,
        message,
        SendTextOptions {
            reply_markup,
            entities,
            schedule_date,
            ..SendTextOptions::default()
        },
    )
    .await
}

pub async fn send_input_media(
    client: Arc<Client>,
    peer: types::InputPeer,
    media: types::InputMedia,
    caption: String,
    entities: Option<Vec<types::MessageEntity>>,
) -> Result<Option<i32>, ClientError> {
    send_input_media_with_options(
        client,
        peer,
        media,
        caption,
        SendMediaOptions {
            entities,
            ..SendMediaOptions::default()
        },
    )
    .await
}

/// Send an existing `InputMedia` with a caption in the selected dialect.
/// This helper does not upload files. Numeric mentions use the same resolution
/// rules as [`send_formatted_text`].
pub async fn send_input_media_formatted(
    client: Arc<Client>,
    peer: types::InputPeer,
    media: types::InputMedia,
    caption: impl AsRef<str>,
    format: TextFormat,
) -> Result<Option<i32>, ClientError> {
    send_input_media_with_options(
        client,
        peer,
        media,
        caption.as_ref(),
        SendMediaOptions {
            format: Some(format),
            ..SendMediaOptions::default()
        },
    )
    .await
}

/// Optional caption formatting and routing for [`send_input_media_with_options`].
#[derive(Clone, Debug, Default)]
pub struct SendMediaOptions {
    /// Parse the caption and resolve numeric mentions. Mutually exclusive with `entities`.
    pub format: Option<TextFormat>,
    /// Use these caption entities verbatim instead of parsing the caption.
    pub entities: Option<Vec<types::MessageEntity>>,
    /// Reply to a message in the destination or send into one of its forum topics.
    pub reply: Option<TextReply>,
    pub reply_markup: Option<types::ReplyMarkup>,
    /// Telegram's scheduled send date as a Unix timestamp in seconds.
    pub schedule_date: Option<i32>,
    /// Explicit sender identity for this request. Telegram checks eligibility.
    pub send_as: Option<types::InputPeer>,
    /// Animated message effect ID from Telegram's catalog, not a document ID.
    pub effect: Option<i64>,
}

/// Send an existing `InputMedia` as a reply, to a topic, or on a schedule.
/// This does not upload files. For a channel comment, use the destination peer
/// and message ID from the same [`super::DiscussionRoot`]. When Telegram
/// returns a scheduled message, its ID is from the scheduled queue.
pub async fn send_input_media_with_options(
    client: Arc<Client>,
    peer: types::InputPeer,
    media: types::InputMedia,
    caption: impl Into<String>,
    options: SendMediaOptions,
) -> Result<Option<i32>, ClientError> {
    let format = options.format;
    let request = media_request(peer, media, caption.into(), options)?;
    invoke_media_send(&client, request, format).await
}

async fn invoke_media_send(
    client: &Client,
    mut request: functions::MessagesSendMedia,
    format: Option<TextFormat>,
) -> Result<Option<i32>, ClientError> {
    if let Some(format) = format {
        let parsed = parse_and_resolve(client, &request.message, format).await?;
        request.message = parsed.text;
        request.entities = Some(parsed.entities);
    }
    let response: types::Updates = client.invoke(&request, Duration::from_secs(20)).await?;
    Ok(sent_message_id(
        &response,
        request.schedule_date.is_some(),
        request.random_id,
    ))
}

pub(in crate::methods) fn media_request(
    peer: types::InputPeer,
    media: types::InputMedia,
    caption: String,
    options: SendMediaOptions,
) -> Result<functions::MessagesSendMedia, ClientError> {
    validate_send_format(options.format, options.entities.is_some())?;
    let reply_to = options.reply.map(text_reply_input).transpose()?.flatten();
    Ok(functions::MessagesSendMedia {
        silent: false,
        background: false,
        clear_draft: false,
        noforwards: false,
        update_stickersets_order: false,
        invert_media: false,
        allow_paid_floodskip: false,
        peer: Box::new(peer),
        reply_to: reply_to.map(Box::new),
        media: Box::new(media),
        message: caption,
        random_id: rand::random(),
        reply_markup: options.reply_markup.map(Box::new),
        entities: options.entities,
        schedule_date: options.schedule_date,
        schedule_repeat_period: None,
        send_as: send_as_input(options.send_as)?,
        quick_reply_shortcut: None,
        effect: options.effect,
        allow_paid_stars: None,
        suggested_post: None,
    })
}

/// Preferred size for a web-page preview.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WebPagePreviewSize {
    /// Let Telegram choose the size.
    #[default]
    Auto,
    Small,
    Large,
}

/// Preview and delivery options for [`send_web_page`].
#[derive(Clone, Debug, Default)]
pub struct SendWebPageOptions {
    pub size: WebPagePreviewSize,
    /// Allow text to be sent without a preview if Telegram cannot generate one.
    pub optional: bool,
    /// Place the preview above the message text.
    pub above_text: bool,
    /// Send without a notification sound.
    pub silent: bool,
    /// Request protection against forwarding and saving (bots only).
    pub protect_content: bool,
    /// Formatting, reply routing, keyboard, scheduling, sender, and effect.
    pub delivery: SendMediaOptions,
}

/// Send a preview of an explicit URL, with optional text. Telegram generates
/// the preview; this helper does not fetch the URL locally or infer it from text.
pub async fn send_web_page(
    client: Arc<Client>,
    peer: types::InputPeer,
    url: impl Into<String>,
    text: impl Into<String>,
    options: SendWebPageOptions,
) -> Result<Option<i32>, ClientError> {
    let format = options.delivery.format;
    let request = web_page_request(
        client.stored().is_bot,
        peer,
        url.into(),
        text.into(),
        options,
    )?;
    invoke_media_send(&client, request, format).await
}

fn web_page_request(
    is_bot: bool,
    peer: types::InputPeer,
    url: String,
    text: String,
    options: SendWebPageOptions,
) -> Result<functions::MessagesSendMedia, ClientError> {
    if url.trim().is_empty() || matches!(peer, types::InputPeer::InputPeerEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "web-page previews require a nonempty URL and a concrete peer",
        ));
    }
    if options.protect_content && !is_bot {
        return Err(ClientError::InvalidArgument(
            "web-page preview content protection requires a bot session",
        ));
    }
    let media = types::ctor::InputMediaWebPage {
        force_large_media: options.size == WebPagePreviewSize::Large,
        force_small_media: options.size == WebPagePreviewSize::Small,
        optional: options.optional,
        url,
    }
    .into();
    let mut request = media_request(peer, media, text, options.delivery)?;
    request.invert_media = options.above_text;
    request.silent = options.silent;
    request.noforwards = options.protect_content;
    Ok(request)
}

/// Send a checklist with caller-provided task IDs and styled titles.
/// Telegram checks Premium eligibility, permissions, and checklist limits.
/// The caption is separate from the checklist's title.
pub async fn send_checklist(
    client: Arc<Client>,
    peer: types::InputPeer,
    checklist: types::TodoList,
    caption: impl Into<String>,
    options: SendMediaOptions,
) -> Result<Option<i32>, ClientError> {
    if matches!(peer, types::InputPeer::InputPeerEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "sending a checklist requires a concrete peer",
        ));
    }
    let media = checklist_media(checklist)?;
    send_input_media_with_options(client, peer, media, caption, options).await
}

pub(super) fn checklist_media(
    checklist: types::TodoList,
) -> Result<types::InputMedia, ClientError> {
    let types::TodoList::TodoList(value) = &checklist;
    if value.list.is_empty() {
        return Err(ClientError::InvalidArgument(
            "a checklist must contain at least one task",
        ));
    }
    let mut ids = std::collections::HashSet::with_capacity(value.list.len());
    for types::TodoItem::TodoItem(task) in &value.list {
        if task.id <= 0 || !ids.insert(task.id) {
            return Err(ClientError::InvalidArgument(
                "checklist task IDs must be positive and distinct",
            ));
        }
    }
    Ok(types::ctor::InputMediaTodo {
        todo: Box::new(checklist),
    }
    .into())
}

pub async fn send_location(
    client: Arc<Client>,
    peer: types::InputPeer,
    latitude: f64,
    longitude: f64,
) -> Result<Option<i32>, ClientError> {
    send_input_media(
        client,
        peer,
        types::InputMedia::InputMediaGeoPoint(types::ctor::InputMediaGeoPoint {
            geo_point: Box::new(types::InputGeoPoint::InputGeoPoint(
                types::ctor::InputGeoPoint {
                    lat: latitude,
                    long: longitude,
                    accuracy_radius: None,
                },
            )),
        }),
        String::new(),
        None,
    )
    .await
}

/// Caller-supplied coordinates and optional horizontal accuracy in meters.
#[derive(Clone, Copy, Debug)]
pub struct LocationPoint {
    pub latitude: f64,
    pub longitude: f64,
    pub accuracy_radius: Option<i32>,
}

impl LocationPoint {
    fn into_input(self) -> Result<types::InputGeoPoint, ClientError> {
        if !(-90.0..=90.0).contains(&self.latitude) || !(-180.0..=180.0).contains(&self.longitude) {
            return Err(ClientError::InvalidArgument(
                "location coordinates are out of range",
            ));
        }
        if self
            .accuracy_radius
            .is_some_and(|radius| !(0..=1500).contains(&radius))
        {
            return Err(ClientError::InvalidArgument(
                "location accuracy radius must be 0..=1500 meters",
            ));
        }
        Ok(types::ctor::InputGeoPoint {
            lat: self.latitude,
            long: self.longitude,
            accuracy_radius: self.accuracy_radius,
        }
        .into())
    }
}

/// Optional heading and proximity alert for a live location.
#[derive(Clone, Copy, Debug, Default)]
pub struct LiveLocationOptions {
    /// Direction of movement in degrees, from 1 to 360.
    pub heading: Option<i32>,
    /// Proximity alert distance in meters, from 0 to 100,000.
    pub proximity_notification_radius: Option<i32>,
}

/// Delivery settings for a static or live location.
#[derive(Clone, Debug, Default)]
pub struct SendLocationOptions {
    pub silent: bool,
    /// Request Telegram's protection against forwarding and saving (bots only).
    pub protect_content: bool,
    pub delivery: SendMediaOptions,
}

/// Send a map point with optional horizontal accuracy and delivery settings.
/// The existing [`send_location`] helper keeps its original behavior.
pub async fn send_location_with_options(
    client: Arc<Client>,
    peer: types::InputPeer,
    point: LocationPoint,
    options: SendLocationOptions,
) -> Result<Option<i32>, ClientError> {
    let media = types::ctor::InputMediaGeoPoint {
        geo_point: Box::new(point.into_input()?),
    }
    .into();
    let request = location_request(client.stored().is_bot, peer, media, options)?;
    invoke_media_send(&client, request, None).await
}

/// Start sharing a live location for the requested period in seconds.
/// The caller must explicitly update or stop it; this does not track position
/// or start a background task. Live locations cannot be scheduled by this helper.
pub async fn send_live_location(
    client: Arc<Client>,
    peer: types::InputPeer,
    point: LocationPoint,
    period: i32,
    live: LiveLocationOptions,
    options: SendLocationOptions,
) -> Result<Option<i32>, ClientError> {
    if options.delivery.schedule_date.is_some() {
        return Err(ClientError::InvalidArgument(
            "live locations cannot be scheduled",
        ));
    }
    let media = live_location_media(point, Some(period), live)?;
    let request = location_request(client.stored().is_bot, peer, media, options)?;
    invoke_media_send(&client, request, None).await
}

fn location_request(
    is_bot: bool,
    peer: types::InputPeer,
    media: types::InputMedia,
    options: SendLocationOptions,
) -> Result<functions::MessagesSendMedia, ClientError> {
    if matches!(peer, types::InputPeer::InputPeerEmpty(_))
        || options.delivery.format.is_some()
        || options.delivery.entities.is_some()
    {
        return Err(ClientError::InvalidArgument(
            "location sending requires a concrete peer and does not accept caption formatting",
        ));
    }
    if options.protect_content && !is_bot {
        return Err(ClientError::InvalidArgument(
            "location content protection requires a bot session",
        ));
    }
    let mut request = media_request(peer, media, String::new(), options.delivery)?;
    request.silent = options.silent;
    request.noforwards = options.protect_content;
    Ok(request)
}

pub(super) fn live_location_media(
    point: LocationPoint,
    period: Option<i32>,
    options: LiveLocationOptions,
) -> Result<types::InputMedia, ClientError> {
    if period.is_some_and(|period| period <= 0)
        || options
            .heading
            .is_some_and(|heading| !(1..=360).contains(&heading))
        || options
            .proximity_notification_radius
            .is_some_and(|radius| !(0..=100_000).contains(&radius))
    {
        return Err(ClientError::InvalidArgument(
            "invalid live location period, heading, or proximity radius",
        ));
    }
    Ok(types::ctor::InputMediaGeoLive {
        stopped: false,
        geo_point: Box::new(point.into_input()?),
        heading: options.heading,
        period,
        proximity_notification_radius: options.proximity_notification_radius,
    }
    .into())
}

pub async fn send_contact(
    client: Arc<Client>,
    peer: types::InputPeer,
    phone_number: String,
    first_name: String,
    last_name: String,
    vcard: String,
) -> Result<Option<i32>, ClientError> {
    send_input_media(
        client,
        peer,
        types::InputMedia::InputMediaContact(types::ctor::InputMediaContact {
            phone_number,
            first_name,
            last_name,
            vcard,
        }),
        String::new(),
        None,
    )
    .await
}

pub async fn send_dice(
    client: Arc<Client>,
    peer: types::InputPeer,
    emoticon: String,
) -> Result<Option<i32>, ClientError> {
    send_input_media(
        client,
        peer,
        types::InputMedia::InputMediaDice(types::ctor::InputMediaDice { emoticon }),
        String::new(),
        None,
    )
    .await
}

pub async fn send_venue(
    client: Arc<Client>,
    peer: types::InputPeer,
    latitude: f64,
    longitude: f64,
    title: String,
    address: String,
    provider: String,
    venue_id: String,
    venue_type: String,
) -> Result<Option<i32>, ClientError> {
    send_input_media(
        client,
        peer,
        types::InputMedia::InputMediaVenue(types::ctor::InputMediaVenue {
            geo_point: Box::new(types::InputGeoPoint::InputGeoPoint(
                types::ctor::InputGeoPoint {
                    lat: latitude,
                    long: longitude,
                    accuracy_radius: None,
                },
            )),
            title,
            address,
            provider,
            venue_id,
            venue_type,
        }),
        String::new(),
        None,
    )
    .await
}

pub async fn send_game(
    client: Arc<Client>,
    peer: types::InputPeer,
    bot: types::InputUser,
    short_name: String,
) -> Result<Option<i32>, ClientError> {
    send_input_media(
        client,
        peer,
        types::InputMedia::InputMediaGame(types::ctor::InputMediaGame {
            id: Box::new(types::InputGame::InputGameShortName(
                types::ctor::InputGameShortName {
                    bot_id: Box::new(bot),
                    short_name,
                },
            )),
        }),
        String::new(),
        None,
    )
    .await
}

fn paid_media_input(
    stars_amount: i64,
    extended_media: Vec<types::InputMedia>,
    payload: Option<String>,
) -> Result<types::InputMedia, ClientError> {
    if stars_amount <= 0 {
        return Err(ClientError::InvalidArgument(
            "paid media requires a positive Stars price",
        ));
    }
    if extended_media.is_empty() || extended_media.len() > 10 {
        return Err(ClientError::InvalidArgument(
            "paid media requires between 1 and 10 extended media items",
        ));
    }
    if let Some(payload) = &payload {
        if payload.len() > 128 {
            return Err(ClientError::InvalidArgument(
                "paid media payload must not exceed 128 bytes",
            ));
        }
    }
    Ok(types::ctor::InputMediaPaidMedia {
        stars_amount,
        extended_media,
        payload,
    }
    .into())
}

/// Send media hidden behind a Telegram Stars paywall. Callers upload or
/// construct the extended media first; this helper does not upload files.
/// Buyers pay `stars_amount` Stars to reveal the content. The payload is
/// an opaque string echoed back in purchase updates for reconciliation.
/// The mutation is not retried.
pub async fn send_paid_media(
    client: Arc<Client>,
    peer: types::InputPeer,
    stars_amount: i64,
    extended_media: Vec<types::InputMedia>,
    payload: Option<String>,
) -> Result<Option<i32>, ClientError> {
    let media = paid_media_input(stars_amount, extended_media, payload)?;
    send_input_media(client, peer, media, String::new(), None).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use types::ctor;

    #[test]
    fn paid_media_validates_and_builds_wire() {
        use crate::tl::{TlRead, TlWrite};
        let photo: types::InputMedia = types::ctor::InputMediaPhoto {
            id: Box::new(
                types::ctor::InputPhoto {
                    id: 7,
                    access_hash: 8,
                    file_reference: crate::tl::primitives::TlBytes(vec![1]),
                }
                .into(),
            ),
            spoiler: false,
            video: None,
            live_photo: false,
            ttl_seconds: None,
        }
        .into();
        assert!(paid_media_input(0, vec![photo.clone()], None).is_err());
        assert!(paid_media_input(5, vec![], None).is_err());
        assert!(paid_media_input(5, vec![photo.clone(); 11], None).is_err());
        let media = paid_media_input(5, vec![photo], Some("order-1".into())).unwrap();
        let types::InputMedia::InputMediaPaidMedia(value) = &media else {
            panic!("expected paid media");
        };
        assert_eq!(value.stars_amount, 5);
        assert_eq!(value.extended_media.len(), 1);
        assert_eq!(value.payload.as_deref(), Some("order-1"));
        let bytes = media.write_vec();
        let mut body = bytes.as_slice();
        let decoded = types::InputMedia::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert!(matches!(decoded, types::InputMedia::InputMediaPaidMedia(_)));
    }

    #[test]
    fn live_location_send_keeps_accuracy_period_and_proximity_flags() {
        use crate::tl::{TlRead, TlWrite};
        let point = LocationPoint {
            latitude: 37.4,
            longitude: -122.1,
            accuracy_radius: Some(0),
        };
        let live = LiveLocationOptions {
            heading: Some(360),
            proximity_notification_radius: Some(0),
        };
        let media = live_location_media(point, Some(i32::MAX), live).unwrap();
        let peer = ctor::InputPeerChat { chat_id: 81 }.into();
        let request = location_request(
            false,
            peer,
            media,
            SendLocationOptions {
                silent: true,
                ..Default::default()
            },
        )
        .unwrap();
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesSendMedia::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert!(decoded.silent && !decoded.noforwards);
        let types::InputMedia::InputMediaGeoLive(media) = *decoded.media else {
            panic!("expected live location")
        };
        assert!(!media.stopped);
        assert_eq!(media.period, Some(i32::MAX));
        assert_eq!(media.heading, Some(360));
        assert_eq!(media.proximity_notification_radius, Some(0));
        let types::InputGeoPoint::InputGeoPoint(point_on_wire) = *media.geo_point else {
            panic!("expected coordinates")
        };
        assert_eq!(
            (
                point_on_wire.lat,
                point_on_wire.long,
                point_on_wire.accuracy_radius
            ),
            (37.4, -122.1, Some(0))
        );
        assert!(
            LocationPoint {
                latitude: f64::NAN,
                ..point
            }
            .into_input()
            .is_err()
        );
        assert!(live_location_media(point, Some(0), live).is_err());
    }

    #[test]
    fn explicit_preview_wire_keeps_url_size_and_fallback_independent_of_text() {
        use crate::tl::{TlRead, TlWrite};
        let peer: types::InputPeer = ctor::InputPeerUser {
            user_id: 81,
            access_hash: 9,
        }
        .into();
        let url = "https://example.com/%2F?x=A";
        for (size, optional, caption) in [
            (WebPagePreviewSize::Auto, false, ""),
            (
                WebPagePreviewSize::Small,
                false,
                "Other URL: https://example.org",
            ),
            (WebPagePreviewSize::Large, true, "Fallback"),
        ] {
            let request = web_page_request(
                true,
                peer.clone(),
                url.into(),
                caption.into(),
                SendWebPageOptions {
                    size,
                    optional,
                    above_text: true,
                    silent: true,
                    protect_content: true,
                    delivery: SendMediaOptions {
                        schedule_date: Some(100),
                        ..Default::default()
                    },
                },
            )
            .unwrap();
            let bytes = request.write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::MessagesSendMedia::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!(decoded.message, caption);
            assert_eq!(decoded.schedule_date, Some(100));
            assert!(decoded.invert_media && decoded.silent && decoded.noforwards);
            let types::InputMedia::InputMediaWebPage(preview) = *decoded.media else {
                panic!("expected explicit preview")
            };
            assert_eq!(preview.url, url);
            assert_eq!(preview.optional, optional);
            assert_eq!(preview.force_small_media, size == WebPagePreviewSize::Small);
            assert_eq!(preview.force_large_media, size == WebPagePreviewSize::Large);
        }
        assert!(
            web_page_request(
                false,
                peer.clone(),
                " ".into(),
                String::new(),
                Default::default()
            )
            .is_err()
        );
        assert!(
            web_page_request(
                false,
                peer,
                url.into(),
                String::new(),
                SendWebPageOptions {
                    protect_content: true,
                    ..Default::default()
                }
            )
            .is_err()
        );
    }

    #[test]
    fn rich_send_keeps_structured_payload_separate_from_plain_text() {
        use crate::tl::{TlRead, TlWrite};
        let peer: types::InputPeer = ctor::InputPeerUser {
            user_id: 81,
            access_hash: 9,
        }
        .into();
        let rich: types::InputRichMessage = ctor::InputRichMessageHTML {
            rtl: true,
            noautolink: false,
            html: "<b>Hello</b>".into(),
            files: None,
        }
        .into();
        let options = SendRichMessageOptions {
            reply: Some(TextReply::Message {
                message_id: 51,
                forum_topic_id: None,
                quote: None,
            }),
            silent: true,
            protect_content: true,
            effect: Some(9_000_000_001),
            ..Default::default()
        };
        let request =
            rich_message_request(true, peer.clone(), rich.clone(), options.clone()).unwrap();
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesSendMessage::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.peer, peer);
        assert!(decoded.message.is_empty() && decoded.entities.is_none());
        assert_eq!(decoded.rich_message.as_deref(), Some(&rich));
        assert!(
            matches!(decoded.reply_to.as_deref(), Some(types::InputReplyTo::InputReplyToMessage(reply)) if reply.reply_to_msg_id == 51)
        );
        assert!(decoded.silent && decoded.noforwards);
        assert_eq!(decoded.effect, Some(9_000_000_001));
        assert!(!decoded.allow_paid_floodskip && decoded.allow_paid_stars.is_none());
        assert!(rich_message_request(false, peer, rich, options).is_err());
    }

    #[test]
    fn poll_and_checklist_replies_keep_the_item_target_and_forum_routing() {
        use crate::tl::{TlRead, TlWrite};
        let option = vec![0xff, 0, b'0'];
        for (target, task, bytes, top) in [
            (
                TextReply::ChecklistTask {
                    message_id: 51,
                    forum_topic_id: Some(8),
                    task_id: 3,
                },
                Some(3),
                None,
                Some(8),
            ),
            (
                TextReply::PollOption {
                    message_id: 51,
                    forum_topic_id: Some(1),
                    option: option.clone(),
                },
                None,
                Some(option.as_slice()),
                None,
            ),
        ] {
            let request = text_reply_input(target).unwrap().unwrap();
            let encoded = request.write_vec();
            let mut body = encoded.as_slice();
            let types::InputReplyTo::InputReplyToMessage(decoded) =
                types::InputReplyTo::read_body(&mut body).unwrap()
            else {
                panic!("expected a message reply");
            };
            assert!(body.is_empty());
            assert_eq!(decoded.reply_to_msg_id, 51);
            assert_eq!(decoded.top_msg_id, top);
            assert_eq!(decoded.todo_item_id, task);
            assert_eq!(
                decoded
                    .poll_option
                    .as_ref()
                    .map(|option| option.0.as_slice()),
                bytes
            );
            assert!(decoded.reply_to_peer_id.is_none() && decoded.monoforum_peer_id.is_none());
        }
    }

    #[test]
    fn item_replies_reject_missing_or_invalid_ids() {
        for target in [
            TextReply::ChecklistTask {
                message_id: 51,
                forum_topic_id: None,
                task_id: 0,
            },
            TextReply::PollOption {
                message_id: 51,
                forum_topic_id: None,
                option: vec![],
            },
            TextReply::ChecklistTask {
                message_id: -1,
                forum_topic_id: None,
                task_id: 3,
            },
            TextReply::PollOption {
                message_id: 51,
                forum_topic_id: Some(0),
                option: vec![1],
            },
        ] {
            assert!(matches!(
                text_reply_input(target),
                Err(ClientError::InvalidArgument(_))
            ));
        }
    }

    #[test]
    fn text_and_media_keep_explicit_sender_separate_from_destination() {
        use crate::tl::{TlRead, TlWrite};
        let peer: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 81,
            access_hash: 9,
        }
        .into();
        let sender: types::InputPeer = ctor::InputPeerSelf {}.into();
        for (send_as, effect) in [(None, None), (Some(sender), Some(9_000_000_001))] {
            let text = text_request(
                false,
                peer.clone(),
                "hello".into(),
                SendTextOptions {
                    send_as: send_as.clone(),
                    effect,
                    ..Default::default()
                },
            )
            .unwrap();
            let media = media_request(
                peer.clone(),
                ctor::InputMediaEmpty {}.into(),
                String::new(),
                SendMediaOptions {
                    send_as: send_as.clone(),
                    effect,
                    ..Default::default()
                },
            )
            .unwrap();
            let bytes = text.write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::MessagesSendMessage::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!(*decoded.peer, peer);
            assert_eq!(decoded.send_as.as_deref(), send_as.as_ref());
            assert_eq!(decoded.effect, effect);
            let bytes = media.write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::MessagesSendMedia::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!(*decoded.peer, peer);
            assert_eq!(decoded.send_as.as_deref(), send_as.as_ref());
            assert_eq!(decoded.effect, effect);
        }
        assert!(matches!(
            send_as_input(Some(ctor::InputPeerEmpty {}.into())),
            Err(ClientError::InvalidArgument(_))
        ));
    }

    fn target(reply: TextReply) -> Option<(i32, Option<i32>)> {
        text_reply_input(reply).unwrap().map(|reply| {
            let types::InputReplyTo::InputReplyToMessage(reply) = reply else {
                panic!("expected message target")
            };
            (reply.reply_to_msg_id, reply.top_msg_id)
        })
    }

    #[test]
    fn forum_reply_uses_top_id_only_for_a_non_root_message_outside_general() {
        assert_eq!(target(TextReply::ForumTopic { topic_id: 1 }), None);
        assert_eq!(
            target(TextReply::ForumTopic { topic_id: 8 }),
            Some((8, None))
        );
        for (id, topic, top) in [
            (9, None, None),
            (9, Some(1), None),
            (8, Some(8), None),
            (9, Some(8), Some(8)),
        ] {
            assert_eq!(
                target(TextReply::Message {
                    message_id: id,
                    forum_topic_id: topic,
                    quote: None
                }),
                Some((id, top))
            );
        }
    }

    #[test]
    fn quoted_reply_preserves_zero_offset_and_keeps_quote_entities_separate() {
        let peer = ctor::InputPeerChat { chat_id: 72 }.into();
        let bold: types::MessageEntity = ctor::MessageEntityBold {
            offset: 0,
            length: 2,
        }
        .into();
        let italic: types::MessageEntity = ctor::MessageEntityItalic {
            offset: 0,
            length: 3,
        }
        .into();
        let request = text_request(
            true,
            peer,
            "new".into(),
            SendTextOptions {
                entities: Some(vec![italic.clone()]),
                reply: Some(TextReply::Message {
                    message_id: 9,
                    forum_topic_id: Some(8),
                    quote: Some(ReplyQuote {
                        text: "\u{1f642}".into(),
                        entities: Some(vec![bold.clone()]),
                        offset: Some(0),
                    }),
                }),
                schedule_date: Some(100),
                ..SendTextOptions::default()
            },
        )
        .unwrap();
        assert!(request.no_webpage);
        assert_eq!(request.message, "new");
        assert_eq!(request.schedule_date, Some(100));
        assert_eq!(request.entities, Some(vec![italic]));
        assert!(matches!(
            request.reply_to.as_deref(),
            Some(types::InputReplyTo::InputReplyToMessage(reply))
            if reply.reply_to_msg_id == 9
                && reply.top_msg_id == Some(8)
                && reply.reply_to_peer_id.is_none()
                && reply.quote_text.as_deref() == Some("\u{1f642}")
                && reply.quote_offset == Some(0)
                && reply.quote_entities.as_deref() == Some(&[bold][..])
        ));
    }

    #[test]
    fn invalid_reply_options_fail_during_request_construction() {
        let peer: types::InputPeer = ctor::InputPeerSelf {}.into();
        let request = |reply| {
            text_request(
                false,
                peer.clone(),
                "text".into(),
                SendTextOptions {
                    reply: Some(reply),
                    ..SendTextOptions::default()
                },
            )
        };
        assert!(request(TextReply::ForumTopic { topic_id: 0 }).is_err());
        assert!(
            request(TextReply::Message {
                message_id: 0,
                forum_topic_id: None,
                quote: None
            })
            .is_err()
        );
        for (text, offset) in [("", Some(0)), ("valid", Some(-1))] {
            assert!(
                request(TextReply::Message {
                    message_id: 9,
                    forum_topic_id: None,
                    quote: Some(ReplyQuote {
                        text: text.into(),
                        offset,
                        entities: None
                    })
                })
                .is_err()
            );
        }
        assert!(
            text_request(
                false,
                peer,
                "text".into(),
                SendTextOptions {
                    format: Some(TextFormat::Html),
                    entities: Some(vec![]),
                    ..SendTextOptions::default()
                }
            )
            .is_err()
        );
    }

    #[test]
    fn media_request_preserves_caption_markup_and_subtopic_reply() {
        let peer: types::InputPeer = ctor::InputPeerChat { chat_id: 72 }.into();
        let media: types::InputMedia = ctor::InputMediaEmpty {}.into();
        let markup = inline_url_markup(vec![vec![("site".into(), "https://example.com".into())]]);
        let bold: types::MessageEntity = ctor::MessageEntityBold {
            offset: 0,
            length: 2,
        }
        .into();
        let request = media_request(
            peer.clone(),
            media.clone(),
            "cap".into(),
            SendMediaOptions {
                entities: Some(vec![bold.clone()]),
                reply: Some(TextReply::Message {
                    message_id: 9,
                    forum_topic_id: Some(8),
                    quote: None,
                }),
                reply_markup: Some(markup.clone()),
                schedule_date: Some(100),
                ..SendMediaOptions::default()
            },
        )
        .unwrap();
        assert_eq!(*request.peer, peer);
        assert_eq!(*request.media, media);
        assert_eq!(request.message, "cap");
        assert_eq!(request.entities, Some(vec![bold]));
        assert_eq!(request.reply_markup.as_deref(), Some(&markup));
        assert_eq!(request.schedule_date, Some(100));
        assert!(
            matches!(request.reply_to.as_deref(), Some(types::InputReplyTo::InputReplyToMessage(reply)) if (reply.reply_to_msg_id, reply.top_msg_id) == (9, Some(8)))
        );
        assert!(
            media_request(
                peer,
                media,
                "cap".into(),
                SendMediaOptions {
                    format: Some(TextFormat::Html),
                    entities: Some(vec![]),
                    ..SendMediaOptions::default()
                }
            )
            .is_err()
        );
    }

    fn outgoing_message(id: i32) -> types::Message {
        use crate::tl::{TlRead, TlWrite};
        let mut body = Vec::new();
        (1u32 << 1).write_body(&mut body);
        0u32.write_body(&mut body);
        id.write_body(&mut body);
        types::Peer::from(ctor::PeerChat { chat_id: 72 }).write_body(&mut body);
        1i32.write_body(&mut body);
        "caption".to_owned().write_body(&mut body);
        ctor::Message::read_body(&mut body.as_slice())
            .unwrap()
            .into()
    }

    #[test]
    fn scheduled_send_prefers_the_queue_id_but_normal_send_uses_live_update() {
        let scheduled = ctor::UpdateNewScheduledMessage {
            message: Box::new(outgoing_message(35)),
        }
        .into();
        let live = ctor::UpdateNewMessage {
            message: Box::new(outgoing_message(99)),
            pts: 1,
            pts_count: 1,
        }
        .into();
        let response = ctor::Updates {
            updates: vec![live, scheduled],
            users: vec![],
            chats: vec![],
            date: 1,
            seq: 1,
        }
        .into();
        assert_eq!(sent_message_id(&response, true, 5), Some(35));
        assert_eq!(sent_message_id(&response, false, 5), Some(99));
    }

    #[test]
    fn scheduled_send_correlates_the_request_or_declines_ambiguous_updates() {
        let queued = |id| {
            ctor::UpdateNewScheduledMessage {
                message: Box::new(outgoing_message(id)),
            }
            .into()
        };
        let response = |updates| {
            ctor::Updates {
                updates,
                users: vec![],
                chats: vec![],
                date: 1,
                seq: 1,
            }
            .into()
        };
        let updates = vec![
            queued(11),
            queued(12),
            ctor::UpdateMessageID {
                id: 11,
                random_id: 4,
            }
            .into(),
            ctor::UpdateMessageID {
                id: 12,
                random_id: 5,
            }
            .into(),
        ];
        let response = response(updates);
        assert_eq!(sent_message_id(&response, true, 5), Some(12));
        assert_eq!(sent_message_id(&response, true, 6), None);
    }

    #[test]
    fn cross_chat_reply_keeps_the_target_peer_distinct_from_the_forum_destination() {
        let sender: types::InputPeer = ctor::InputPeerChat { chat_id: 40 }.into();
        let destination: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 92,
            access_hash: 4,
        }
        .into();
        let request = text_request(
            false,
            destination.clone(),
            "reply".into(),
            SendTextOptions {
                reply: Some(TextReply::CrossChatMessage {
                    source_peer: sender.clone(),
                    message_id: 11,
                    forum_topic_id: Some(11),
                    quote: Some(ReplyQuote {
                        text: "excerpt".into(),
                        entities: None,
                        offset: Some(0),
                    }),
                }),
                ..SendTextOptions::default()
            },
        )
        .unwrap();
        assert_eq!(*request.peer, destination);
        assert!(
            matches!(request.reply_to.as_deref(), Some(types::InputReplyTo::InputReplyToMessage(reply)) if reply.reply_to_peer_id.as_deref() == Some(&sender) && reply.reply_to_msg_id == 11 && reply.top_msg_id == Some(11) && reply.quote_text.as_deref() == Some("excerpt") && reply.quote_offset == Some(0))
        );
    }

    #[test]
    fn story_and_direct_message_targets_use_distinct_tl_variants() {
        use types::InputReplyTo::*;
        let user: types::InputPeer = ctor::InputPeerUser {
            user_id: 81,
            access_hash: 9,
        }
        .into();
        let story = text_reply_input(TextReply::Story {
            peer: user.clone(),
            story_id: 5,
        })
        .unwrap();
        assert!(
            matches!(story, Some(InputReplyToStory(reply)) if *reply.peer == user && reply.story_id == 5)
        );
        let topic = text_reply_input(TextReply::DirectMessageTopic {
            topic_peer: user.clone(),
        })
        .unwrap();
        assert!(
            matches!(topic, Some(InputReplyToMonoForum(reply)) if *reply.monoforum_peer_id == user)
        );
        let reply = text_reply_input(TextReply::DirectMessage {
            topic_peer: user,
            message_id: 7,
            quote: None,
        })
        .unwrap();
        assert!(
            matches!(reply, Some(InputReplyToMessage(reply)) if reply.reply_to_msg_id == 7 && reply.top_msg_id.is_none() && reply.reply_to_peer_id.is_none() && matches!(reply.monoforum_peer_id.as_deref(), Some(types::InputPeer::InputPeerUser(user)) if user.user_id == 81))
        );
    }

    #[test]
    fn alternate_reply_targets_validate_peer_and_identifier() {
        let empty: types::InputPeer = ctor::InputPeerEmpty {}.into();
        let user: types::InputPeer = ctor::InputPeerSelf {}.into();
        for reply in [
            TextReply::Story {
                peer: user.clone(),
                story_id: 0,
            },
            TextReply::Story {
                peer: empty.clone(),
                story_id: 1,
            },
            TextReply::CrossChatMessage {
                source_peer: empty.clone(),
                message_id: 1,
                forum_topic_id: None,
                quote: None,
            },
            TextReply::DirectMessageTopic { topic_peer: empty },
            TextReply::DirectMessage {
                topic_peer: user,
                message_id: 0,
                quote: None,
            },
        ] {
            assert!(matches!(
                text_reply_input(reply),
                Err(ClientError::InvalidArgument(_))
            ));
        }
    }
}
