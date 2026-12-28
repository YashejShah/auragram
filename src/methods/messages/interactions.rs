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
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;
use super::history::{get_messages_for_peer, mark_read};
use super::send::{SendMediaOptions, send_input_media, send_input_media_with_options};

/// Get the users who read a message in an eligible group or supergroup.
/// Returns Telegram's user IDs and Unix timestamps without fetching profiles.
/// This requires a user session and does not mark the message as read.
/// Telegram enforces group size and receipt retention limits.
pub async fn get_message_read_participants(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
) -> Result<Vec<types::ReadParticipantDate>, ClientError> {
    let request = read_participants_request(client.stored().is_bot, peer, message_id)?;
    client
        .invoke_with_retry(
            &request,
            Duration::from_secs(20),
            crate::RetryPolicy::RetrySafe,
        )
        .await
}

fn read_participants_request(
    is_bot: bool,
    peer: types::InputPeer,
    message_id: i32,
) -> Result<functions::MessagesGetMessageReadParticipants, ClientError> {
    if is_bot
        || message_id <= 0
        || !matches!(
            peer,
            types::InputPeer::InputPeerChat(_)
                | types::InputPeer::InputPeerChannel(_)
                | types::InputPeer::InputPeerChannelFromMessage(_)
        )
    {
        return Err(ClientError::InvalidArgument(
            "group read receipts require a user session, group peer, and positive message ID",
        ));
    }
    Ok(functions::MessagesGetMessageReadParticipants {
        peer: Box::new(peer),
        msg_id: message_id,
    })
}

/// Get the exact read time of an outgoing private message, in Unix seconds.
/// This requires a user session and does not mark the message as read.
/// Telegram's privacy, unread, and expiry errors are returned unchanged.
pub async fn get_outbox_read_date(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
) -> Result<i32, ClientError> {
    let request = outbox_read_date_request(client.stored().is_bot, peer, message_id)?;
    let types::OutboxReadDate::OutboxReadDate(receipt) = client
        .invoke_with_retry(
            &request,
            Duration::from_secs(20),
            crate::RetryPolicy::RetrySafe,
        )
        .await?;
    Ok(receipt.date)
}

fn outbox_read_date_request(
    is_bot: bool,
    peer: types::InputPeer,
    message_id: i32,
) -> Result<functions::MessagesGetOutboxReadDate, ClientError> {
    if is_bot
        || message_id <= 0
        || !matches!(
            peer,
            types::InputPeer::InputPeerUser(_) | types::InputPeer::InputPeerUserFromMessage(_)
        )
    {
        return Err(ClientError::InvalidArgument(
            "private read dates require a user session, recipient user peer, and positive message ID",
        ));
    }
    Ok(functions::MessagesGetOutboxReadDate {
        peer: Box::new(peer),
        msg_id: message_id,
    })
}

/// Increment view counters on channel posts without marking history read.
pub async fn view_messages(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_ids: Vec<i32>,
) -> Result<(), ClientError> {
    view_messages_read(client, peer, message_ids, false).await
}

/// Increment view counters. If `force_read` is true and a maximum requested
/// message ID exists, this then marks history read through that highest ID as
/// a second explicit read; it does not change the increment flag. If the
/// read step fails after views were recorded, the error is
/// `MessageViewsReadFailed`: retry the read directly rather than repeating the
/// view increment indiscriminately.
pub async fn view_messages_read(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_ids: Vec<i32>,
    force_read: bool,
) -> Result<(), ClientError> {
    let max_id = if force_read {
        message_ids.iter().copied().max()
    } else {
        None
    };
    let views = client
        .invoke::<_, types::MessagesMessageViews>(
            &functions::MessagesGetMessagesViews {
                peer: Box::new(peer.clone()),
                id: message_ids,
                increment: true,
            },
            Duration::from_secs(20),
        )
        .await;
    let read = max_id.map(|id| mark_read(client, peer, id));
    finish_message_views(views, read).await
}

async fn finish_message_views(
    views: Result<types::MessagesMessageViews, ClientError>,
    read: Option<impl Future<Output = Result<bool, ClientError>>>,
) -> Result<(), ClientError> {
    views?;
    if let Some(read) = read {
        read.await
            .and_then(|applied| {
                if applied {
                    Ok(())
                } else {
                    Err(ClientError::UnexpectedResponse)
                }
            })
            .map_err(|source| ClientError::MessageViewsReadFailed {
                source: Box::new(source),
            })?;
    }
    Ok(())
}

pub async fn answer_callback_query(
    client: Arc<Client>,
    query_id: i64,
    message: Option<String>,
    url: Option<String>,
    alert: bool,
    cache_time: i32,
) -> Result<bool, ClientError> {
    client
        .invoke::<_, bool>(
            &functions::MessagesSetBotCallbackAnswer {
                alert,
                query_id,
                message,
                url,
                cache_time,
            },
            Duration::from_secs(15),
        )
        .await
}

pub async fn send_reaction(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    emoticons: Vec<String>,
    big: bool,
) -> Result<(), ClientError> {
    let reaction = if emoticons.is_empty() {
        None
    } else {
        Some(
            emoticons
                .into_iter()
                .map(|emoticon| {
                    types::Reaction::ReactionEmoji(types::ctor::ReactionEmoji { emoticon })
                })
                .collect(),
        )
    };
    let _: types::Updates = client
        .invoke(
            &functions::MessagesSendReaction {
                big,
                add_to_recent: false,
                peer: Box::new(peer),
                msg_id: message_id,
                reaction,
            },
            Duration::from_secs(15),
        )
        .await?;
    Ok(())
}

pub async fn send_chat_action(
    client: Arc<Client>,
    peer: types::InputPeer,
    action: types::SendMessageAction,
    top_message_id: Option<i32>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::MessagesSetTyping {
                peer: Box::new(peer),
                top_msg_id: top_message_id,
                action: Box::new(action),
            },
            Duration::from_secs(10),
        )
        .await
}

pub struct PollOptions {
    pub anonymous: bool,
    pub multiple_choice: bool,
    pub quiz: bool,
    pub close_period: Option<i32>,
    pub close_date: Option<i32>,
    pub correct_answers: Option<Vec<i32>>,
}

impl Default for PollOptions {
    fn default() -> Self {
        Self {
            anonymous: true,
            multiple_choice: false,
            quiz: false,
            close_period: None,
            close_date: None,
            correct_answers: None,
        }
    }
}

pub async fn send_poll(
    client: Arc<Client>,
    peer: types::InputPeer,
    question: String,
    answers: Vec<String>,
    options: PollOptions,
) -> Result<Option<i32>, ClientError> {
    let media = poll_media(question, answers, options, false);
    send_input_media(client, peer, media, String::new(), None).await
}

/// Send a poll that accepts additional answer options after publication.
/// Telegram controls who may create and modify the poll.
pub async fn send_open_poll(
    client: Arc<Client>,
    peer: types::InputPeer,
    question: String,
    answers: Vec<String>,
    options: PollOptions,
) -> Result<Option<i32>, ClientError> {
    let media = poll_media(question, answers, options, true);
    send_input_media(client, peer, media, String::new(), None).await
}

/// Poll-specific options for [`send_poll_with_options`].
#[derive(Default)]
pub struct AdvancedPollOptions {
    /// Anonymity, quiz settings, and closing time.
    pub poll: PollOptions,
    /// Allow participants to add answers after the poll is sent.
    pub open_answers: bool,
    /// Send the poll closed to voting.
    pub closed: bool,
    /// Disable changing a vote after it is cast.
    pub revoting_disabled: bool,
    /// Shuffle answers for voters.
    pub shuffle_answers: bool,
    /// Show results only after the poll closes.
    pub hide_results_until_close: bool,
    /// Prepared media displayed alongside the poll.
    pub attached_media: Option<types::InputMedia>,
    /// Quiz explanation with its explicit entities.
    pub solution: Option<types::TextWithEntities>,
    /// Prepared media displayed with the quiz explanation.
    pub solution_media: Option<types::InputMedia>,
}

/// Send a poll with styled questions and answers, optional prepared media,
/// and voting controls. The description and its formatting are separate
/// from the poll question. Telegram validates the poll settings and media.
pub async fn send_poll_with_options(
    client: Arc<Client>,
    peer: types::InputPeer,
    question: types::TextWithEntities,
    answers: Vec<types::ctor::InputPollAnswer>,
    options: AdvancedPollOptions,
    description: impl Into<String>,
    delivery: SendMediaOptions,
) -> Result<Option<i32>, ClientError> {
    let media = advanced_poll_media(question, answers, options);
    send_input_media_with_options(client, peer, media, description, delivery).await
}

fn poll_media(
    question: String,
    answers: Vec<String>,
    options: PollOptions,
    open_answers: bool,
) -> types::InputMedia {
    let plain = |text| {
        types::ctor::TextWithEntities {
            text,
            entities: Vec::new(),
        }
        .into()
    };
    advanced_poll_media(
        plain(question),
        answers
            .into_iter()
            .map(|answer| types::ctor::InputPollAnswer {
                text: Box::new(plain(answer)),
                media: None,
            })
            .collect(),
        AdvancedPollOptions {
            poll: options,
            open_answers,
            ..Default::default()
        },
    )
}

fn advanced_poll_media(
    question: types::TextWithEntities,
    answers: Vec<types::ctor::InputPollAnswer>,
    options: AdvancedPollOptions,
) -> types::InputMedia {
    let (solution, solution_entities) = match options.solution {
        Some(types::TextWithEntities::TextWithEntities(value)) => {
            (Some(value.text), Some(value.entities))
        }
        None => (None, None),
    };
    types::ctor::InputMediaPoll {
        poll: Box::new(
            types::ctor::Poll {
                id: rand::random(),
                closed: options.closed,
                public_voters: !options.poll.anonymous,
                multiple_choice: options.poll.multiple_choice,
                quiz: options.poll.quiz,
                open_answers: options.open_answers,
                revoting_disabled: options.revoting_disabled,
                shuffle_answers: options.shuffle_answers,
                hide_results_until_close: options.hide_results_until_close,
                creator: false,
                subscribers_only: false,
                question: Box::new(question),
                answers: answers.into_iter().map(Into::into).collect(),
                close_period: options.poll.close_period,
                close_date: options.poll.close_date,
                countries_iso2: None,
                hash: 0,
            }
            .into(),
        ),
        correct_answers: options.poll.correct_answers,
        attached_media: options.attached_media.map(Box::new),
        solution,
        solution_entities,
        solution_media: options.solution_media.map(Box::new),
    }
    .into()
}

/// Add an answer to an open-answer poll from a user session.
/// The answer may include styled text and prepared media. Returns Telegram's
/// raw updates, which can include a service message or a poll edit.
pub async fn add_poll_option(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    answer: types::ctor::InputPollAnswer,
) -> Result<types::Updates, ClientError> {
    let request = add_poll_option_request(client.stored().is_bot, peer, message_id, answer)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

/// Remove an answer from an open-answer poll from a user session.
/// Pass the raw `option` bytes from Telegram's `PollAnswer`, not its text
/// or index. Telegram enforces who may delete the answer and when.
pub async fn delete_poll_option(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    option: Vec<u8>,
) -> Result<types::Updates, ClientError> {
    let request = delete_poll_option_request(client.stored().is_bot, peer, message_id, option)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

fn validate_poll_option_target(
    is_bot: bool,
    peer: &types::InputPeer,
    message_id: i32,
) -> Result<(), ClientError> {
    if is_bot || message_id <= 0 || matches!(peer, types::InputPeer::InputPeerEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "poll option edits require a user session, concrete peer, and positive message ID",
        ));
    }
    Ok(())
}

fn add_poll_option_request(
    is_bot: bool,
    peer: types::InputPeer,
    message_id: i32,
    answer: types::ctor::InputPollAnswer,
) -> Result<functions::MessagesAddPollAnswer, ClientError> {
    validate_poll_option_target(is_bot, &peer, message_id)?;
    Ok(functions::MessagesAddPollAnswer {
        peer: Box::new(peer),
        msg_id: message_id,
        answer: Box::new(answer.into()),
    })
}

fn delete_poll_option_request(
    is_bot: bool,
    peer: types::InputPeer,
    message_id: i32,
    option: Vec<u8>,
) -> Result<functions::MessagesDeletePollAnswer, ClientError> {
    validate_poll_option_target(is_bot, &peer, message_id)?;
    if option.is_empty() {
        return Err(ClientError::InvalidArgument(
            "poll option ID must not be empty",
        ));
    }
    Ok(functions::MessagesDeletePollAnswer {
        peer: Box::new(peer),
        msg_id: message_id,
        option: crate::tl::primitives::TlBytes(option),
    })
}

/// Fetch Telegram's animated message effects and their associated documents.
/// Requires a user session. Pass 0 for an unconditional fetch, or reuse the
/// returned hash to check for changes. A `NotModified` result means the
/// caller should retain its cached catalog, not replace it with an empty list.
pub async fn get_available_effects(
    client: Arc<Client>,
    hash: i32,
) -> Result<types::MessagesAvailableEffects, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "listing message effects requires a user session",
        ));
    }
    client
        .invoke_with_retry(
            &functions::MessagesGetAvailableEffects { hash },
            Duration::from_secs(20),
            crate::RetryPolicy::RetrySafe,
        )
        .await
}

pub async fn send_reactions(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    reactions: Vec<types::Reaction>,
    big: bool,
) -> Result<(), ClientError> {
    send_reactions_recent(client, peer, message_id, reactions, big, false).await
}

/// `send_reactions` with control over the recent-reactions list — pyroblack
/// parity: engagement reactions pass `add_to_recent` so the emoji lands in
/// the account's recents, the way a human tap does.
pub async fn send_reactions_recent(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    reactions: Vec<types::Reaction>,
    big: bool,
    add_to_recent: bool,
) -> Result<(), ClientError> {
    let reaction = (!reactions.is_empty()).then_some(reactions);
    let _: types::Updates = client
        .invoke(
            &functions::MessagesSendReaction {
                big,
                add_to_recent,
                peer: Box::new(peer),
                msg_id: message_id,
                reaction,
            },
            Duration::from_secs(15),
        )
        .await?;
    Ok(())
}

pub fn custom_emoji_reaction(document_id: i64) -> types::Reaction {
    types::Reaction::ReactionCustomEmoji(types::ctor::ReactionCustomEmoji { document_id })
}

pub async fn get_poll_results(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    poll_hash: i64,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::MessagesGetPollResults {
                peer: Box::new(peer),
                msg_id: message_id,
                poll_hash,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_poll_votes(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    option: Option<Vec<u8>>,
    offset: Option<String>,
    limit: i32,
) -> Result<types::MessagesVotesList, ClientError> {
    client
        .invoke(
            &functions::MessagesGetPollVotes {
                peer: Box::new(peer),
                id: message_id,
                option: option.map(crate::tl::primitives::TlBytes),
                offset,
                limit,
            },
            Duration::from_secs(20),
        )
        .await
}

struct MessageInteractionCursor {
    position: Result<Option<String>, ()>,
    seen: HashSet<String>,
}

impl MessageInteractionCursor {
    fn new(offset: Option<String>) -> Self {
        let offset = offset.filter(|value| !value.is_empty());
        Self {
            seen: offset.iter().cloned().collect(),
            position: Ok(Some(offset.unwrap_or_default())),
        }
    }

    fn offset(&self) -> Result<Option<&str>, ClientError> {
        self.position
            .as_ref()
            .map(|value| value.as_deref())
            .map_err(|()| ClientError::UnexpectedResponse)
    }

    fn advance(&mut self, next_offset: Option<&str>) {
        self.position = match next_offset.filter(|value| !value.is_empty()) {
            None => Ok(None),
            Some(value) if self.seen.insert(value.to_owned()) => Ok(Some(value.to_owned())),
            Some(_) => Err(()),
        };
    }
}

fn validate_message_interaction_page(
    is_bot: bool,
    peer: &types::InputPeer,
    id: i32,
    page_size: i32,
) -> Result<(), ClientError> {
    if is_bot
        || matches!(peer, types::InputPeer::InputPeerEmpty(_))
        || id <= 0
        || !(1..=100).contains(&page_size)
    {
        return Err(ClientError::InvalidArgument(
            "message interaction pages require a user session, concrete peer, positive message ID, and page size in 1..=100",
        ));
    }
    Ok(())
}

/// Browse the peers that reacted to a message, where Telegram exposes them.
pub struct MessageReactionsPager {
    client: Arc<Client>,
    request: functions::MessagesGetMessageReactionsList,
    cursor: MessageInteractionCursor,
}

impl MessageReactionsPager {
    /// Create a pager without fetching. Pass `None` for all reaction types or
    /// for the initial offset. Resume only with an offset from the same
    /// account, chat, message, and reaction filter. Page size is `1..=100`.
    pub fn new(
        client: Arc<Client>,
        peer: types::InputPeer,
        id: i32,
        reaction: Option<types::Reaction>,
        offset: Option<String>,
        page_size: i32,
    ) -> Result<Self, ClientError> {
        validate_message_interaction_page(client.stored().is_bot, &peer, id, page_size)?;
        Ok(Self {
            client,
            request: functions::MessagesGetMessageReactionsList {
                peer: Box::new(peer),
                id,
                reaction: reaction.map(Box::new),
                offset: None,
                limit: page_size,
            },
            cursor: MessageInteractionCursor::new(offset),
        })
    }

    /// Fetch a raw page without marking reactions read. Repeated continuation
    /// tokens are reported as an error on the next call.
    pub async fn next_page(
        &mut self,
    ) -> Result<Option<types::MessagesMessageReactionsList>, ClientError> {
        let Some(offset) = self.cursor.offset()? else {
            return Ok(None);
        };
        self.request.offset = (!offset.is_empty()).then(|| offset.to_owned());
        let response = self
            .client
            .invoke_with_retry(
                &self.request,
                Duration::from_secs(20),
                crate::RetryPolicy::RetrySafe,
            )
            .await?;
        let types::MessagesMessageReactionsList::MessagesMessageReactionsList(page) = &response;
        self.client.cache_users(&page.users);
        self.client.cache_chats(&page.chats);
        self.cursor.advance(page.next_offset.as_deref());
        Ok(Some(response))
    }
}

/// Browse votes from a non-anonymous poll, where Telegram exposes them.
pub struct PollVotesPager {
    client: Arc<Client>,
    request: functions::MessagesGetPollVotes,
    cursor: MessageInteractionCursor,
}

impl PollVotesPager {
    /// Create a pager without fetching. Pass `None` for all options, or pass
    /// the exact answer bytes from Telegram. Resume only with an offset from
    /// the same account, chat, poll message, and filter. Page size is `1..=100`.
    pub fn new(
        client: Arc<Client>,
        peer: types::InputPeer,
        id: i32,
        option: Option<Vec<u8>>,
        offset: Option<String>,
        page_size: i32,
    ) -> Result<Self, ClientError> {
        validate_message_interaction_page(client.stored().is_bot, &peer, id, page_size)?;
        Ok(Self {
            client,
            request: functions::MessagesGetPollVotes {
                peer: Box::new(peer),
                id,
                option: option.map(crate::tl::primitives::TlBytes),
                offset: None,
                limit: page_size,
            },
            cursor: MessageInteractionCursor::new(offset),
        })
    }

    /// Fetch a raw page without changing votes or read state. Repeated
    /// continuation tokens are reported as an error on the next call.
    pub async fn next_page(&mut self) -> Result<Option<types::MessagesVotesList>, ClientError> {
        let Some(offset) = self.cursor.offset()? else {
            return Ok(None);
        };
        self.request.offset = (!offset.is_empty()).then(|| offset.to_owned());
        let response = self
            .client
            .invoke_with_retry(
                &self.request,
                Duration::from_secs(20),
                crate::RetryPolicy::RetrySafe,
            )
            .await?;
        let types::MessagesVotesList::MessagesVotesList(page) = &response;
        self.client.cache_users(&page.users);
        self.client.cache_chats(&page.chats);
        self.cursor.advance(page.next_offset.as_deref());
        Ok(Some(response))
    }
}

pub async fn translate_text(
    client: Arc<Client>,
    to_lang: impl Into<String>,
    text: Vec<types::TextWithEntities>,
    peer: Option<types::InputPeer>,
    message_ids: Option<Vec<i32>>,
    tone: Option<String>,
) -> Result<types::MessagesTranslatedText, ClientError> {
    client
        .invoke(
            &functions::MessagesTranslateText {
                peer: peer.map(Box::new),
                id: message_ids,
                text: (!text.is_empty()).then_some(text),
                to_lang: to_lang.into(),
                tone,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_fact_check(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_ids: Vec<i32>,
) -> Result<Vec<types::FactCheck>, ClientError> {
    client
        .invoke(
            &functions::MessagesGetFactCheck {
                peer: Box::new(peer),
                msg_id: message_ids,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_extended_media(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_ids: Vec<i32>,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::MessagesGetExtendedMedia {
                peer: Box::new(peer),
                id: message_ids,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn set_typing(
    client: Arc<Client>,
    peer: types::InputPeer,
    action: types::SendMessageAction,
    top_msg_id: Option<i32>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::MessagesSetTyping {
                peer: Box::new(peer),
                top_msg_id,
                action: Box::new(action),
            },
            Duration::from_secs(20),
        )
        .await
}

/// Show a temporary rich message preview in a bot's private chat.
/// Reuse the same nonzero `draft_id` to update that preview. This neither
/// posts a message nor saves a cloud draft. Call [`super::send_rich_message`]
/// separately to post the final content.
pub async fn send_rich_message_draft(
    client: Arc<Client>,
    peer: types::InputPeer,
    draft_id: i64,
    rich_message: types::InputRichMessage,
    top_msg_id: Option<i32>,
) -> Result<bool, ClientError> {
    let request = rich_draft_request(
        client.stored().is_bot,
        peer,
        draft_id,
        rich_message,
        top_msg_id,
    )?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

fn rich_draft_request(
    is_bot: bool,
    peer: types::InputPeer,
    draft_id: i64,
    rich_message: types::InputRichMessage,
    top_msg_id: Option<i32>,
) -> Result<functions::MessagesSetTyping, ClientError> {
    if !is_bot
        || !matches!(
            peer,
            types::InputPeer::InputPeerUser(_) | types::InputPeer::InputPeerUserFromMessage(_)
        )
    {
        return Err(ClientError::InvalidArgument(
            "rich message previews require a bot session and a private user peer",
        ));
    }
    if draft_id == 0 || top_msg_id.is_some_and(|id| id <= 0) {
        return Err(ClientError::InvalidArgument(
            "rich message previews require a nonzero draft ID and any topic ID must be positive",
        ));
    }
    Ok(functions::MessagesSetTyping {
        peer: Box::new(peer),
        top_msg_id,
        action: Box::new(
            types::ctor::InputSendMessageRichMessageDraftAction {
                can_stop: false,
                keep_on_stop: false,
                random_id: draft_id,
                rich_message: Box::new(rich_message),
            }
            .into(),
        ),
    })
}

pub async fn report_spam(client: Arc<Client>, peer: types::InputPeer) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::MessagesReportSpam {
                peer: Box::new(peer),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn report(
    client: Arc<Client>,
    peer: types::InputPeer,
    ids: Vec<i32>,
    option: Vec<u8>,
    message: impl Into<String>,
) -> Result<types::ReportResult, ClientError> {
    client
        .invoke(
            &functions::MessagesReport {
                peer: Box::new(peer),
                id: ids,
                option: crate::tl::primitives::TlBytes(option),
                message: message.into(),
            },
            Duration::from_secs(20),
        )
        .await
}

/// Participant whose reactions should be removed by a chat moderator.
///
/// Auragram does not resolve usernames implicitly. Use `User` for a user
/// actor, including the current account, or `Chat` for a channel actor.
#[derive(Clone, Debug, PartialEq)]
pub enum ReactionParticipant {
    User(types::InputPeer),
    Chat(types::InputPeer),
}

fn validated_reaction_participant(
    participant: ReactionParticipant,
) -> Result<types::InputPeer, ClientError> {
    match participant {
        ReactionParticipant::User(peer) => {
            let valid = match &peer {
                types::InputPeer::InputPeerSelf(_) => true,
                types::InputPeer::InputPeerUser(value) => value.user_id > 0,
                types::InputPeer::InputPeerUserFromMessage(value) => value.user_id > 0,
                _ => false,
            };
            if valid {
                Ok(peer)
            } else {
                Err(ClientError::InvalidArgument(
                    "reaction user participant requires a concrete user peer",
                ))
            }
        }
        ReactionParticipant::Chat(peer) => {
            let valid = match &peer {
                types::InputPeer::InputPeerChannel(value) => value.channel_id > 0,
                types::InputPeer::InputPeerChannelFromMessage(value) => value.channel_id > 0,
                _ => false,
            };
            if valid {
                Ok(peer)
            } else {
                Err(ClientError::InvalidArgument(
                    "reaction chat participant requires a concrete channel peer",
                ))
            }
        }
    }
}

fn validate_reaction_moderation_peer(peer: &types::InputPeer) -> Result<(), ClientError> {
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
            "reaction moderation requires a basic group, supergroup, or channel",
        ))
    }
}

fn delete_message_reaction_request(
    peer: types::InputPeer,
    message_id: i32,
    participant: ReactionParticipant,
) -> Result<functions::MessagesDeleteParticipantReaction, ClientError> {
    validate_reaction_moderation_peer(&peer)?;
    if message_id <= 0 {
        return Err(ClientError::InvalidArgument(
            "reaction moderation requires a positive message ID",
        ));
    }
    let participant = validated_reaction_participant(participant)?;
    Ok(functions::MessagesDeleteParticipantReaction {
        peer: Box::new(peer),
        msg_id: message_id,
        participant: Box::new(participant),
    })
}

/// Remove one participant's reaction from one message in a group or
/// supergroup. Users and bots can call this where Telegram grants the
/// required administrator right. The raw update envelope is returned.
pub async fn delete_message_reaction(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    participant: ReactionParticipant,
) -> Result<types::Updates, ClientError> {
    let request = delete_message_reaction_request(peer, message_id, participant)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

fn delete_all_message_reactions_request(
    peer: types::InputPeer,
    participant: ReactionParticipant,
) -> Result<functions::MessagesDeleteParticipantReactions, ClientError> {
    validate_reaction_moderation_peer(&peer)?;
    let participant = validated_reaction_participant(participant)?;
    Ok(functions::MessagesDeleteParticipantReactions {
        peer: Box::new(peer),
        participant: Box::new(participant),
    })
}

/// Remove up to 10,000 recent reactions added by one participant in a group
/// or supergroup. Users and bots can call this where Telegram grants the
/// required administrator right.
pub async fn delete_all_message_reactions(
    client: Arc<Client>,
    peer: types::InputPeer,
    participant: ReactionParticipant,
) -> Result<bool, ClientError> {
    let request = delete_all_message_reactions_request(peer, participant)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

pub async fn report_reaction(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    reaction_peer: types::InputPeer,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::MessagesReportReaction {
                peer: Box::new(peer),
                id: message_id,
                reaction_peer: Box::new(reaction_peer),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn mark_dialog_unread(
    client: Arc<Client>,
    peer: types::InputDialogPeer,
    unread: bool,
    parent_peer: Option<types::InputPeer>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::MessagesMarkDialogUnread {
                unread,
                parent_peer: parent_peer.map(Box::new),
                peer: Box::new(peer),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn read_reactions(
    client: Arc<Client>,
    peer: types::InputPeer,
    top_msg_id: Option<i32>,
    saved_peer_id: Option<types::InputPeer>,
) -> Result<types::MessagesAffectedHistory, ClientError> {
    client
        .invoke(
            &functions::MessagesReadReactions {
                peer: Box::new(peer),
                top_msg_id,
                saved_peer_id: saved_peer_id.map(Box::new),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn vote_poll(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    options: Vec<Vec<u8>>,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::MessagesSendVote {
                peer: Box::new(peer),
                msg_id: message_id,
                options: options
                    .into_iter()
                    .map(crate::tl::primitives::TlBytes)
                    .collect(),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn stop_poll(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
) -> Result<types::Updates, ClientError> {
    let messages = get_messages_for_peer(client.clone(), peer.clone(), vec![message_id]).await?;
    let poll = messages.iter().find_map(|message| match message {
        types::Message::Message(value) => match value.media.as_deref() {
            Some(types::MessageMedia::MessageMediaPoll(media)) => match media.poll.as_ref() {
                types::Poll::Poll(poll) => Some(poll.clone()),
            },
            _ => None,
        },
        _ => None,
    });
    let Some(mut poll) = poll else {
        return Err(ClientError::UnexpectedResponse);
    };
    poll.closed = true;
    let media = types::InputMedia::InputMediaPoll(types::ctor::InputMediaPoll {
        poll: Box::new(types::Poll::Poll(poll)),
        correct_answers: None,
        attached_media: None,
        solution: None,
        solution_entities: None,
        solution_media: None,
    });
    client
        .invoke(
            &functions::MessagesEditMessage {
                no_webpage: client.params().disable_web_page_preview,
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
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn transcribe_audio(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
) -> Result<types::MessagesTranscribedAudio, ClientError> {
    client
        .invoke(
            &functions::MessagesTranscribeAudio {
                peer: Box::new(peer),
                msg_id: message_id,
            },
            Duration::from_secs(30),
        )
        .await
}

pub async fn rate_transcribed_audio(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    transcription_id: i64,
    good: bool,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::MessagesRateTranscribedAudio {
                peer: Box::new(peer),
                msg_id: message_id,
                transcription_id,
                good,
            },
            Duration::from_secs(20),
        )
        .await
}

fn paid_reaction_request(
    is_bot: bool,
    peer: types::InputPeer,
    message_id: i32,
    count: i32,
    privacy: Option<types::PaidReactionPrivacy>,
) -> Result<functions::MessagesSendPaidReaction, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "paid reactions require a user session",
        ));
    }
    if message_id <= 0 {
        return Err(ClientError::InvalidArgument(
            "a paid reaction requires a positive message id",
        ));
    }
    if count <= 0 {
        return Err(ClientError::InvalidArgument(
            "a paid reaction requires a positive Stars count",
        ));
    }
    let concrete = match &peer {
        types::InputPeer::InputPeerUser(value) => value.user_id > 0,
        types::InputPeer::InputPeerUserFromMessage(value) => value.user_id > 0,
        types::InputPeer::InputPeerChat(value) => value.chat_id > 0,
        types::InputPeer::InputPeerChannel(value) => value.channel_id > 0,
        types::InputPeer::InputPeerChannelFromMessage(value) => value.channel_id > 0,
        _ => false,
    };
    if !concrete {
        return Err(ClientError::InvalidArgument(
            "a paid reaction requires a concrete chat peer",
        ));
    }
    Ok(functions::MessagesSendPaidReaction {
        peer: Box::new(peer),
        msg_id: message_id,
        count,
        random_id: rand::random(),
        private: privacy.map(Box::new),
    })
}

/// Add a paid Stars reaction to a message. Pass
/// [`types::PaidReactionPrivacy::PaidReactionPrivacyAnonymous`] to hide
/// the sender, a peer privacy to appear as a channel, or `None` for the
/// default visibility. Sending spends Stars, so the request is never
/// retried; after a timeout, check the message reactions before trying
/// again. The raw updates are preserved.
pub async fn send_paid_reaction(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
    count: i32,
    privacy: Option<types::PaidReactionPrivacy>,
) -> Result<types::Updates, ClientError> {
    let request = paid_reaction_request(client.stored().is_bot, peer, message_id, count, privacy)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

/// Optional controls for [`compose_text_with_ai`]. The default compose
/// request rewrites the text without translation or tone styling.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AiComposeControls {
    /// Rewrite as a proofread correction instead of stylistic composition.
    pub proofread: bool,
    /// Insert fitting emoji into the result.
    pub emojify: bool,
    /// Target language code for translation-aware composition.
    pub translate_to_lang: Option<String>,
    /// Named tone from Telegram's tone catalog, such as a friendly or
    /// formal rewrite style.
    pub tone: Option<String>,
}

fn ai_compose_request(
    is_bot: bool,
    text: types::TextWithEntities,
    controls: AiComposeControls,
) -> Result<functions::MessagesComposeMessageWithAI, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "AI text composition requires a user session",
        ));
    }
    if controls.proofread
        && (controls.emojify || controls.tone.is_some() || controls.translate_to_lang.is_some())
    {
        return Err(ClientError::InvalidArgument(
            "proofreading cannot be combined with translation, tones, or emojify",
        ));
    }
    Ok(functions::MessagesComposeMessageWithAI {
        proofread: controls.proofread,
        emojify: controls.emojify,
        text: Box::new(text),
        translate_to_lang: controls.translate_to_lang,
        tone: controls
            .tone
            .map(|tone| Box::new(types::ctor::InputAiComposeToneDefault { tone }.into())),
    })
}

/// Compose or rewrite text with Telegram's AI writing assistant,
/// preserving styled entities. The service enforces Premium eligibility
/// and rate limits; composition never modifies messages. Requires a user
/// session.
pub async fn compose_text_with_ai(
    client: Arc<Client>,
    text: types::TextWithEntities,
    controls: AiComposeControls,
) -> Result<types::MessagesComposedMessageWithAI, ClientError> {
    let request = ai_compose_request(client.stored().is_bot, text, controls)?;
    client.invoke(&request, Duration::from_secs(30)).await
}

/// Proofread text with Telegram's AI writing assistant. This is
/// [`compose_text_with_ai`] with proofreading enabled and no other
/// composition controls. Requires a user session.
pub async fn fix_text_with_ai(
    client: Arc<Client>,
    text: types::TextWithEntities,
) -> Result<types::MessagesComposedMessageWithAI, ClientError> {
    compose_text_with_ai(
        client,
        text,
        AiComposeControls {
            proofread: true,
            ..AiComposeControls::default()
        },
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mtproto::SessionError;
    use crate::tl::{TlRead, TlWrite};
    use std::future::ready;

    #[test]
    fn ai_compose_request_validates_scope_and_combinations() {
        use crate::tl::{TlRead, TlWrite};
        let text: types::TextWithEntities = types::ctor::TextWithEntities {
            text: "hello".into(),
            entities: vec![],
        }
        .into();
        assert!(ai_compose_request(true, text.clone(), Default::default()).is_err());
        let conflicting = AiComposeControls {
            proofread: true,
            emojify: true,
            ..Default::default()
        };
        assert!(ai_compose_request(false, text.clone(), conflicting).is_err());
        let controls = AiComposeControls {
            tone: Some("friendly".into()),
            translate_to_lang: Some("en".into()),
            ..Default::default()
        };
        let request = ai_compose_request(false, text, controls).unwrap();
        assert!(request.tone.is_some());
        assert_eq!(request.translate_to_lang.as_deref(), Some("en"));
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesComposeMessageWithAI::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert!(!decoded.proofread);
    }

    #[test]
    fn paid_reaction_validates_spending_inputs() {
        let peer: types::InputPeer = types::ctor::InputPeerChannel {
            channel_id: 9_000_000_050,
            access_hash: 5,
        }
        .into();
        let request = paid_reaction_request(false, peer.clone(), 42, 10, None).unwrap();
        assert_eq!(request.count, 10);
        assert_ne!(request.random_id, 0);
        assert!(request.private.is_none());
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesSendPaidReaction::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.count, 10);

        let anonymous = paid_reaction_request(
            false,
            peer.clone(),
            42,
            10,
            Some(types::ctor::PaidReactionPrivacyAnonymous {}.into()),
        )
        .unwrap();
        assert!(anonymous.private.is_some());

        assert!(paid_reaction_request(true, peer.clone(), 42, 10, None).is_err());
        assert!(paid_reaction_request(false, peer.clone(), 0, 10, None).is_err());
        assert!(paid_reaction_request(false, peer.clone(), 42, 0, None).is_err());
        assert!(paid_reaction_request(false, peer, 42, -5, None).is_err());
    }

    #[test]
    fn reaction_moderation_preserves_actor_kind_and_wire_targets() {
        use types::ctor;
        let peer: types::InputPeer = ctor::InputPeerChat { chat_id: 81 }.into();
        let user: types::InputPeer = ctor::InputPeerUser {
            user_id: 4_000_000_001,
            access_hash: -4,
        }
        .into();
        let bytes = delete_message_reaction_request(
            peer.clone(),
            77,
            ReactionParticipant::User(user.clone()),
        )
        .unwrap()
        .write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesDeleteParticipantReaction::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.peer, peer);
        assert_eq!(decoded.msg_id, 77);
        assert_eq!(*decoded.participant, user);

        let channel_actor: types::InputPeer = ctor::InputPeerChannelFromMessage {
            peer: Box::new(ctor::InputPeerChat { chat_id: 11 }.into()),
            msg_id: 51,
            channel_id: 9_000_000_001,
        }
        .into();
        let bytes = delete_all_message_reactions_request(
            peer.clone(),
            ReactionParticipant::Chat(channel_actor.clone()),
        )
        .unwrap()
        .write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesDeleteParticipantReactions::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.peer, peer.clone());
        assert_eq!(*decoded.participant, channel_actor.clone());

        assert!(delete_message_reaction_request(
            peer.clone(),
            0,
            ReactionParticipant::User(user.clone())
        )
        .is_err());
        assert!(delete_all_message_reactions_request(
            peer,
            ReactionParticipant::User(channel_actor)
        )
        .is_err());
        let empty: types::InputPeer = ctor::InputPeerEmpty {}.into();
        assert!(
            delete_all_message_reactions_request(empty, ReactionParticipant::User(user)).is_err()
        );
    }

    #[test]
    fn message_interaction_cursor_preserves_opaque_tokens_and_rejects_cycles() {
        let mut cursor = MessageInteractionCursor::new(Some(" resume:+/ ".into()));
        assert_eq!(cursor.offset().unwrap(), Some(" resume:+/ "));
        cursor.advance(Some("next"));
        assert_eq!(cursor.offset().unwrap(), Some("next"));
        cursor.advance(Some(" resume:+/ "));
        assert!(matches!(
            cursor.offset(),
            Err(ClientError::UnexpectedResponse)
        ));
        for end in [None, Some("")] {
            let mut cursor = MessageInteractionCursor::new(None);
            assert_eq!(cursor.offset().unwrap(), Some(""));
            cursor.advance(end);
            assert_eq!(cursor.offset().unwrap(), None);
        }
    }

    #[test]
    fn message_interaction_pages_validate_session_target_and_size() {
        let peer = types::ctor::InputPeerChat { chat_id: 51 }.into();
        let empty = types::ctor::InputPeerEmpty {}.into();
        assert!(validate_message_interaction_page(false, &peer, 1, 1).is_ok());
        assert!(validate_message_interaction_page(false, &peer, 1, 100).is_ok());
        assert!(validate_message_interaction_page(true, &peer, 1, 1).is_err());
        assert!(validate_message_interaction_page(false, &empty, 1, 1).is_err());
        assert!(validate_message_interaction_page(false, &peer, 0, 1).is_err());
        assert!(validate_message_interaction_page(false, &peer, 1, 0).is_err());
        assert!(validate_message_interaction_page(false, &peer, 1, 101).is_err());
    }

    #[test]
    fn rich_preview_preserves_the_draft_id_and_topic_without_posting() {
        use types::ctor;
        let peer: types::InputPeer = ctor::InputPeerUser {
            user_id: 81,
            access_hash: 9,
        }
        .into();
        let rich: types::InputRichMessage = ctor::InputRichMessageMarkdown {
            rtl: false,
            noautolink: true,
            markdown: "**partial**".into(),
            files: None,
        }
        .into();
        let request =
            rich_draft_request(true, peer.clone(), -9_000_000_001, rich.clone(), Some(5)).unwrap();
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesSetTyping::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.peer, peer);
        assert_eq!(decoded.top_msg_id, Some(5));
        let types::SendMessageAction::InputSendMessageRichMessageDraftAction(action) =
            *decoded.action
        else {
            panic!("expected rich draft action")
        };
        assert_eq!(action.random_id, -9_000_000_001);
        assert_eq!(*action.rich_message, rich);
        assert!(!action.can_stop && !action.keep_on_stop);
        assert!(rich_draft_request(true, peer.clone(), 0, rich.clone(), None).is_err());
        assert!(rich_draft_request(true, peer.clone(), 1, rich.clone(), Some(0)).is_err());
        assert!(rich_draft_request(false, peer, 1, rich.clone(), None).is_err());
        assert!(
            rich_draft_request(
                true,
                ctor::InputPeerChat { chat_id: 81 }.into(),
                1,
                rich,
                None
            )
            .is_err()
        );
    }

    #[test]
    fn advanced_poll_wire_preserves_styled_content_and_paired_solution_fields() {
        use types::ctor;
        let question: types::TextWithEntities = ctor::TextWithEntities {
            text: "Where?".into(),
            entities: vec![
                ctor::MessageEntityBold {
                    offset: 0,
                    length: 6,
                }
                .into(),
            ],
        }
        .into();
        let attachment: types::InputMedia = ctor::InputMediaContact {
            phone_number: "+15550100000".into(),
            first_name: "Example".into(),
            last_name: String::new(),
            vcard: String::new(),
        }
        .into();
        let answer = ctor::InputPollAnswer {
            text: Box::new(question.clone()),
            media: Some(Box::new(attachment.clone())),
        };
        let media = advanced_poll_media(
            question.clone(),
            vec![answer.clone()],
            AdvancedPollOptions {
                poll: PollOptions {
                    quiz: true,
                    correct_answers: Some(vec![0]),
                    ..Default::default()
                },
                shuffle_answers: true,
                revoting_disabled: true,
                hide_results_until_close: true,
                attached_media: Some(attachment.clone()),
                solution_media: Some(attachment.clone()),
                solution: Some(
                    ctor::TextWithEntities {
                        text: "Explanation".into(),
                        entities: vec![],
                    }
                    .into(),
                ),
                ..Default::default()
            },
        );
        let bytes = media.write_vec();
        let mut body = bytes.as_slice();
        let types::InputMedia::InputMediaPoll(decoded) =
            types::InputMedia::read_body(&mut body).unwrap()
        else {
            panic!("expected poll media")
        };
        assert!(body.is_empty());
        assert_eq!(decoded.solution.as_deref(), Some("Explanation"));
        assert_eq!(decoded.solution_entities, Some(vec![]));
        assert_eq!(decoded.solution_media.as_deref(), Some(&attachment));
        assert_eq!(decoded.attached_media.as_deref(), Some(&attachment));
        assert_eq!(decoded.correct_answers, Some(vec![0]));
        let types::Poll::Poll(poll) = *decoded.poll;
        assert!(
            poll.quiz
                && poll.shuffle_answers
                && poll.revoting_disabled
                && poll.hide_results_until_close
        );
        assert_eq!(*poll.question, question);
        assert_eq!(
            poll.answers,
            vec![types::PollAnswer::InputPollAnswer(answer)]
        );
    }

    #[test]
    fn poll_media_preserves_the_open_answers_choice() {
        for open in [false, true] {
            let media = poll_media(
                "Where?".into(),
                vec!["Here".into()],
                PollOptions::default(),
                open,
            );
            let bytes = media.write_vec();
            let mut body = bytes.as_slice();
            let types::InputMedia::InputMediaPoll(media) =
                types::InputMedia::read_body(&mut body).unwrap()
            else {
                panic!("expected poll media")
            };
            assert!(body.is_empty());
            assert_eq!(media.solution, None);
            assert_eq!(media.solution_entities, None);
            let types::Poll::Poll(poll) = *media.poll;
            assert_eq!(poll.open_answers, open);
            assert_eq!(poll.answers.len(), 1);
            assert!(!poll.public_voters);
        }
    }

    #[test]
    fn poll_option_requests_preserve_typed_answers_and_opaque_ids() {
        use types::ctor;
        let peer: types::InputPeer = ctor::InputPeerChat { chat_id: 72 }.into();
        let answer = ctor::InputPollAnswer {
            text: Box::new(
                ctor::TextWithEntities {
                    text: "Here".into(),
                    entities: vec![
                        ctor::MessageEntityBold {
                            offset: 0,
                            length: 4,
                        }
                        .into(),
                    ],
                }
                .into(),
            ),
            media: None,
        };
        let request = add_poll_option_request(false, peer.clone(), 51, answer.clone()).unwrap();
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesAddPollAnswer::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.peer, peer);
        assert_eq!(decoded.msg_id, 51);
        assert_eq!(
            *decoded.answer,
            types::PollAnswer::InputPollAnswer(answer.clone())
        );
        let option = vec![0xff, 0, b'0'];
        let request = delete_poll_option_request(false, peer.clone(), 51, option.clone()).unwrap();
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesDeletePollAnswer::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.peer, peer);
        assert_eq!(decoded.msg_id, 51);
        assert_eq!(decoded.option.0, option);
        assert!(add_poll_option_request(true, peer.clone(), 51, answer.clone()).is_err());
        assert!(add_poll_option_request(false, peer.clone(), 0, answer).is_err());
        assert!(delete_poll_option_request(false, peer, 51, vec![]).is_err());
        assert!(
            delete_poll_option_request(false, ctor::InputPeerEmpty {}.into(), 51, option).is_err()
        );
    }

    #[test]
    fn read_receipt_requests_keep_message_ids_and_peer_context() {
        use types::ctor;
        let group: types::InputPeer = ctor::InputPeerChat { chat_id: 72 }.into();
        let recipient: types::InputPeer = ctor::InputPeerUserFromMessage {
            peer: Box::new(group.clone()),
            msg_id: 9,
            user_id: 5_000_000_000,
        }
        .into();
        let request = read_participants_request(false, group.clone(), 51).unwrap();
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesGetMessageReadParticipants::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.peer, group);
        assert_eq!(decoded.msg_id, 51);
        let request = outbox_read_date_request(false, recipient.clone(), 17).unwrap();
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesGetOutboxReadDate::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.peer, recipient);
        assert_eq!(decoded.msg_id, 17);
        assert!(read_participants_request(false, recipient.clone(), 51).is_err());
        assert!(outbox_read_date_request(false, group.clone(), 17).is_err());
        assert!(read_participants_request(true, group.clone(), 51).is_err());
        assert!(outbox_read_date_request(true, recipient.clone(), 17).is_err());
        assert!(read_participants_request(false, group, 0).is_err());
        assert!(outbox_read_date_request(false, recipient, -1).is_err());
        assert!(outbox_read_date_request(false, ctor::InputPeerSelf {}.into(), 17).is_err());
    }

    fn message_views_fixture() -> types::MessagesMessageViews {
        let fixture: types::MessagesMessageViews = types::ctor::MessagesMessageViews {
            views: vec![],
            chats: vec![],
            users: vec![],
        }
        .into();
        let bytes = fixture.write_vec();
        let mut cursor = bytes.as_slice();
        types::MessagesMessageViews::read_body(&mut cursor).expect("message views fixture")
    }

    #[tokio::test]
    async fn finish_message_views_accepts_successful_read() {
        finish_message_views(Ok(message_views_fixture()), Some(ready(Ok(true))))
            .await
            .expect("successful read");
    }

    #[tokio::test]
    async fn finish_message_views_wraps_false_read() {
        let error = finish_message_views(Ok(message_views_fixture()), Some(ready(Ok(false))))
            .await
            .expect_err("false read must be partial failure");
        let ClientError::MessageViewsReadFailed { source } = error else {
            panic!("false read must produce MessageViewsReadFailed");
        };
        assert!(matches!(*source, ClientError::UnexpectedResponse));
    }

    #[tokio::test]
    async fn finish_message_views_preserves_read_rpc_cause() {
        let read = ready(Err(ClientError::Session(SessionError::Rpc {
            code: 400,
            message: "PEER_ID_INVALID".into(),
        })));
        let error = finish_message_views(Ok(message_views_fixture()), Some(read))
            .await
            .expect_err("RPC read failure must be partial failure");
        assert_eq!(error.rpc_error(), Some((400, "PEER_ID_INVALID")));
        let ClientError::MessageViewsReadFailed { source } = error else {
            panic!("RPC read failure must produce MessageViewsReadFailed");
        };
        assert!(matches!(
            *source,
            ClientError::Session(SessionError::Rpc { code: 400, .. })
        ));
    }

    #[tokio::test]
    async fn finish_message_views_error_does_not_poll_read() {
        let read = Some(async {
            if std::hint::black_box(true) {
                panic!("read future must not be polled after view failure");
            }
            Ok::<bool, ClientError>(true)
        });
        let error = finish_message_views(Err(ClientError::UpdateGap("views failed")), read)
            .await
            .expect_err("view failure must return directly");
        assert!(matches!(error, ClientError::UpdateGap("views failed")));
    }
}
