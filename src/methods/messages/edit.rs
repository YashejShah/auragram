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
use super::send::{LiveLocationOptions, LocationPoint, checklist_media, live_location_media};
use crate::entities::{parse_html, parse_markdown};
use crate::{Client, ClientError};
use crate::tl::generated::{functions, types};
use std::sync::Arc;
use std::time::Duration;

pub async fn delete_scheduled_messages(
    client: Arc<Client>,
    peer: types::InputPeer,
    ids: Vec<i32>,
) -> Result<(), ClientError> {
    let _: types::Updates = client
        .invoke(
            &functions::MessagesDeleteScheduledMessages {
                peer: Box::new(peer),
                id: ids,
            },
            Duration::from_secs(20),
        )
        .await?;
    Ok(())
}

pub async fn delete_messages(
    client: Arc<Client>,
    ids: Vec<i32>,
    revoke: bool,
) -> Result<(), ClientError> {
    let _: types::MessagesAffectedMessages = client
        .invoke(
            &functions::MessagesDeleteMessages { revoke, id: ids },
            Duration::from_secs(20),
        )
        .await?;
    Ok(())
}

pub async fn edit_message_reply_markup(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    reply_markup: types::ReplyMarkup,
) -> Result<(), ClientError> {
    let _: types::Updates = client
        .invoke(
            &functions::MessagesEditMessage {
                no_webpage: client.params().disable_web_page_preview,
                invert_media: false,
                peer: Box::new(peer),
                id: message_id,
                message: None,
                media: None,
                reply_markup: Some(Box::new(reply_markup)),
                entities: None,
                schedule_date: None,
                schedule_repeat_period: None,
                quick_reply_shortcut_id: None,
                rich_message: None,
            },
            Duration::from_secs(20),
        )
        .await?;
    Ok(())
}

pub async fn edit_message_caption(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    caption: String,
) -> Result<(), ClientError> {
    edit_message_caption_entities(client, peer, message_id, caption, None).await
}

pub async fn edit_message_caption_markdown(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    caption: String,
) -> Result<(), ClientError> {
    let parsed = resolve_mentions(&client, parse_markdown(&caption)).await?;
    edit_message_caption_entities(client, peer, message_id, parsed.text, Some(parsed.entities))
        .await
}

pub async fn edit_message_caption_entities(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    caption: String,
    entities: Option<Vec<types::MessageEntity>>,
) -> Result<(), ClientError> {
    let _: types::Updates = client
        .invoke(
            &functions::MessagesEditMessage {
                no_webpage: client.params().disable_web_page_preview,
                invert_media: false,
                peer: Box::new(peer),
                id: message_id,
                message: Some(caption),
                media: None,
                reply_markup: None,
                entities,
                schedule_date: None,
                schedule_repeat_period: None,
                quick_reply_shortcut_id: None,
                rich_message: None,
            },
            Duration::from_secs(20),
        )
        .await?;
    Ok(())
}

pub async fn edit_message_media(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    media: types::InputMedia,
    caption: Option<String>,
) -> Result<(), ClientError> {
    let _: types::Updates = client
        .invoke(
            &functions::MessagesEditMessage {
                no_webpage: client.params().disable_web_page_preview,
                invert_media: false,
                peer: Box::new(peer),
                id: message_id,
                message: caption,
                media: Some(Box::new(media)),
                reply_markup: None,
                entities: None,
                schedule_date: None,
                schedule_repeat_period: None,
                quick_reply_shortcut_id: None,
                rich_message: None,
            },
            Duration::from_secs(20),
        )
        .await?;
    Ok(())
}

pub async fn edit_text(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    text: impl Into<String>,
) -> Result<(), ClientError> {
    edit_text_internal(client, peer, message_id, text.into(), None, None).await
}

pub async fn edit_text_with_entities(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    text: impl Into<String>,
    entities: Vec<types::MessageEntity>,
) -> Result<(), ClientError> {
    edit_text_internal(client, peer, message_id, text.into(), Some(entities), None).await
}

pub async fn edit_markdown(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    markdown: impl AsRef<str>,
) -> Result<(), ClientError> {
    let parsed = resolve_mentions(&client, parse_markdown(markdown.as_ref())).await?;
    edit_text_internal(client, peer, message_id, parsed.text, Some(parsed.entities), None).await
}

pub async fn edit_html(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    html: impl AsRef<str>,
) -> Result<(), ClientError> {
    let parsed = resolve_mentions(&client, parse_html(html.as_ref())).await?;
    edit_text_internal(client, peer, message_id, parsed.text, Some(parsed.entities), None).await
}

/// Edit text or a media caption using an explicit formatting dialect.
/// Reply markup is optional; numeric `tg://user` links use the same
/// resolution rules as [`edit_html`].
pub async fn edit_formatted_text(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    text: impl AsRef<str>,
    format: TextFormat,
    reply_markup: Option<types::ReplyMarkup>,
) -> Result<(), ClientError> {
    let parsed = parse_and_resolve(&client, text.as_ref(), format).await?;
    edit_text_internal(
        client,
        peer,
        message_id,
        parsed.text,
        Some(parsed.entities),
        reply_markup,
    )
    .await
}

/// Formatting and keyboard options for [`edit_scheduled_text`].
#[derive(Clone, Debug, Default)]
pub struct EditScheduledTextOptions {
    /// Parse the replacement text and resolve numeric mentions.
    pub format: Option<TextFormat>,
    /// Explicit entities for the replacement text; mutually exclusive with `format`.
    pub entities: Option<Vec<types::MessageEntity>>,
    /// Optional replacement reply markup.
    pub reply_markup: Option<types::ReplyMarkup>,
}

/// Edit the text or caption of a queued message and set its scheduled send time.
/// Requires a user session. Use the ID in this chat's schedule queue, not a
/// sent message ID. Pass the existing Unix timestamp (seconds) to keep the same
/// send time. Telegram validates the timestamp and the target message.
pub async fn edit_scheduled_text(
    client: Arc<Client>,
    peer: types::InputPeer,
    scheduled_message_id: i32,
    schedule_date: i32,
    text: impl Into<String>,
    options: EditScheduledTextOptions,
) -> Result<(), ClientError> {
    let format = options.format;
    let mut request = scheduled_edit_request(
        client.stored().is_bot,
        client.params().disable_web_page_preview,
        peer,
        scheduled_message_id,
        schedule_date,
        text.into(),
        options,
    )?;
    if let Some(format) = format {
        let text = request.message.as_deref().unwrap_or_default();
        let parsed = parse_and_resolve(&client, text, format).await?;
        request.message = Some(parsed.text);
        request.entities = Some(parsed.entities);
    }
    invoke_text_edit(&client, &request).await
}

fn scheduled_edit_request(
    is_bot: bool,
    no_webpage: bool,
    peer: types::InputPeer,
    id: i32,
    schedule_date: i32,
    text: String,
    options: EditScheduledTextOptions,
) -> Result<functions::MessagesEditMessage, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "scheduled edits require a user session",
        ));
    }
    if id <= 0 || schedule_date <= 0 || matches!(peer, types::InputPeer::InputPeerEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "scheduled edits require a concrete peer, positive queue ID and positive timestamp",
        ));
    }
    if options.format.is_some() && options.entities.is_some() {
        return Err(ClientError::InvalidArgument(
            "text format and explicit entities are mutually exclusive",
        ));
    }
    let mut request = text_edit_request(
        no_webpage,
        peer,
        id,
        text,
        options.entities,
        options.reply_markup,
    );
    request.schedule_date = Some(schedule_date);
    Ok(request)
}

async fn edit_text_internal(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    text: String,
    entities: Option<Vec<types::MessageEntity>>,
    reply_markup: Option<types::ReplyMarkup>,
) -> Result<(), ClientError> {
    let request = text_edit_request(
        client.params().disable_web_page_preview,
        peer,
        message_id,
        text,
        entities,
        reply_markup,
    );
    invoke_text_edit(&client, &request).await
}

fn text_edit_request(
    no_webpage: bool,
    peer: types::InputPeer,
    id: i32,
    text: String,
    entities: Option<Vec<types::MessageEntity>>,
    reply_markup: Option<types::ReplyMarkup>,
) -> functions::MessagesEditMessage {
    functions::MessagesEditMessage {
        no_webpage,
        invert_media: false,
        peer: Box::new(peer),
        id,
        message: Some(text),
        media: None,
        reply_markup: reply_markup.map(Box::new),
        entities,
        schedule_date: None,
        schedule_repeat_period: None,
        quick_reply_shortcut_id: None,
        rich_message: None,
    }
}

async fn invoke_text_edit(
    client: &Client,
    request: &functions::MessagesEditMessage,
) -> Result<(), ClientError> {
    let _: types::Updates = client.invoke(request, Duration::from_secs(20)).await?;
    Ok(())
}

/// Edit a message's text (HTML) and inline keyboard in one call — the
/// standard bot UI update path.
pub async fn edit_html_with_markup(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    html: impl AsRef<str>,
    reply_markup: types::ReplyMarkup,
) -> Result<(), ClientError> {
    let parsed = resolve_mentions(&client, parse_html(html.as_ref())).await?;
    edit_text_internal(client, peer, message_id, parsed.text, Some(parsed.entities), Some(reply_markup)).await
}

pub async fn set_pinned(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    pinned: bool,
    silent: bool,
) -> Result<(), ClientError> {
    let _: types::Updates = client
        .invoke(
            &functions::MessagesUpdatePinnedMessage {
                silent,
                unpin: !pinned,
                pm_oneside: false,
                peer: Box::new(peer),
                id: message_id,
            },
            Duration::from_secs(20),
        )
        .await?;
    Ok(())
}

pub async fn edit_chat_about(
    client: Arc<Client>,
    peer: types::InputPeer,
    about: impl Into<String>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::MessagesEditChatAbout {
                peer: Box::new(peer),
                about: about.into(),
            },
            Duration::from_secs(20),
        )
        .await
}

/// Change the automatic deletion period for messages in a chat from a user
/// session. A period of zero disables automatic deletion. Telegram validates
/// the period and the permissions required for the target chat; existing
/// messages are handled according to Telegram's rules.
pub async fn set_chat_message_auto_delete_time(
    client: Arc<Client>,
    peer: types::InputPeer,
    period: i32,
) -> Result<types::Updates, ClientError> {
    let request = history_ttl_request(client.stored().is_bot, peer, period)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

fn history_ttl_request(
    is_bot: bool,
    peer: types::InputPeer,
    period: i32,
) -> Result<functions::MessagesSetHistoryTTL, ClientError> {
    if is_bot || matches!(peer, types::InputPeer::InputPeerEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "changing message auto-deletion requires a user session and a concrete peer",
        ));
    }
    if period < 0 {
        return Err(ClientError::InvalidArgument(
            "message auto-deletion period must not be negative",
        ));
    }
    Ok(functions::MessagesSetHistoryTTL {
        peer: Box::new(peer),
        period,
    })
}

/// Enable or disable chat-wide content protection from a user session. This
/// controls forwarding, copying, saving, and screenshots as enforced by
/// Telegram and its clients. In a private chat, disabling protection enabled
/// by the other user can send a request instead of changing the state
/// immediately.
pub async fn set_chat_protected_content(
    client: Arc<Client>,
    peer: types::InputPeer,
    enabled: bool,
) -> Result<types::Updates, ClientError> {
    let request = content_protection_request(client.stored().is_bot, peer, enabled, None)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

/// Decision for a private chat's request to disable content protection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContentProtectionRequestDecision {
    /// Accept the request and disable content protection.
    Accept,
    /// Refuse the request by keeping or restoring content protection.
    Refuse,
}

/// Answer a request to disable content protection in a private chat. Accepting
/// sends `enabled = false`; refusing sends `enabled = true`. Telegram expires
/// the request after a successful answer and rejects reused or expired IDs.
pub async fn process_chat_protected_content_disable_request(
    client: Arc<Client>,
    peer: types::InputPeer,
    request_message_id: i32,
    decision: ContentProtectionRequestDecision,
) -> Result<types::Updates, ClientError> {
    let request = content_protection_response_request(
        client.stored().is_bot,
        peer,
        request_message_id,
        decision,
    )?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

fn content_protection_response_request(
    is_bot: bool,
    peer: types::InputPeer,
    request_message_id: i32,
    decision: ContentProtectionRequestDecision,
) -> Result<functions::MessagesToggleNoForwards, ClientError> {
    content_protection_request(
        is_bot,
        peer,
        decision == ContentProtectionRequestDecision::Refuse,
        Some(request_message_id),
    )
}

fn content_protection_request(
    is_bot: bool,
    peer: types::InputPeer,
    enabled: bool,
    request_msg_id: Option<i32>,
) -> Result<functions::MessagesToggleNoForwards, ClientError> {
    if is_bot || matches!(peer, types::InputPeer::InputPeerEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "changing content protection requires a user session and a concrete peer",
        ));
    }
    if request_msg_id.is_some_and(|id| id <= 0) {
        return Err(ClientError::InvalidArgument(
            "content protection request message ID must be positive",
        ));
    }
    Ok(functions::MessagesToggleNoForwards {
        peer: Box::new(peer),
        enabled,
        request_msg_id,
    })
}

/// Options for pinning one message.
///
/// By default Telegram notifies members and pins the message only on the
/// local side of a private chat, matching PyroBlack. In groups and channels
/// the private-chat visibility flag has no effect.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PinMessageOptions {
    /// Do not send a notification about the pin. Notifications are always
    /// disabled in channels.
    pub disable_notification: bool,
    /// Pin the message for both participants in a private chat. Leave false
    /// to pin it only for the current account.
    pub both_sides: bool,
}

fn validate_pin_target(peer: &types::InputPeer, message_id: i32) -> Result<(), ClientError> {
    if message_id < 0 || matches!(peer, types::InputPeer::InputPeerEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "pinning requires a concrete peer and nonnegative message ID",
        ));
    }
    Ok(())
}

fn pin_message_request(
    peer: types::InputPeer,
    message_id: i32,
    options: PinMessageOptions,
) -> Result<functions::MessagesUpdatePinnedMessage, ClientError> {
    validate_pin_target(&peer, message_id)?;
    if message_id == 0 {
        return Err(ClientError::InvalidArgument(
            "pinning requires a positive message ID",
        ));
    }
    Ok(functions::MessagesUpdatePinnedMessage {
        silent: options.disable_notification,
        unpin: false,
        pm_oneside: !options.both_sides,
        peer: Box::new(peer),
        id: message_id,
    })
}

/// Pin a message in a private chat, group, channel, or Saved Messages.
/// Users and bots can use this operation where Telegram grants permission.
/// The raw update envelope is returned without extracting the service message.
pub async fn pin_chat_message(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    options: PinMessageOptions,
) -> Result<types::Updates, ClientError> {
    let request = pin_message_request(peer, message_id, options)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

fn unpin_message_request(
    peer: types::InputPeer,
    message_id: Option<i32>,
) -> Result<functions::MessagesUpdatePinnedMessage, ClientError> {
    validate_pin_target(&peer, message_id.unwrap_or(0))?;
    Ok(functions::MessagesUpdatePinnedMessage {
        silent: false,
        unpin: true,
        pm_oneside: false,
        peer: Box::new(peer),
        id: message_id.unwrap_or(0),
    })
}

/// Unpin one message. Pass `None` to unpin the most recently pinned message,
/// matching Telegram's zero-ID behavior. The raw update envelope is returned.
pub async fn unpin_chat_message(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: Option<i32>,
) -> Result<types::Updates, ClientError> {
    let request = unpin_message_request(peer, message_id)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

fn unpin_all_chat_messages_request(
    peer: types::InputPeer,
    message_thread_id: Option<i32>,
) -> Result<functions::MessagesUnpinAllMessages, ClientError> {
    if matches!(peer, types::InputPeer::InputPeerEmpty(_))
        || message_thread_id.is_some_and(|id| id <= 0)
    {
        return Err(ClientError::InvalidArgument(
            "unpinning all messages requires a concrete peer and positive topic ID",
        ));
    }
    Ok(functions::MessagesUnpinAllMessages {
        peer: Box::new(peer),
        top_msg_id: message_thread_id,
        saved_peer_id: None,
    })
}

/// Clear all pinned messages in a chat or one forum topic. The raw affected
/// history result includes Telegram's message count. `message_thread_id`
/// must be positive when present.
pub async fn unpin_all_chat_messages(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_thread_id: Option<i32>,
) -> Result<types::MessagesAffectedHistory, ClientError> {
    let request = unpin_all_chat_messages_request(peer, message_thread_id)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

pub async fn unpin_all_messages(
    client: Arc<Client>,
    peer: types::InputPeer,
    top_msg_id: Option<i32>,
    saved_peer_id: Option<types::InputPeer>,
) -> Result<types::MessagesAffectedHistory, ClientError> {
    client
        .invoke(
            &functions::MessagesUnpinAllMessages {
                peer: Box::new(peer),
                top_msg_id,
                saved_peer_id: saved_peer_id.map(Box::new),
            },
            Duration::from_secs(20),
        )
        .await
}

/// Update the coordinates of an already posted live location.
/// The live period is left unset; this sends no new message.
pub async fn edit_live_location(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    point: LocationPoint,
    options: LiveLocationOptions,
) -> Result<types::Updates, ClientError> {
    let media = live_location_media(point, None, options)?;
    let request = live_location_edit_request(peer, message_id, Some(media))?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

/// Stop sharing an already posted live location without supplying coordinates.
pub async fn stop_live_location(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
) -> Result<types::Updates, ClientError> {
    let request = live_location_edit_request(peer, message_id, None)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

fn live_location_edit_request(
    peer: types::InputPeer,
    message_id: i32,
    media: Option<types::InputMedia>,
) -> Result<functions::MessagesEditMessage, ClientError> {
    if message_id <= 0 || matches!(peer, types::InputPeer::InputPeerEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "live location edits require a concrete peer and positive message ID",
        ));
    }
    let media = media.unwrap_or_else(|| {
        types::ctor::InputMediaGeoLive {
            stopped: true,
            geo_point: Box::new(types::ctor::InputGeoPointEmpty {}.into()),
            heading: None,
            period: None,
            proximity_notification_radius: None,
        }
        .into()
    });
    Ok(functions::MessagesEditMessage {
        no_webpage: false,
        invert_media: false,
        peer: Box::new(peer),
        id: message_id,
        message: None,
        media: Some(Box::new(media)),
        reply_markup: None,
        entities: None,
        schedule_date: None,
        schedule_repeat_period: None,
        quick_reply_shortcut_id: None,
        rich_message: None,
    })
}

/// Replace a message's checklist without appending a task service message.
/// Keep the IDs of retained tasks to preserve their completion state.
/// Pass `None` to leave the caption unchanged, or an empty caption to clear it.
pub async fn edit_message_checklist(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    checklist: types::TodoList,
    caption: Option<types::TextWithEntities>,
    reply_markup: Option<types::ReplyMarkup>,
) -> Result<types::Updates, ClientError> {
    let request = checklist_edit_request(
        client.params().disable_web_page_preview,
        peer,
        message_id,
        checklist,
        caption,
        reply_markup,
    )?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

fn checklist_edit_request(
    no_webpage: bool,
    peer: types::InputPeer,
    message_id: i32,
    checklist: types::TodoList,
    caption: Option<types::TextWithEntities>,
    reply_markup: Option<types::ReplyMarkup>,
) -> Result<functions::MessagesEditMessage, ClientError> {
    if message_id <= 0 || matches!(peer, types::InputPeer::InputPeerEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "editing a checklist requires a concrete peer and positive message ID",
        ));
    }
    let media = checklist_media(checklist)?;
    let (message, entities) = match caption {
        Some(types::TextWithEntities::TextWithEntities(caption)) => {
            (Some(caption.text), Some(caption.entities))
        }
        None => (None, None),
    };
    Ok(functions::MessagesEditMessage {
        no_webpage,
        invert_media: false,
        peer: Box::new(peer),
        id: message_id,
        message,
        media: Some(Box::new(media)),
        reply_markup: reply_markup.map(Box::new),
        entities,
        schedule_date: None,
        schedule_repeat_period: None,
        quick_reply_shortcut_id: None,
        rich_message: None,
    })
}

pub async fn toggle_todo_completed(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    completed: Vec<i32>,
    incompleted: Vec<i32>,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::MessagesToggleTodoCompleted {
                peer: Box::new(peer),
                msg_id: message_id,
                completed,
                incompleted,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn append_todo_list(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    items: Vec<types::TodoItem>,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::MessagesAppendTodoList {
                peer: Box::new(peer),
                msg_id: message_id,
                list: items,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn approve_suggested_post(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    schedule_date: Option<i32>,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::MessagesToggleSuggestedPostApproval {
                reject: false,
                peer: Box::new(peer),
                msg_id: message_id,
                schedule_date,
                reject_comment: None,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn decline_suggested_post(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    reject_comment: Option<String>,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::MessagesToggleSuggestedPostApproval {
                reject: true,
                peer: Box::new(peer),
                msg_id: message_id,
                schedule_date: None,
                reject_comment,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn send_scheduled_messages_now(
    client: Arc<Client>,
    peer: types::InputPeer,
    ids: Vec<i32>,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::MessagesSendScheduledMessages {
                peer: Box::new(peer),
                id: ids,
            },
            Duration::from_secs(20),
        )
        .await
}
#[cfg(test)]
mod tests {
    use super::*;
    use types::ctor;

    #[test]
    fn pin_and_unpin_requests_preserve_visibility_and_message_scope() {
        use crate::tl::{TlRead, TlWrite};
        let peer: types::InputPeer = ctor::InputPeerUser {
            user_id: 4_000_000_001,
            access_hash: -4,
        }
        .into();
        let bytes = pin_message_request(peer.clone(), 77, PinMessageOptions::default())
            .unwrap()
            .write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesUpdatePinnedMessage::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.peer, peer);
        assert_eq!(decoded.id, 77);
        assert!(!decoded.silent && !decoded.unpin && decoded.pm_oneside);

        let both_sides = pin_message_request(
            peer.clone(),
            77,
            PinMessageOptions {
                disable_notification: true,
                both_sides: true,
            },
        )
        .unwrap();
        assert!(both_sides.silent && !both_sides.unpin && !both_sides.pm_oneside);

        for (message_id, expected) in [(Some(88), 88), (None, 0)] {
            let bytes = unpin_message_request(peer.clone(), message_id)
                .unwrap()
                .write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::MessagesUpdatePinnedMessage::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!(*decoded.peer, peer);
            assert_eq!(decoded.id, expected);
            assert!(decoded.unpin);
            assert!(!decoded.silent && !decoded.pm_oneside);
        }

        let clear_topic = unpin_all_chat_messages_request(peer.clone(), Some(14)).unwrap();
        assert_eq!(*clear_topic.peer, peer);
        assert_eq!(clear_topic.top_msg_id, Some(14));
        assert_eq!(clear_topic.saved_peer_id, None);

        assert!(pin_message_request(peer.clone(), 0, PinMessageOptions::default()).is_err());
        assert!(unpin_message_request(peer.clone(), Some(-1)).is_err());
        assert!(unpin_all_chat_messages_request(peer, Some(0)).is_err());
        assert!(unpin_message_request(ctor::InputPeerEmpty {}.into(), Some(1)).is_err());
    }

    #[test]
    fn auto_delete_request_preserves_period_and_rejects_invalid_input() {
        use crate::tl::{TlRead, TlWrite};
        let peer: types::InputPeer = ctor::InputPeerChat { chat_id: 81 }.into();
        for period in [0, 86_400] {
            let bytes = history_ttl_request(false, peer.clone(), period)
                .unwrap()
                .write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::MessagesSetHistoryTTL::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!(*decoded.peer, peer);
            assert_eq!(decoded.period, period);
        }
        assert!(history_ttl_request(false, peer.clone(), -1).is_err());
        assert!(history_ttl_request(true, peer, 86_400).is_err());
        assert!(history_ttl_request(false, ctor::InputPeerEmpty {}.into(), 0).is_err());
    }

    #[test]
    fn content_protection_response_maps_accept_and_refuse_to_wire_enabled() {
        use crate::tl::{TlRead, TlWrite};
        let peer: types::InputPeer = ctor::InputPeerUser {
            user_id: 4_000_000_001,
            access_hash: -4,
        }
        .into();
        let bytes = content_protection_request(false, peer.clone(), true, None)
            .unwrap()
            .write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesToggleNoForwards::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.peer, peer);
        assert!(decoded.enabled);
        assert_eq!(decoded.request_msg_id, None);

        for (decision, enabled) in [
            (ContentProtectionRequestDecision::Accept, false),
            (ContentProtectionRequestDecision::Refuse, true),
        ] {
            let bytes = content_protection_response_request(false, peer.clone(), 77, decision)
                .unwrap()
                .write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::MessagesToggleNoForwards::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!(*decoded.peer, peer);
            assert_eq!(decoded.enabled, enabled);
            assert_eq!(decoded.request_msg_id, Some(77));
        }
        assert!(
            content_protection_response_request(
                false,
                peer.clone(),
                0,
                ContentProtectionRequestDecision::Accept
            )
            .is_err()
        );
        assert!(content_protection_request(true, peer, false, None).is_err());
        assert!(
            content_protection_request(false, ctor::InputPeerEmpty {}.into(), false, None).is_err()
        );
    }

    #[test]
    fn live_location_edit_distinguishes_update_from_stop() {
        use crate::tl::{TlRead, TlWrite};
        let peer: types::InputPeer = ctor::InputPeerChat { chat_id: 81 }.into();
        let point = LocationPoint {
            latitude: 10.0,
            longitude: 20.0,
            accuracy_radius: None,
        };
        let media = live_location_media(point, None, LiveLocationOptions::default()).unwrap();
        for input in [Some(media), None] {
            let stopped = input.is_none();
            let request = live_location_edit_request(peer.clone(), 51, input).unwrap();
            let bytes = request.write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::MessagesEditMessage::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!(decoded.id, 51);
            assert!(decoded.message.is_none() && decoded.schedule_date.is_none());
            let Some(types::InputMedia::InputMediaGeoLive(media)) = decoded.media.as_deref() else {
                panic!("expected live location edit")
            };
            assert_eq!(media.stopped, stopped);
            assert!(
                media.period.is_none()
                    && media.heading.is_none()
                    && media.proximity_notification_radius.is_none()
            );
            assert_eq!(
                matches!(
                    *media.geo_point,
                    types::InputGeoPoint::InputGeoPointEmpty(_)
                ),
                stopped
            );
        }
        assert!(live_location_edit_request(peer, 0, None).is_err());
    }

    #[test]
    fn checklist_edit_wire_preserves_task_ids_permissions_and_caption_choice() {
        use crate::tl::{TlRead, TlWrite};
        let title = |text: &str| {
            ctor::TextWithEntities {
                text: text.into(),
                entities: vec![],
            }
            .into()
        };
        let checklist = |ids: &[i32]| -> types::TodoList {
            ctor::TodoList {
                others_can_append: true,
                others_can_complete: false,
                title: Box::new(title("Packing")),
                list: ids
                    .iter()
                    .map(|&id| {
                        ctor::TodoItem {
                            id,
                            title: Box::new(title("Task")),
                        }
                        .into()
                    })
                    .collect(),
            }
            .into()
        };
        let peer: types::InputPeer = ctor::InputPeerChat { chat_id: 72 }.into();
        let todo = checklist(&[8, 3]);
        for caption in [None, Some(title(""))] {
            let clear = caption.is_some();
            let request =
                checklist_edit_request(false, peer.clone(), 51, todo.clone(), caption, None)
                    .unwrap();
            let bytes = request.write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::MessagesEditMessage::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!(*decoded.peer, peer);
            assert_eq!(decoded.id, 51);
            assert_eq!(decoded.message.as_deref(), clear.then_some(""));
            assert_eq!(decoded.entities, clear.then(Vec::new));
            assert!(
                matches!(decoded.media.as_deref(), Some(types::InputMedia::InputMediaTodo(media)) if *media.todo == todo)
            );
        }
        for ids in [&[][..], &[1, 1], &[0], &[-1]] {
            assert!(
                checklist_edit_request(false, peer.clone(), 51, checklist(ids), None, None)
                    .is_err()
            );
        }
        assert!(checklist_edit_request(false, peer, 0, todo, None, None).is_err());
    }

    #[test]
    fn scheduled_edit_uses_the_queue_id_and_includes_the_date() {
        let peer: types::InputPeer = ctor::InputPeerChat { chat_id: 7 }.into();
        let bold: types::MessageEntity = ctor::MessageEntityBold {
            offset: 0,
            length: 3,
        }
        .into();
        let markup = super::super::inline_url_markup(vec![vec![(
            "site".into(),
            "https://example.com".into(),
        )]]);
        let request = scheduled_edit_request(
            false,
            true,
            peer.clone(),
            14,
            1_800_000_000,
            "new".into(),
            EditScheduledTextOptions {
                entities: Some(vec![bold.clone()]),
                reply_markup: Some(markup.clone()),
                ..EditScheduledTextOptions::default()
            },
        )
        .unwrap();
        assert_eq!(*request.peer, peer);
        assert_eq!(request.id, 14);
        assert_eq!(request.message.as_deref(), Some("new"));
        assert_eq!(request.schedule_date, Some(1_800_000_000));
        assert!(
            request.no_webpage
                && request.media.is_none()
                && request.schedule_repeat_period.is_none()
        );
        assert_eq!(request.entities, Some(vec![bold]));
        assert_eq!(request.reply_markup.as_deref(), Some(&markup));
        let ordinary = text_edit_request(false, peer, 15, "same".into(), None, None);
        assert_eq!(ordinary.schedule_date, None);
    }

    #[test]
    fn scheduled_edit_validates_input_and_can_clear_a_caption() {
        let peer: types::InputPeer = ctor::InputPeerSelf {}.into();
        for (bot, destination, id, date) in [
            (true, peer.clone(), 1, 100),
            (false, peer.clone(), 0, 100),
            (false, peer.clone(), 1, 0),
            (false, ctor::InputPeerEmpty {}.into(), 1, 100),
        ] {
            assert!(
                scheduled_edit_request(
                    bot,
                    false,
                    destination,
                    id,
                    date,
                    "text".into(),
                    EditScheduledTextOptions::default()
                )
                .is_err()
            );
        }
        assert!(
            scheduled_edit_request(
                false,
                false,
                peer.clone(),
                1,
                100,
                "text".into(),
                EditScheduledTextOptions {
                    format: Some(TextFormat::Html),
                    entities: Some(vec![]),
                    ..EditScheduledTextOptions::default()
                }
            )
            .is_err()
        );
        let request = scheduled_edit_request(
            false,
            false,
            peer,
            1,
            100,
            String::new(),
            EditScheduledTextOptions::default(),
        )
        .unwrap();
        assert_eq!(request.message.as_deref(), Some(""));
    }
}
