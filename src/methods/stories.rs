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
use crate::methods::messages::{
    SendMediaOptions, TextFormat, TextReply, media_request, parse_and_resolve, sent_message_id,
};
use crate::tl::generated::{functions, types};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

pub async fn send_story(
    client: Arc<Client>,
    peer: types::InputPeer,
    media: types::InputMedia,
    caption: Option<String>,
    entities: Option<Vec<types::MessageEntity>>,
    privacy_rules: Vec<types::InputPrivacyRule>,
    pinned: bool,
    period: Option<i32>,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::StoriesSendStory {
                pinned,
                noforwards: false,
                fwd_modified: false,
                peer: Box::new(peer),
                media: Box::new(media),
                media_areas: None,
                caption,
                entities,
                privacy_rules,
                random_id: rand::random(),
                period,
                fwd_from_id: None,
                fwd_from_story: None,
                albums: None,
                music: None,
            },
            Duration::from_secs(30),
        )
        .await
}

/// Caption, presentation and lifetime options for [`send_story_with_options`].
#[derive(Clone, Debug, Default)]
pub struct SendStoryOptions {
    pub caption: Option<String>,
    /// Parse the caption and resolve numeric mentions. Mutually exclusive with `entities`.
    pub format: Option<TextFormat>,
    /// Supply caption entities directly instead of parsing the caption.
    pub entities: Option<Vec<types::MessageEntity>>,
    /// Add the story to the profile when it expires.
    pub pinned: bool,
    /// Ask Telegram to disable forwarding and saving of the story.
    pub protect_content: bool,
    /// Story lifetime in seconds, or `None` for Telegram's default.
    pub period: Option<i32>,
    pub media_areas: Option<Vec<types::MediaArea>>,
    /// Existing story album IDs to which the new story should be added.
    pub albums: Option<Vec<i32>>,
    /// Existing Telegram document for the background audio track.
    pub music: Option<types::InputDocument>,
}

/// Post a new story from a user session using already prepared media.
/// Pass privacy rules explicitly; this helper never selects a public rule
/// for you. Telegram checks posting permissions and supported options.
pub async fn send_story_with_options(
    client: Arc<Client>,
    peer: types::InputPeer,
    media: types::InputMedia,
    privacy_rules: Vec<types::InputPrivacyRule>,
    options: SendStoryOptions,
) -> Result<types::Updates, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "story posting requires a user session",
        ));
    }
    let format = options.format;
    let mut request = send_story_request(peer, media, privacy_rules, options)?;
    if let (Some(format), Some(caption)) = (format, request.caption.as_deref()) {
        let parsed = parse_and_resolve(&client, caption, format).await?;
        request.caption = Some(parsed.text);
        request.entities = Some(parsed.entities);
    }
    client.invoke(&request, Duration::from_secs(30)).await
}

fn send_story_request(
    peer: types::InputPeer,
    media: types::InputMedia,
    privacy_rules: Vec<types::InputPrivacyRule>,
    options: SendStoryOptions,
) -> Result<functions::StoriesSendStory, ClientError> {
    if matches!(peer, types::InputPeer::InputPeerEmpty(_))
        || matches!(media, types::InputMedia::InputMediaEmpty(_))
    {
        return Err(ClientError::InvalidArgument(
            "story posting requires a concrete peer and media",
        ));
    }
    if options.format.is_some() && options.entities.is_some() {
        return Err(ClientError::InvalidArgument(
            "story format and explicit entities are mutually exclusive",
        ));
    }
    if options.caption.is_none() && (options.format.is_some() || options.entities.is_some()) {
        return Err(ClientError::InvalidArgument(
            "story formatting requires a caption",
        ));
    }
    if options.period.is_some_and(|seconds| seconds <= 0) {
        return Err(ClientError::InvalidArgument(
            "story period must be positive",
        ));
    }
    Ok(functions::StoriesSendStory {
        pinned: options.pinned,
        noforwards: options.protect_content,
        fwd_modified: false,
        peer: Box::new(peer),
        media: Box::new(media),
        media_areas: options.media_areas,
        caption: options.caption,
        entities: options.entities,
        privacy_rules,
        random_id: rand::random(),
        period: options.period,
        fwd_from_id: None,
        fwd_from_story: None,
        albums: options.albums,
        music: options.music.map(Box::new),
    })
}

/// Caption and delivery settings for [`repost_story`].
#[derive(Clone, Debug, Default)]
pub struct RepostStoryOptions {
    pub caption: Option<String>,
    pub entities: Option<Vec<types::MessageEntity>>,
    /// The rules applied to the new story. Telegram validates them.
    pub privacy_rules: Vec<types::InputPrivacyRule>,
    pub pinned: bool,
    pub protect_content: bool,
    /// Story lifetime in seconds, or `None` for Telegram's default.
    pub period: Option<i32>,
    /// Set only if `media` has been modified from the original story.
    pub media_modified: bool,
}

/// Repost a story with its original attribution from a user session.
/// Pass the original or modified media explicitly. This does not fetch or
/// reupload the source. Telegram checks whether the source can be reposted
/// and whether the account can post as `peer`.
pub async fn repost_story(
    client: Arc<Client>,
    peer: types::InputPeer,
    source_peer: types::InputPeer,
    source_story_id: i32,
    media: types::InputMedia,
    options: RepostStoryOptions,
) -> Result<types::Updates, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "story reposts require a user session",
        ));
    }
    let request = story_repost_request(peer, source_peer, source_story_id, media, options)?;
    client.invoke(&request, Duration::from_secs(30)).await
}

fn validate_story_reference(peer: &types::InputPeer, id: i32) -> Result<(), ClientError> {
    if id <= 0 || matches!(peer, types::InputPeer::InputPeerEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "a story reference requires a concrete peer and positive ID",
        ));
    }
    Ok(())
}

fn story_repost_request(
    peer: types::InputPeer,
    source_peer: types::InputPeer,
    source_story_id: i32,
    media: types::InputMedia,
    options: RepostStoryOptions,
) -> Result<functions::StoriesSendStory, ClientError> {
    validate_story_reference(&source_peer, source_story_id)?;
    if matches!(peer, types::InputPeer::InputPeerEmpty(_))
        || matches!(media, types::InputMedia::InputMediaEmpty(_))
    {
        return Err(ClientError::InvalidArgument(
            "a story repost requires a concrete destination and explicit media",
        ));
    }
    if options.caption.is_none() && options.entities.is_some() {
        return Err(ClientError::InvalidArgument(
            "story entities require a caption",
        ));
    }
    if options.period.is_some_and(|seconds| seconds <= 0) {
        return Err(ClientError::InvalidArgument(
            "story period must be positive",
        ));
    }
    Ok(functions::StoriesSendStory {
        pinned: options.pinned,
        noforwards: options.protect_content,
        fwd_modified: options.media_modified,
        peer: Box::new(peer),
        media: Box::new(media),
        media_areas: None,
        caption: options.caption,
        entities: options.entities,
        privacy_rules: options.privacy_rules,
        random_id: rand::random(),
        period: options.period,
        fwd_from_id: Some(Box::new(source_peer)),
        fwd_from_story: Some(source_story_id),
        albums: None,
        music: None,
    })
}

/// Delivery options for [`share_story`].
#[derive(Clone, Debug, Default)]
pub struct ShareStoryOptions {
    pub reply: Option<TextReply>,
    pub reply_markup: Option<types::ReplyMarkup>,
    /// Unix timestamp in seconds, or `None` to send now.
    pub schedule_date: Option<i32>,
    pub silent: bool,
    /// Bot-only opt-in to protect the outgoing chat message.
    pub protect_content: bool,
    pub send_as: Option<types::InputPeer>,
    pub effect: Option<i64>,
    /// Bot-only opt-in to Telegram's paid broadcast rate.
    pub allow_paid_broadcast: bool,
    /// Explicit Stars allowance for a paid message. No payment is authorized
    /// by default. This is separate from paid broadcast.
    pub allow_paid_stars: Option<i64>,
}

/// Share an existing story as a chat message without downloading its media.
/// This does not publish a new story; use [`repost_story`] for that. Telegram
/// decides whether the original story can be shared and who can see it.
/// When scheduled, the returned ID is the queue ID if Telegram returns one.
pub async fn share_story(
    client: Arc<Client>,
    destination: types::InputPeer,
    source: types::InputPeer,
    story_id: i32,
    options: ShareStoryOptions,
) -> Result<Option<i32>, ClientError> {
    let request = share_story_request(
        client.stored().is_bot,
        destination,
        source,
        story_id,
        options,
    )?;
    let response = client.invoke(&request, Duration::from_secs(20)).await?;
    Ok(sent_message_id(
        &response,
        request.schedule_date.is_some(),
        request.random_id,
    ))
}

fn share_story_request(
    is_bot: bool,
    destination: types::InputPeer,
    source: types::InputPeer,
    story_id: i32,
    options: ShareStoryOptions,
) -> Result<functions::MessagesSendMedia, ClientError> {
    validate_story_reference(&source, story_id)?;
    if matches!(destination, types::InputPeer::InputPeerEmpty(_))
        || matches!(options.send_as, Some(types::InputPeer::InputPeerEmpty(_)))
    {
        return Err(ClientError::InvalidArgument(
            "story sharing requires a concrete destination and any send-as peer must be concrete",
        ));
    }
    if !is_bot && (options.protect_content || options.allow_paid_broadcast) {
        return Err(ClientError::InvalidArgument(
            "story sharing content protection and paid broadcast require a bot session",
        ));
    }
    if options.allow_paid_stars.is_some_and(|stars| stars <= 0) {
        return Err(ClientError::InvalidArgument(
            "paid message Stars allowance must be positive",
        ));
    }
    let mut request = media_request(
        destination,
        types::ctor::InputMediaStory {
            peer: Box::new(source),
            id: story_id,
        }
        .into(),
        String::new(),
        SendMediaOptions {
            reply: options.reply,
            reply_markup: options.reply_markup,
            schedule_date: options.schedule_date,
            send_as: options.send_as,
            ..SendMediaOptions::default()
        },
    )?;
    request.silent = options.silent;
    request.noforwards = options.protect_content;
    request.effect = options.effect;
    request.allow_paid_floodskip = options.allow_paid_broadcast;
    request.allow_paid_stars = options.allow_paid_stars;
    Ok(request)
}

/// Export Telegram's deep link for a story. The server decides which stories
/// can have links; exporting does not make a story public or alter privacy.
pub async fn export_story_link(
    client: Arc<Client>,
    peer: types::InputPeer,
    story_id: i32,
) -> Result<String, ClientError> {
    validate_story_reference(&peer, story_id)?;
    let types::ExportedStoryLink::ExportedStoryLink(link) = client
        .invoke_with_retry(
            &functions::StoriesExportStoryLink {
                peer: Box::new(peer),
                id: story_id,
            },
            Duration::from_secs(20),
            crate::RetryPolicy::RetrySafe,
        )
        .await?;
    Ok(link.link)
}

pub async fn edit_story(
    client: Arc<Client>,
    peer: types::InputPeer,
    id: i32,
    media: Option<types::InputMedia>,
    caption: Option<String>,
    entities: Option<Vec<types::MessageEntity>>,
    privacy_rules: Option<Vec<types::InputPrivacyRule>>,
) -> Result<types::Updates, ClientError> {
    let request = edit_story_request(peer, id, media, caption, entities, privacy_rules)?;
    client.invoke(&request, Duration::from_secs(30)).await
}

/// Fields to change with [`edit_story_with_options`]. Omitted fields are
/// not sent to Telegram. In particular, caption edits do not change privacy.
#[derive(Clone, Debug, Default)]
pub struct EditStoryOptions {
    /// Replacement media, already prepared for Telegram.
    pub media: Option<types::InputMedia>,
    /// Replacement media areas. `Some(Vec::new())` sends an empty list.
    pub media_areas: Option<Vec<types::MediaArea>>,
    /// Replacement caption. Use an empty string to clear it.
    pub caption: Option<String>,
    /// Parse the replacement caption and resolve numeric mentions.
    /// Mutually exclusive with `entities`.
    pub format: Option<TextFormat>,
    /// Explicit entities for the replacement caption.
    pub entities: Option<Vec<types::MessageEntity>>,
    /// Replacement privacy rules, passed verbatim when provided.
    pub privacy_rules: Option<Vec<types::InputPrivacyRule>>,
    /// Existing Telegram document for a replacement background track.
    pub music: Option<types::InputDocument>,
}

/// Edit an existing story using prepared media and optional caption formatting.
/// Telegram determines whether the current session can edit the story.
pub async fn edit_story_with_options(
    client: Arc<Client>,
    peer: types::InputPeer,
    id: i32,
    options: EditStoryOptions,
) -> Result<types::Updates, ClientError> {
    let format = options.format;
    let mut request = edit_story_options_request(peer, id, options)?;
    if let (Some(format), Some(caption)) = (format, request.caption.as_deref()) {
        let parsed = parse_and_resolve(&client, caption, format).await?;
        request.caption = Some(parsed.text);
        request.entities = Some(parsed.entities);
    }
    client.invoke(&request, Duration::from_secs(30)).await
}

fn edit_story_options_request(
    peer: types::InputPeer,
    id: i32,
    options: EditStoryOptions,
) -> Result<functions::StoriesEditStory, ClientError> {
    validate_story_reference(&peer, id)?;
    if matches!(options.media, Some(types::InputMedia::InputMediaEmpty(_))) {
        return Err(ClientError::InvalidArgument(
            "story edits require concrete replacement media",
        ));
    }
    if options.format.is_some() && options.entities.is_some() {
        return Err(ClientError::InvalidArgument(
            "story format and explicit entities are mutually exclusive",
        ));
    }
    if options.format.is_some() && options.caption.is_none() {
        return Err(ClientError::InvalidArgument(
            "story formatting requires a caption",
        ));
    }
    let mut request = edit_story_request(
        peer,
        id,
        options.media,
        options.caption,
        options.entities,
        options.privacy_rules,
    )?;
    request.media_areas = options.media_areas;
    request.music = options.music.map(Box::new);
    Ok(request)
}

fn edit_story_request(
    peer: types::InputPeer,
    id: i32,
    media: Option<types::InputMedia>,
    caption: Option<String>,
    entities: Option<Vec<types::MessageEntity>>,
    privacy_rules: Option<Vec<types::InputPrivacyRule>>,
) -> Result<functions::StoriesEditStory, ClientError> {
    // TL puts caption and entities under the same flag: send both or neither.
    let entities = match (&caption, entities) {
        (Some(_), entities) => Some(entities.unwrap_or_default()),
        (None, None) => None,
        (None, Some(_)) => {
            return Err(ClientError::InvalidArgument(
                "story entities require a caption",
            ));
        }
    };
    Ok(functions::StoriesEditStory {
        peer: Box::new(peer),
        id,
        media: media.map(Box::new),
        media_areas: None,
        caption,
        entities,
        privacy_rules,
        music: None,
    })
}

pub async fn delete_stories(
    client: Arc<Client>,
    peer: types::InputPeer,
    ids: Vec<i32>,
) -> Result<Vec<i32>, ClientError> {
    client
        .invoke(
            &functions::StoriesDeleteStories {
                peer: Box::new(peer),
                id: ids,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_stories_by_id(
    client: Arc<Client>,
    peer: types::InputPeer,
    ids: Vec<i32>,
) -> Result<types::StoriesStories, ClientError> {
    let page = client
        .invoke(
            &functions::StoriesGetStoriesByID {
                peer: Box::new(peer),
                id: ids,
            },
            Duration::from_secs(20),
        )
        .await?;
    cache_story_page(&client, &page);
    Ok(page)
}

/// Select the account's visible or hidden active story feed.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum StoryFeed {
    #[default]
    Main,
    Hidden,
}

/// Fetch active story feed pages on demand from a user session.
/// The response retains peer groups, skipped/deleted entries, and raw state.
/// Fetching the feed does not mark any stories as read or viewed.
pub struct StoryFeedPager {
    client: Arc<Client>,
    feed: StoryFeed,
    cursor: StoryFeedCursor,
    seen_states: std::collections::HashSet<String>,
}

enum StoryFeedCursor {
    Initial,
    Refresh(String),
    Next(String),
    Done,
    Stalled,
}

impl StoryFeedCursor {
    fn request(
        &self,
        feed: StoryFeed,
    ) -> Result<Option<functions::StoriesGetAllStories>, ClientError> {
        let (next, state) = match self {
            Self::Initial => (false, None),
            Self::Refresh(state) => (false, Some(state.clone())),
            Self::Next(state) => (true, Some(state.clone())),
            Self::Done => return Ok(None),
            Self::Stalled => return Err(ClientError::UnexpectedResponse),
        };
        Ok(Some(functions::StoriesGetAllStories {
            next,
            hidden: feed == StoryFeed::Hidden,
            state,
        }))
    }

    fn accept(
        &mut self,
        page: &types::StoriesAllStories,
        seen: &mut std::collections::HashSet<String>,
    ) -> Result<(), ClientError> {
        *self = match page {
            types::StoriesAllStories::StoriesAllStories(page) if page.has_more => {
                if page.state.is_empty() || !seen.insert(page.state.clone()) {
                    Self::Stalled
                } else {
                    Self::Next(page.state.clone())
                }
            }
            types::StoriesAllStories::StoriesAllStories(_) => Self::Done,
            types::StoriesAllStories::StoriesAllStoriesNotModified(_)
                if matches!(self, Self::Refresh(_)) =>
            {
                Self::Done
            }
            types::StoriesAllStories::StoriesAllStoriesNotModified(_) => {
                *self = Self::Stalled;
                return Err(ClientError::UnexpectedResponse);
            }
        };
        Ok(())
    }
}

impl StoryFeedPager {
    /// Construct a pager for a fresh feed without a network request.
    pub fn new(client: Arc<Client>, feed: StoryFeed) -> Result<Self, ClientError> {
        Self::with_cursor(client, feed, StoryFeedCursor::Initial)
    }

    /// Check for feed membership changes from a state returned by the last
    /// page of a completed scan for this same account and feed. The first
    /// response can be `StoriesAllStoriesNotModified` instead of a page.
    pub fn refresh(
        client: Arc<Client>,
        feed: StoryFeed,
        state: String,
    ) -> Result<Self, ClientError> {
        if state.is_empty() {
            return Err(ClientError::InvalidArgument(
                "story feed refresh state must not be empty",
            ));
        }
        Self::with_cursor(client, feed, StoryFeedCursor::Refresh(state))
    }

    fn with_cursor(
        client: Arc<Client>,
        feed: StoryFeed,
        cursor: StoryFeedCursor,
    ) -> Result<Self, ClientError> {
        if client.stored().is_bot {
            return Err(ClientError::InvalidArgument(
                "story feeds require a user session",
            ));
        }
        Ok(Self {
            client,
            feed,
            cursor,
            seen_states: Default::default(),
        })
    }

    /// Fetch the next raw page. If a page lacks a usable continuation, this
    /// returns that page and reports `UnexpectedResponse` on the next call.
    pub async fn next_page(&mut self) -> Result<Option<types::StoriesAllStories>, ClientError> {
        let Some(request) = self.cursor.request(self.feed)? else {
            return Ok(None);
        };
        let response = self
            .client
            .invoke_with_retry(
                &request,
                Duration::from_secs(20),
                crate::RetryPolicy::RetrySafe,
            )
            .await?;
        self.cursor.accept(&response, &mut self.seen_states)?;
        if let types::StoriesAllStories::StoriesAllStories(page) = &response {
            self.client.cache_users(&page.users);
            self.client.cache_chats(&page.chats);
        }
        Ok(Some(response))
    }
}

pub async fn get_peer_stories(
    client: Arc<Client>,
    peer: types::InputPeer,
) -> Result<types::StoriesPeerStories, ClientError> {
    let response = client
        .invoke(
            &functions::StoriesGetPeerStories {
                peer: Box::new(peer),
            },
            Duration::from_secs(20),
        )
        .await?;
    let types::StoriesPeerStories::StoriesPeerStories(page) = &response;
    client.cache_users(&page.users);
    client.cache_chats(&page.chats);
    Ok(response)
}

/// Return the number of stories the account can still post as `peer`.
pub async fn can_post_stories(
    client: Arc<Client>,
    peer: types::InputPeer,
) -> Result<i32, ClientError> {
    let types::StoriesCanSendStoryCount::StoriesCanSendStoryCount(count) = client
        .invoke(
            &functions::StoriesCanSendStory {
                peer: Box::new(peer),
            },
            Duration::from_secs(20),
        )
        .await?;
    Ok(count.count_remains)
}

/// Fetch one page of pinned stories. Use `offset_id = 0` for the first page.
pub async fn get_pinned_stories(
    client: Arc<Client>,
    peer: types::InputPeer,
    offset_id: i32,
    limit: i32,
) -> Result<types::StoriesStories, ClientError> {
    let page = client
        .invoke(
            &functions::StoriesGetPinnedStories {
                peer: Box::new(peer),
                offset_id,
                limit: limit.clamp(1, 100),
            },
            Duration::from_secs(20),
        )
        .await?;
    cache_story_page(&client, &page);
    Ok(page)
}

/// Lazily browse stories on a peer's profile from a user session.
/// Raw pages retain Telegram's display order and `pinned_to_top` metadata.
/// A featured-only first page may be followed by a larger first page that
/// repeats those entries, so the chronological cursor can be established.
/// Profile edits during a scan can change which entries are featured.
pub struct PinnedStoryPager {
    client: Arc<Client>,
    peer: types::InputPeer,
    page_size: i32,
    cursor: PinnedStoryCursor,
    featured: std::collections::HashSet<i32>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PinnedStoryCursor {
    At(i32),
    WideFirstPage,
    Done,
    Stalled,
}

impl PinnedStoryCursor {
    fn advance(
        self,
        page: &types::ctor::StoriesStories,
        featured: &mut std::collections::HashSet<i32>,
        limit: i32,
    ) -> Self {
        let offset = match self {
            Self::At(id) => id,
            Self::WideFirstPage => 0,
            Self::Done | Self::Stalled => return self,
        };
        if page.stories.is_empty() {
            return Self::Done;
        }
        if let Some(ids) = &page.pinned_to_top {
            featured.clear();
            featured.extend(ids.iter().copied().filter(|id| *id > 0));
        }
        let mut ids = page.stories.iter().map(story_item_id);
        if let Some(id) = ids.rfind(|id| !featured.contains(id)) {
            if id <= 0 || (offset != 0 && id >= offset) {
                Self::Stalled
            } else {
                Self::At(id)
            }
        } else if offset == 0
            && i32::try_from(page.stories.len()) == Ok(page.count)
            && page
                .stories
                .iter()
                .map(story_item_id)
                .collect::<std::collections::HashSet<_>>()
                .len()
                == page.stories.len()
        {
            Self::Done
        } else if offset == 0 && limit < 100 {
            Self::WideFirstPage
        } else {
            Self::Stalled
        }
    }
}

fn story_item_id(story: &types::StoryItem) -> i32 {
    match story {
        types::StoryItem::StoryItem(value) => value.id,
        types::StoryItem::StoryItemSkipped(value) => value.id,
        types::StoryItem::StoryItemDeleted(value) => value.id,
    }
}

impl PinnedStoryPager {
    /// Start a fresh profile scan. Construction does not make a request.
    pub fn new(
        client: Arc<Client>,
        peer: types::InputPeer,
        page_size: i32,
    ) -> Result<Self, ClientError> {
        Self::with_offset(client, peer, page_size, 0)
    }

    /// Start with Telegram's offset. Use zero to include the featured section.
    pub fn with_offset(
        client: Arc<Client>,
        peer: types::InputPeer,
        page_size: i32,
        offset_id: i32,
    ) -> Result<Self, ClientError> {
        if client.stored().is_bot {
            return Err(ClientError::InvalidArgument(
                "pinned story paging requires a user session",
            ));
        }
        if matches!(peer, types::InputPeer::InputPeerEmpty(_))
            || !(1..=100).contains(&page_size)
            || offset_id < 0
        {
            return Err(ClientError::InvalidArgument(
                "pinned stories require a concrete peer, page size 1..=100 and nonnegative offset",
            ));
        }
        Ok(Self {
            client,
            peer,
            page_size,
            cursor: PinnedStoryCursor::At(offset_id),
            featured: Default::default(),
        })
    }

    /// Fetch the next raw page, preserving featured items. An unusable
    /// continuation is reported on the call after the last page is returned.
    pub async fn next_page(&mut self) -> Result<Option<types::StoriesStories>, ClientError> {
        let (offset_id, limit) = match self.cursor {
            PinnedStoryCursor::At(id) => (id, self.page_size),
            PinnedStoryCursor::WideFirstPage => (0, 100),
            PinnedStoryCursor::Done => return Ok(None),
            PinnedStoryCursor::Stalled => return Err(ClientError::UnexpectedResponse),
        };
        let request = functions::StoriesGetPinnedStories {
            peer: Box::new(self.peer.clone()),
            offset_id,
            limit,
        };
        let response = self
            .client
            .invoke_with_retry(
                &request,
                Duration::from_secs(20),
                crate::RetryPolicy::RetrySafe,
            )
            .await?;
        cache_story_page(&self.client, &response);
        let types::StoriesStories::StoriesStories(page) = &response;
        self.cursor = self.cursor.advance(page, &mut self.featured, limit);
        Ok((!page.stories.is_empty()).then_some(response))
    }
}

/// Fetch one page of archived stories. Use `offset_id = 0` for the first page.
pub async fn get_archived_stories(
    client: Arc<Client>,
    peer: types::InputPeer,
    offset_id: i32,
    limit: i32,
) -> Result<types::StoriesStories, ClientError> {
    let request = archive_story_request(peer, offset_id, limit.clamp(1, 100));
    fetch_archive_story_page(&client, &request, false).await
}

fn archive_story_request(
    peer: types::InputPeer,
    offset_id: i32,
    limit: i32,
) -> functions::StoriesGetStoriesArchive {
    functions::StoriesGetStoriesArchive {
        peer: Box::new(peer),
        offset_id,
        limit,
    }
}

async fn fetch_archive_story_page(
    client: &Client,
    request: &functions::StoriesGetStoriesArchive,
    retry_safe: bool,
) -> Result<types::StoriesStories, ClientError> {
    let timeout = Duration::from_secs(20);
    let page = if retry_safe {
        client
            .invoke_with_retry(request, timeout, crate::RetryPolicy::RetrySafe)
            .await?
    } else {
        client.invoke(request, timeout).await?
    };
    cache_story_page(client, &page);
    Ok(page)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum StoryArchiveCursor {
    At(i32),
    Done,
    Stalled,
}

impl StoryArchiveCursor {
    fn advance(self, stories: &[types::StoryItem]) -> Self {
        let Self::At(offset_id) = self else {
            return self;
        };
        let Some(story) = stories.last() else {
            return Self::Done;
        };
        let id = story_item_id(story);
        if id <= 0 || (offset_id != 0 && id >= offset_id) {
            Self::Stalled
        } else {
            Self::At(id)
        }
    }
}

/// Lazily browse archived stories for a peer controlled by a user session.
/// Raw pages retain story variants and related records. The archive can
/// change between calls, and the server-reported count is not a scan limit.
pub struct StoryArchivePager {
    client: Arc<Client>,
    peer: types::InputPeer,
    page_size: i32,
    cursor: StoryArchiveCursor,
}

impl StoryArchivePager {
    /// Start at the newest archived story. Construction does not make a request.
    pub fn new(
        client: Arc<Client>,
        peer: types::InputPeer,
        page_size: i32,
    ) -> Result<Self, ClientError> {
        Self::with_offset(client, peer, page_size, 0)
    }

    /// Start at Telegram's archive offset. The page size must be in `1..=100`
    /// and the offset nonnegative. Use `0` for the first page.
    pub fn with_offset(
        client: Arc<Client>,
        peer: types::InputPeer,
        page_size: i32,
        offset_id: i32,
    ) -> Result<Self, ClientError> {
        if client.stored().is_bot {
            return Err(ClientError::InvalidArgument(
                "story archive paging requires a user session",
            ));
        }
        if matches!(peer, types::InputPeer::InputPeerEmpty(_))
            || !(1..=100).contains(&page_size)
            || offset_id < 0
        {
            return Err(ClientError::InvalidArgument(
                "story archive requires a concrete peer, page size 1..=100 and nonnegative offset",
            ));
        }
        Ok(Self {
            client,
            peer,
            page_size,
            cursor: StoryArchiveCursor::At(offset_id),
        })
    }

    /// Fetch the next raw page, or `None` on an empty page. A nonempty page
    /// with an unusable continuation is returned before the next call errors.
    pub async fn next_page(&mut self) -> Result<Option<types::StoriesStories>, ClientError> {
        let offset = match self.cursor {
            StoryArchiveCursor::At(id) => id,
            StoryArchiveCursor::Done => return Ok(None),
            StoryArchiveCursor::Stalled => return Err(ClientError::UnexpectedResponse),
        };
        let request = archive_story_request(self.peer.clone(), offset, self.page_size);
        let response = fetch_archive_story_page(&self.client, &request, true).await?;
        let types::StoriesStories::StoriesStories(page) = &response;
        self.cursor = self.cursor.advance(&page.stories);
        Ok((!page.stories.is_empty()).then_some(response))
    }
}

fn cache_story_page(client: &Client, page: &types::StoriesStories) {
    let types::StoriesStories::StoriesStories(page) = page;
    client.cache_users(&page.users);
    client.cache_chats(&page.chats);
}

/// Mark stories as read through `max_id`, or mark all as read with `None`.
pub async fn read_stories(
    client: Arc<Client>,
    peer: types::InputPeer,
    max_id: Option<i32>,
) -> Result<Vec<i32>, ClientError> {
    client
        .invoke(
            &functions::StoriesReadStories {
                peer: Box::new(peer),
                max_id: max_id.filter(|&id| id != 0).unwrap_or(i32::MAX),
            },
            Duration::from_secs(20),
        )
        .await
}

/// Report stories that the current user actually viewed. This is separate
/// from [`read_stories`], which advances the read position. Pass 1 to 200
/// distinct story IDs from the same poster. The request is not automatically
/// retried after an ambiguous transport failure.
pub async fn view_stories(
    client: Arc<Client>,
    peer: types::InputPeer,
    ids: Vec<i32>,
) -> Result<bool, ClientError> {
    let request = view_stories_request(client.stored().is_bot, peer, ids)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

fn view_stories_request(
    is_bot: bool,
    peer: types::InputPeer,
    ids: Vec<i32>,
) -> Result<functions::StoriesIncrementStoryViews, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "reporting story views requires a user session",
        ));
    }
    if !(1..=200).contains(&ids.len()) {
        return Err(ClientError::InvalidArgument(
            "story view batches must contain 1 to 200 IDs",
        ));
    }
    validate_story_reference(&peer, ids[0])?;
    let mut seen = HashSet::with_capacity(ids.len());
    if !ids.iter().all(|&id| id > 0 && seen.insert(id)) {
        return Err(ClientError::InvalidArgument(
            "story view IDs must be positive and distinct",
        ));
    }
    Ok(functions::StoriesIncrementStoryViews {
        peer: Box::new(peer),
        id: ids,
    })
}

/// Pin or unpin stories on the peer's profile.
pub async fn set_stories_pinned(
    client: Arc<Client>,
    peer: types::InputPeer,
    ids: Vec<i32>,
    pinned: bool,
) -> Result<Vec<i32>, ClientError> {
    client
        .invoke(
            &functions::StoriesTogglePinned {
                peer: Box::new(peer),
                id: ids,
                pinned,
            },
            Duration::from_secs(20),
        )
        .await
}

/// Replace the ordered list of stories featured at the top of a profile.
/// Stories must already be on the profile. An empty list clears the featured
/// section without removing stories from the profile. Telegram checks the
/// account's permissions and featured story limit.
pub async fn set_featured_stories(
    client: Arc<Client>,
    peer: types::InputPeer,
    ids: Vec<i32>,
) -> Result<bool, ClientError> {
    let request = featured_stories_request(client.stored().is_bot, peer, ids)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

fn featured_stories_request(
    is_bot: bool,
    peer: types::InputPeer,
    ids: Vec<i32>,
) -> Result<functions::StoriesTogglePinnedToTop, ClientError> {
    if is_bot || matches!(peer, types::InputPeer::InputPeerEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "featuring stories requires a user session and a concrete peer",
        ));
    }
    let mut seen = HashSet::with_capacity(ids.len());
    if !ids.iter().all(|&id| id > 0 && seen.insert(id)) {
        return Err(ClientError::InvalidArgument(
            "featured story IDs must be positive and distinct",
        ));
    }
    Ok(functions::StoriesTogglePinnedToTop {
        peer: Box::new(peer),
        id: ids,
    })
}

/// Hide or show a peer's stories in the stories bar.
pub async fn set_peer_stories_hidden(
    client: Arc<Client>,
    peer: types::InputPeer,
    hidden: bool,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::StoriesTogglePeerStoriesHidden {
                peer: Box::new(peer),
                hidden,
            },
            Duration::from_secs(20),
        )
        .await
}

/// Set or clear one reaction on a story from a user session.
/// Pass `ReactionEmpty` to clear the reaction. Telegram checks which emoji
/// are available for the story. Paid reactions are not supported here.
pub async fn send_story_reaction(
    client: Arc<Client>,
    peer: types::InputPeer,
    story_id: i32,
    reaction: types::Reaction,
    add_to_recent: bool,
) -> Result<types::Updates, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "story reactions require a user session",
        ));
    }
    let request = story_reaction_request(peer, story_id, reaction, add_to_recent)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

fn story_reaction_request(
    peer: types::InputPeer,
    story_id: i32,
    reaction: types::Reaction,
    add_to_recent: bool,
) -> Result<functions::StoriesSendReaction, ClientError> {
    validate_story_reference(&peer, story_id)?;
    if matches!(reaction, types::Reaction::ReactionPaid(_)) {
        return Err(ClientError::InvalidArgument(
            "paid story reactions are not supported",
        ));
    }
    Ok(functions::StoriesSendReaction {
        add_to_recent: add_to_recent && !matches!(reaction, types::Reaction::ReactionEmpty(_)),
        peer: Box::new(peer),
        story_id,
        reaction: Box::new(reaction),
    })
}

/// Filters and ordering for [`StoryViewsPager`].
#[derive(Clone, Debug, Default)]
pub struct StoryViewsOptions {
    pub contacts_only: bool,
    /// Put reactions first. Telegram ignores this if `forwards_first` is set.
    pub reactions_first: bool,
    /// Put forwards and reposts first, then reactions, then other views.
    pub forwards_first: bool,
    pub query: Option<String>,
}

/// Lazily browse interactions on a story posted as a user. Telegram controls
/// visibility and retention of viewer records. Reading them does not count as
/// a view or mark the story read.
pub struct StoryViewsPager {
    client: Arc<Client>,
    request: functions::StoriesGetStoryViewsList,
    cursor: StoryInteractionCursor,
}

enum StoryInteractionPosition {
    At(String),
    Done,
    Stalled,
}

struct StoryInteractionCursor {
    position: StoryInteractionPosition,
    seen: HashSet<String>,
}

impl StoryInteractionCursor {
    fn new(offset: String) -> Self {
        let mut seen = HashSet::new();
        if !offset.is_empty() {
            seen.insert(offset.clone());
        }
        Self {
            position: StoryInteractionPosition::At(offset),
            seen,
        }
    }

    fn offset(&self) -> Result<Option<&str>, ClientError> {
        match &self.position {
            StoryInteractionPosition::At(offset) => Ok(Some(offset)),
            StoryInteractionPosition::Done => Ok(None),
            StoryInteractionPosition::Stalled => Err(ClientError::UnexpectedResponse),
        }
    }

    fn advance(&mut self, next: Option<&str>) {
        self.position = match next.filter(|offset| !offset.is_empty()) {
            None => StoryInteractionPosition::Done,
            Some(offset) if self.seen.insert(offset.to_owned()) => {
                StoryInteractionPosition::At(offset.to_owned())
            }
            Some(_) => StoryInteractionPosition::Stalled,
        };
    }
}

impl StoryViewsPager {
    /// Start at the first page without making a request.
    pub fn new(
        client: Arc<Client>,
        peer: types::InputPeer,
        id: i32,
        options: StoryViewsOptions,
        page_size: i32,
    ) -> Result<Self, ClientError> {
        Self::with_offset(client, peer, id, options, page_size, String::new())
    }

    /// Resume with an opaque `next_offset` for the same account, peer, story
    /// and filters. The page size must be in `1..=100`.
    pub fn with_offset(
        client: Arc<Client>,
        peer: types::InputPeer,
        id: i32,
        options: StoryViewsOptions,
        page_size: i32,
        offset: String,
    ) -> Result<Self, ClientError> {
        if client.stored().is_bot {
            return Err(ClientError::InvalidArgument(
                "story views require a user session",
            ));
        }
        validate_story_reference(&peer, id)?;
        if !(1..=100).contains(&page_size) {
            return Err(ClientError::InvalidArgument(
                "story views page size must be 1..=100",
            ));
        }
        Ok(Self {
            client,
            request: functions::StoriesGetStoryViewsList {
                just_contacts: options.contacts_only,
                reactions_first: options.reactions_first,
                forwards_first: options.forwards_first,
                peer: Box::new(peer),
                q: options.query,
                id,
                offset: String::new(),
                limit: page_size,
            },
            cursor: StoryInteractionCursor::new(offset),
        })
    }

    /// Fetch the next raw page, including its counters and related peers.
    /// A repeated offset errors on the call after its page is returned.
    pub async fn next_page(&mut self) -> Result<Option<types::StoriesStoryViewsList>, ClientError> {
        let Some(offset) = self.cursor.offset()? else {
            return Ok(None);
        };
        self.request.offset.clear();
        self.request.offset.push_str(offset);
        let response = self
            .client
            .invoke_with_retry(
                &self.request,
                Duration::from_secs(20),
                crate::RetryPolicy::RetrySafe,
            )
            .await?;
        let types::StoriesStoryViewsList::StoriesStoryViewsList(page) = &response;
        self.client.cache_users(&page.users);
        self.client.cache_chats(&page.chats);
        self.cursor.advance(page.next_offset.as_deref());
        Ok(Some(response))
    }
}

/// Filter or reorder interactions on a channel or supergroup story.
#[derive(Clone, Debug, Default)]
pub struct StoryReactionsOptions {
    /// Restrict results to a given reaction, or `None` for all interactions.
    pub reaction: Option<types::Reaction>,
    /// Ask Telegram to return public forwards and reposts first.
    pub forwards_first: bool,
}

/// Browse reactions, public forwards and reposts of a channel or supergroup
/// story. Requires a user session with access as an admin. Unlike
/// [`StoryViewsPager`], this does not list viewers.
pub struct StoryReactionsPager {
    client: Arc<Client>,
    request: functions::StoriesGetStoryReactionsList,
    cursor: StoryInteractionCursor,
}

fn story_reactions_request(
    peer: types::InputPeer,
    id: i32,
    options: StoryReactionsOptions,
    limit: i32,
) -> Result<functions::StoriesGetStoryReactionsList, ClientError> {
    validate_story_reference(&peer, id)?;
    if !matches!(
        &peer,
        types::InputPeer::InputPeerChannel(_) | types::InputPeer::InputPeerChannelFromMessage(_)
    ) {
        return Err(ClientError::InvalidArgument(
            "story reaction listing requires a channel or supergroup",
        ));
    }
    if !(1..=100).contains(&limit) {
        return Err(ClientError::InvalidArgument(
            "story reactions page size must be 1..=100",
        ));
    }
    Ok(functions::StoriesGetStoryReactionsList {
        forwards_first: options.forwards_first,
        peer: Box::new(peer),
        id,
        reaction: options.reaction.map(Box::new),
        offset: None,
        limit,
    })
}

impl StoryReactionsPager {
    /// Start at the first page without making a request.
    pub fn new(
        client: Arc<Client>,
        peer: types::InputPeer,
        id: i32,
        options: StoryReactionsOptions,
        page_size: i32,
    ) -> Result<Self, ClientError> {
        Self::with_offset(client, peer, id, options, page_size, String::new())
    }

    /// Resume with an opaque `next_offset` for the same account, peer, story,
    /// and filters. The page size must be in `1..=100`.
    pub fn with_offset(
        client: Arc<Client>,
        peer: types::InputPeer,
        id: i32,
        options: StoryReactionsOptions,
        page_size: i32,
        offset: String,
    ) -> Result<Self, ClientError> {
        if client.stored().is_bot {
            return Err(ClientError::InvalidArgument(
                "story reaction listing requires a user session",
            ));
        }
        Ok(Self {
            client,
            request: story_reactions_request(peer, id, options, page_size)?,
            cursor: StoryInteractionCursor::new(offset),
        })
    }

    /// Return a raw page including its count and related peers. If Telegram
    /// repeats an offset, the next call after that page returns an error.
    pub async fn next_page(
        &mut self,
    ) -> Result<Option<types::StoriesStoryReactionsList>, ClientError> {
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
        let types::StoriesStoryReactionsList::StoriesStoryReactionsList(page) = &response;
        self.client.cache_users(&page.users);
        self.client.cache_chats(&page.chats);
        self.cursor.advance(page.next_offset.as_deref());
        Ok(Some(response))
    }
}

/// Activate story stealth mode: your story views are hidden from others.
/// `past` erases the record of views from the last 30 minutes, while
/// `future` hides new views for the next hour. At least one must be set;
/// Telegram may impose a cooldown before stealth mode can be enabled
/// again, which is preserved in the returned updates. The mutation is
/// not retried.
pub async fn activate_story_stealth_mode(
    client: Arc<Client>,
    past: bool,
    future: bool,
) -> Result<types::Updates, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "story stealth mode requires a user session",
        ));
    }
    if !past && !future {
        return Err(ClientError::InvalidArgument(
            "stealth mode requires hiding past views, future views, or both",
        ));
    }
    client
        .invoke_with_retry(
            &functions::StoriesActivateStealthMode { past, future },
            Duration::from_secs(15),
            crate::RetryPolicy::Never,
        )
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tl::{TlRead, TlWrite};

    #[test]
    fn stealth_mode_wire_roundtrip() {
        use crate::tl::{TlRead, TlWrite};
        let request = functions::StoriesActivateStealthMode {
            past: true,
            future: true,
        };
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::StoriesActivateStealthMode::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert!(decoded.past);
        assert!(decoded.future);
        let neither = functions::StoriesActivateStealthMode {
            past: false,
            future: false,
        };
        let bytes = neither.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::StoriesActivateStealthMode::read_body(&mut body).unwrap();
        assert!(!decoded.past && !decoded.future);
    }

    #[test]
    fn featured_story_request_preserves_order_and_can_clear_the_list() {
        let peer: types::InputPeer = types::ctor::InputPeerChannel {
            channel_id: 81,
            access_hash: 9,
        }
        .into();
        for ids in [vec![8, 1, 5], vec![]] {
            let request = featured_stories_request(false, peer.clone(), ids.clone()).unwrap();
            let bytes = request.write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::StoriesTogglePinnedToTop::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!(*decoded.peer, peer);
            assert_eq!(decoded.id, ids);
        }
    }

    #[test]
    fn featured_story_request_rejects_bad_ids_empty_peer_and_bots() {
        for ids in [vec![0], vec![-1], vec![1, 1]] {
            assert!(matches!(
                featured_stories_request(false, self_peer(), ids),
                Err(ClientError::InvalidArgument(_))
            ));
        }
        assert!(
            featured_stories_request(false, types::ctor::InputPeerEmpty {}.into(), vec![]).is_err()
        );
        assert!(featured_stories_request(true, self_peer(), vec![]).is_err());
    }

    #[test]
    fn view_stories_preserves_the_poster_and_full_batch_order() {
        let peer: types::InputPeer = types::ctor::InputPeerChannel {
            channel_id: 81,
            access_hash: 9,
        }
        .into();
        let ids: Vec<i32> = (1..=200).rev().collect();
        let request = view_stories_request(false, peer.clone(), ids.clone()).unwrap();
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::StoriesIncrementStoryViews::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.peer, peer);
        assert_eq!(decoded.id, ids);
    }

    #[test]
    fn view_stories_rejects_bad_batches_and_bot_sessions() {
        for ids in [
            vec![],
            vec![1, 0],
            vec![1, -1],
            vec![1, 1],
            (1..=201).collect(),
        ] {
            assert!(matches!(
                view_stories_request(false, self_peer(), ids),
                Err(ClientError::InvalidArgument(_))
            ));
        }
        assert!(
            view_stories_request(false, types::ctor::InputPeerEmpty {}.into(), vec![1]).is_err()
        );
        assert!(view_stories_request(true, self_peer(), vec![1]).is_err());
    }

    #[test]
    fn share_story_wire_keeps_source_destination_and_message_options_distinct() {
        use types::ctor;
        let destination: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 40,
            access_hash: 2,
        }
        .into();
        let source: types::InputPeer = ctor::InputPeerUser {
            user_id: 81,
            access_hash: 3,
        }
        .into();
        let request = share_story_request(
            true,
            destination.clone(),
            source.clone(),
            51,
            ShareStoryOptions {
                reply: Some(TextReply::ForumTopic { topic_id: 8 }),
                schedule_date: Some(1_900_000_000),
                silent: true,
                protect_content: true,
                send_as: Some(self_peer()),
                effect: Some(5_000_000_000),
                allow_paid_broadcast: true,
                allow_paid_stars: Some(12),
                ..ShareStoryOptions::default()
            },
        )
        .unwrap();
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesSendMedia::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.peer, destination);
        assert!(
            matches!(*decoded.media, types::InputMedia::InputMediaStory(value) if *value.peer == source && value.id == 51)
        );
        assert!(
            matches!(decoded.reply_to.as_deref(), Some(types::InputReplyTo::InputReplyToMessage(reply)) if reply.reply_to_msg_id == 8)
        );
        assert!(decoded.message.is_empty());
        assert_eq!(decoded.schedule_date, Some(1_900_000_000));
        assert_eq!(decoded.send_as.as_deref(), Some(&self_peer()));
        assert_eq!(decoded.effect, Some(5_000_000_000));
        assert_eq!(decoded.allow_paid_stars, Some(12));
        assert!(decoded.silent && decoded.noforwards && decoded.allow_paid_floodskip);
    }

    #[test]
    fn share_story_has_no_implicit_cost_and_rejects_invalid_references_and_bot_only_flags() {
        let request = share_story_request(
            false,
            self_peer(),
            self_peer(),
            1,
            ShareStoryOptions::default(),
        )
        .unwrap();
        assert_eq!(request.allow_paid_stars, None);
        assert!(!request.allow_paid_floodskip);
        for options in [
            ShareStoryOptions {
                protect_content: true,
                ..Default::default()
            },
            ShareStoryOptions {
                allow_paid_broadcast: true,
                ..Default::default()
            },
            ShareStoryOptions {
                allow_paid_stars: Some(0),
                ..Default::default()
            },
            ShareStoryOptions {
                send_as: Some(types::ctor::InputPeerEmpty {}.into()),
                ..Default::default()
            },
        ] {
            assert!(share_story_request(false, self_peer(), self_peer(), 1, options).is_err());
        }
        assert!(
            share_story_request(
                false,
                self_peer(),
                self_peer(),
                0,
                ShareStoryOptions::default()
            )
            .is_err()
        );
        assert!(
            share_story_request(
                false,
                self_peer(),
                types::ctor::InputPeerEmpty {}.into(),
                1,
                ShareStoryOptions::default()
            )
            .is_err()
        );
    }

    #[test]
    fn story_reaction_removal_uses_empty_reaction_without_updating_recents() {
        let empty: types::Reaction = types::ctor::ReactionEmpty {}.into();
        let request = story_reaction_request(self_peer(), 17, empty.clone(), true).unwrap();
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::StoriesSendReaction::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.story_id, 17);
        assert_eq!(*decoded.reaction, empty);
        assert!(!decoded.add_to_recent);
        let custom: types::Reaction = types::ctor::ReactionCustomEmoji {
            document_id: 5_000_000_000,
        }
        .into();
        let request = story_reaction_request(self_peer(), 17, custom.clone(), true).unwrap();
        assert_eq!(*request.reaction, custom);
        assert!(request.add_to_recent);
        assert!(
            story_reaction_request(self_peer(), 17, types::ctor::ReactionPaid {}.into(), true)
                .is_err()
        );
    }

    #[test]
    fn story_reactions_filter_keeps_channel_and_omits_initial_offset() {
        let peer: types::InputPeer = types::ctor::InputPeerChannel {
            channel_id: 80,
            access_hash: 4,
        }
        .into();
        let reaction: types::Reaction = types::ctor::ReactionCustomEmoji {
            document_id: 5_000_000_000,
        }
        .into();
        let request = story_reactions_request(
            peer.clone(),
            17,
            StoryReactionsOptions {
                reaction: Some(reaction.clone()),
                forwards_first: true,
            },
            3,
        )
        .unwrap();
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::StoriesGetStoryReactionsList::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(*decoded.peer, peer);
        assert_eq!(decoded.id, 17);
        assert!(decoded.forwards_first);
        assert_eq!(decoded.reaction.as_deref(), Some(&reaction));
        assert_eq!(decoded.offset, None);
        assert_eq!(decoded.limit, 3);
        assert!(
            story_reactions_request(self_peer(), 17, StoryReactionsOptions::default(), 10).is_err()
        );
    }

    #[test]
    fn story_views_cursor_follows_opaque_tokens_until_an_empty_or_absent_offset() {
        let mut cursor = StoryInteractionCursor::new(String::new());
        assert_eq!(cursor.offset().unwrap(), Some(""));
        cursor.advance(Some(" +/= next "));
        assert_eq!(cursor.offset().unwrap(), Some(" +/= next "));
        cursor.advance(Some(""));
        assert_eq!(cursor.offset().unwrap(), None);
        let mut cursor = StoryInteractionCursor::new("resume".into());
        cursor.advance(None);
        assert_eq!(cursor.offset().unwrap(), None);
    }

    #[test]
    fn story_views_cursor_detects_cycles_back_to_the_resume_offset() {
        let mut cursor = StoryInteractionCursor::new("resume".into());
        cursor.advance(Some("next"));
        assert_eq!(cursor.offset().unwrap(), Some("next"));
        cursor.advance(Some("resume"));
        assert!(matches!(
            cursor.offset(),
            Err(ClientError::UnexpectedResponse)
        ));
    }

    fn pinned_page(
        ids: &[i32],
        featured: Option<Vec<i32>>,
        count: i32,
    ) -> types::ctor::StoriesStories {
        types::ctor::StoriesStories {
            count,
            stories: ids
                .iter()
                .map(|&id| types::ctor::StoryItemDeleted { id }.into())
                .collect(),
            pinned_to_top: featured,
            chats: vec![],
            users: vec![],
        }
    }

    #[test]
    fn pinned_continuation_ignores_featured_ids_even_when_their_metadata_is_omitted_later() {
        let mut featured = Default::default();
        let cursor = PinnedStoryCursor::At(0).advance(
            &pinned_page(&[4, 90, 80], Some(vec![4]), 9),
            &mut featured,
            3,
        );
        assert_eq!(cursor, PinnedStoryCursor::At(80));
        assert_eq!(
            cursor.advance(&pinned_page(&[70, 4], None, 9), &mut featured, 3),
            PinnedStoryCursor::At(70)
        );
        assert_eq!(
            cursor.advance(&pinned_page(&[80, 4], None, 9), &mut featured, 3),
            PinnedStoryCursor::Stalled
        );
        assert_eq!(
            cursor.advance(
                &pinned_page(&[85, 70, 4], Some(vec![85]), 9),
                &mut featured,
                3
            ),
            PinnedStoryCursor::At(4)
        );
    }

    #[test]
    fn featured_only_first_page_never_uses_an_old_featured_id_as_the_cursor() {
        let mut featured = Default::default();
        let page = pinned_page(&[4], Some(vec![4]), 5);
        let cursor = PinnedStoryCursor::At(0).advance(&page, &mut featured, 1);
        assert_eq!(cursor, PinnedStoryCursor::WideFirstPage);
        assert_eq!(
            cursor.advance(
                &pinned_page(&[4, 90, 80], Some(vec![4]), 5),
                &mut featured,
                100
            ),
            PinnedStoryCursor::At(80)
        );
        assert_eq!(
            cursor.advance(&page, &mut featured, 100),
            PinnedStoryCursor::Stalled
        );
        assert_eq!(
            cursor.advance(&pinned_page(&[4], Some(vec![4]), 1), &mut featured, 100),
            PinnedStoryCursor::Done
        );
    }

    #[test]
    fn archive_cursor_uses_the_last_raw_story_even_when_it_is_deleted() {
        let skipped = types::ctor::StoryItemSkipped {
            close_friends: false,
            live: false,
            id: 96,
            date: 10,
            expire_date: 20,
        }
        .into();
        let deleted = types::ctor::StoryItemDeleted { id: 71 }.into();
        let cursor = StoryArchiveCursor::At(0).advance(&[skipped, deleted]);
        assert_eq!(cursor, StoryArchiveCursor::At(71));
        let request = archive_story_request(self_peer(), 71, 2);
        assert_eq!(request.offset_id, 71);
        assert_eq!(request.limit, 2);
        assert_eq!(cursor.advance(&[]), StoryArchiveCursor::Done);
    }

    #[test]
    fn archive_cursor_rejects_invalid_or_non_descending_boundaries() {
        for id in [0, -1, 71, 72] {
            let story = types::ctor::StoryItemDeleted { id }.into();
            assert_eq!(
                StoryArchiveCursor::At(71).advance(&[story]),
                StoryArchiveCursor::Stalled
            );
        }
    }

    fn feed_page(state: &str, has_more: bool) -> types::StoriesAllStories {
        types::ctor::StoriesAllStories {
            has_more,
            count: 0,
            state: state.into(),
            peer_stories: vec![],
            chats: vec![],
            users: vec![],
            stealth_mode: Box::new(
                types::ctor::StoriesStealthMode {
                    active_until_date: None,
                    cooldown_until_date: None,
                }
                .into(),
            ),
        }
        .into()
    }

    #[test]
    fn story_feed_uses_opaque_state_and_only_continues_if_more_is_set() {
        let mut cursor = StoryFeedCursor::Initial;
        let mut seen = Default::default();
        let request = cursor.request(StoryFeed::Hidden).unwrap().unwrap();
        assert!(request.hidden && !request.next && request.state.is_none());
        cursor
            .accept(&feed_page("token 1", true), &mut seen)
            .unwrap();
        let request = cursor.request(StoryFeed::Hidden).unwrap().unwrap();
        assert!(request.hidden && request.next);
        assert_eq!(request.state.as_deref(), Some("token 1"));
        cursor
            .accept(&feed_page("token 2", false), &mut seen)
            .unwrap();
        assert!(cursor.request(StoryFeed::Hidden).unwrap().is_none());
    }

    #[test]
    fn story_feed_rejects_token_cycles_and_missing_continuations() {
        let mut cursor = StoryFeedCursor::Initial;
        let mut seen = Default::default();
        for token in ["one", "two", "one"] {
            cursor.accept(&feed_page(token, true), &mut seen).unwrap();
        }
        assert!(matches!(
            cursor.request(StoryFeed::Main),
            Err(ClientError::UnexpectedResponse)
        ));
        let mut cursor = StoryFeedCursor::Initial;
        cursor.accept(&feed_page("", true), &mut seen).unwrap();
        assert!(matches!(
            cursor.request(StoryFeed::Main),
            Err(ClientError::UnexpectedResponse)
        ));
    }

    #[test]
    fn only_refresh_accepts_not_modified() {
        let page = types::ctor::StoriesAllStoriesNotModified {
            state: "new".into(),
            stealth_mode: Box::new(
                types::ctor::StoriesStealthMode {
                    active_until_date: None,
                    cooldown_until_date: None,
                }
                .into(),
            ),
        }
        .into();
        let mut cursor = StoryFeedCursor::Refresh("old".into());
        let request = cursor.request(StoryFeed::Main).unwrap().unwrap();
        assert!(!request.hidden && !request.next);
        assert_eq!(request.state.as_deref(), Some("old"));
        let mut seen = Default::default();
        cursor.accept(&page, &mut seen).unwrap();
        assert!(cursor.request(StoryFeed::Main).unwrap().is_none());
        let mut cursor = StoryFeedCursor::Next("next".into());
        assert!(matches!(
            cursor.accept(&page, &mut seen),
            Err(ClientError::UnexpectedResponse)
        ));
    }

    fn entity() -> types::MessageEntity {
        types::ctor::MessageEntityBold {
            offset: 0,
            length: 4,
        }
        .into()
    }

    fn self_peer() -> types::InputPeer {
        types::ctor::InputPeerSelf {}.into()
    }

    #[test]
    fn story_post_wire_preserves_presentation_and_privacy_options() {
        use types::ctor;
        let area: types::MediaArea = ctor::MediaAreaUrl {
            coordinates: Box::new(
                ctor::MediaAreaCoordinates {
                    x: 50.0,
                    y: 60.0,
                    w: 30.0,
                    h: 10.0,
                    rotation: 0.0,
                    radius: None,
                }
                .into(),
            ),
            url: "https://example.com".into(),
        }
        .into();
        let music: types::InputDocument = ctor::InputDocument {
            id: 5_000_000_000,
            access_hash: 9,
            file_reference: crate::tl::primitives::TlBytes(vec![1, 2]),
        }
        .into();
        let rules = vec![ctor::InputPrivacyValueAllowContacts {}.into()];
        let request = send_story_request(
            self_peer(),
            repost_media(),
            rules.clone(),
            SendStoryOptions {
                caption: Some("bold".into()),
                entities: Some(vec![entity()]),
                pinned: true,
                protect_content: true,
                period: Some(86400),
                media_areas: Some(vec![area.clone()]),
                albums: Some(vec![7, 9]),
                music: Some(music.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::StoriesSendStory::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert!(decoded.pinned && decoded.noforwards && !decoded.fwd_modified);
        assert_eq!(*decoded.peer, self_peer());
        assert_eq!(*decoded.media, repost_media());
        assert_eq!(decoded.caption.as_deref(), Some("bold"));
        assert_eq!(decoded.entities, Some(vec![entity()]));
        assert_eq!(decoded.privacy_rules, rules);
        assert_eq!(decoded.period, Some(86400));
        assert_eq!(decoded.media_areas, Some(vec![area]));
        assert_eq!(decoded.albums, Some(vec![7, 9]));
        assert_eq!(decoded.music.as_deref(), Some(&music));
        assert_eq!(decoded.fwd_from_id, None);
        assert_eq!(decoded.fwd_from_story, None);
    }

    #[test]
    fn story_post_rejects_ambiguous_caption_formatting_and_preserves_plain_caption() {
        for options in [
            SendStoryOptions {
                format: Some(TextFormat::Html),
                ..Default::default()
            },
            SendStoryOptions {
                entities: Some(vec![entity()]),
                ..Default::default()
            },
            SendStoryOptions {
                caption: Some("text".into()),
                format: Some(TextFormat::Html),
                entities: Some(vec![]),
                ..Default::default()
            },
            SendStoryOptions {
                period: Some(0),
                ..Default::default()
            },
        ] {
            assert!(send_story_request(self_peer(), repost_media(), vec![], options).is_err());
        }
        let request = send_story_request(
            self_peer(),
            repost_media(),
            vec![],
            SendStoryOptions {
                caption: Some(String::new()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(request.caption.as_deref(), Some(""));
        assert!(request.entities.is_none() && request.privacy_rules.is_empty());
    }

    fn repost_media() -> types::InputMedia {
        use types::ctor;
        ctor::InputMediaPhoto {
            spoiler: false,
            live_photo: false,
            id: Box::new(
                ctor::InputPhoto {
                    id: 17,
                    access_hash: -3,
                    file_reference: crate::tl::primitives::TlBytes(vec![1, 2]),
                }
                .into(),
            ),
            ttl_seconds: None,
            video: None,
        }
        .into()
    }

    #[test]
    fn repost_keeps_source_attribution_distinct_and_marks_only_modified_media() {
        use types::ctor;
        let source: types::InputPeer = ctor::InputPeerChannel {
            channel_id: 101,
            access_hash: 7,
        }
        .into();
        for media_modified in [false, true] {
            let request = story_repost_request(
                self_peer(),
                source.clone(),
                51,
                repost_media(),
                RepostStoryOptions {
                    caption: Some("edit".into()),
                    entities: Some(vec![entity()]),
                    privacy_rules: vec![ctor::InputPrivacyValueAllowContacts {}.into()],
                    pinned: true,
                    protect_content: true,
                    period: Some(86400),
                    media_modified,
                },
            )
            .unwrap();
            let bytes = request.write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::StoriesSendStory::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!(*decoded.peer, self_peer());
            assert_eq!(decoded.fwd_from_id.as_deref(), Some(&source));
            assert_eq!(decoded.fwd_from_story, Some(51));
            assert_eq!(*decoded.media, repost_media());
            assert_eq!(decoded.caption.as_deref(), Some("edit"));
            assert_eq!(decoded.entities, Some(vec![entity()]));
            assert_eq!(
                decoded.privacy_rules,
                vec![ctor::InputPrivacyValueAllowContacts {}.into()]
            );
            assert_eq!(decoded.period, Some(86400));
            assert!(decoded.pinned && decoded.noforwards);
            assert_eq!(decoded.fwd_modified, media_modified);
        }
    }

    #[test]
    fn repost_requires_explicit_media_and_valid_source() {
        use types::ctor;
        assert!(
            story_repost_request(
                self_peer(),
                self_peer(),
                0,
                repost_media(),
                RepostStoryOptions::default()
            )
            .is_err()
        );
        assert!(
            story_repost_request(
                self_peer(),
                self_peer(),
                1,
                ctor::InputMediaEmpty {}.into(),
                RepostStoryOptions::default()
            )
            .is_err()
        );
        assert!(validate_story_reference(&ctor::InputPeerEmpty {}.into(), 1).is_err());
        assert!(
            story_repost_request(
                self_peer(),
                self_peer(),
                1,
                repost_media(),
                RepostStoryOptions {
                    entities: Some(vec![entity()]),
                    ..RepostStoryOptions::default()
                }
            )
            .is_err()
        );
    }

    #[test]
    fn story_edit_sends_only_requested_replacements() {
        use types::ctor;
        let music: types::InputDocument = ctor::InputDocument {
            id: 5_000_000_000,
            access_hash: 9,
            file_reference: crate::tl::primitives::TlBytes(vec![1, 2]),
        }
        .into();
        let request = edit_story_options_request(
            self_peer(),
            97,
            EditStoryOptions {
                media_areas: Some(vec![]),
                caption: Some(String::new()),
                music: Some(music.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::StoriesEditStory::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.caption.as_deref(), Some(""));
        assert_eq!(decoded.entities, Some(vec![]));
        assert_eq!(decoded.media_areas, Some(vec![]));
        assert_eq!(decoded.music.as_deref(), Some(&music));
        assert_eq!(decoded.media, None);
        assert_eq!(decoded.privacy_rules, None);
        let rules = vec![ctor::InputPrivacyValueAllowContacts {}.into()];
        let request = edit_story_options_request(
            self_peer(),
            97,
            EditStoryOptions {
                media: Some(repost_media()),
                privacy_rules: Some(rules.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::StoriesEditStory::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.privacy_rules, Some(rules));
        assert_eq!(decoded.media.as_deref(), Some(&repost_media()));
        assert_eq!(decoded.caption, None);
        assert_eq!(decoded.entities, None);
    }

    #[test]
    fn story_edit_options_validate_formatting_and_reference_before_invocation() {
        for options in [
            EditStoryOptions {
                format: Some(TextFormat::Html),
                ..Default::default()
            },
            EditStoryOptions {
                caption: Some("text".into()),
                format: Some(TextFormat::Html),
                entities: Some(vec![]),
                ..Default::default()
            },
            EditStoryOptions {
                media: Some(types::ctor::InputMediaEmpty {}.into()),
                ..Default::default()
            },
        ] {
            assert!(edit_story_options_request(self_peer(), 97, options).is_err());
        }
        assert!(edit_story_options_request(self_peer(), 0, EditStoryOptions::default()).is_err());
    }

    fn round_trip(
        caption: Option<String>,
        entities: Option<Vec<types::MessageEntity>>,
    ) -> functions::StoriesEditStory {
        let request = edit_story_request(self_peer(), 97, None, caption, entities, None)
            .expect("valid edit-story request");
        let bytes = request.write_vec();
        let mut cursor = bytes.as_slice();
        let decoded = functions::StoriesEditStory::read_body(&mut cursor).expect("decode request");
        assert!(cursor.is_empty(), "all serialized bytes must be consumed");
        decoded
    }

    #[test]
    fn edit_story_request_round_trips_caption_and_entities_together() {
        let decoded = round_trip(Some("test caption".into()), Some(vec![entity()]));
        assert_eq!(decoded.id, 97);
        assert!(matches!(
            decoded.peer.as_ref(),
            types::InputPeer::InputPeerSelf(_)
        ));
        assert_eq!(decoded.caption.as_deref(), Some("test caption"));
        let entities = decoded.entities.expect("entities share caption flag");
        assert_eq!(entities.len(), 1);
        assert!(matches!(
            entities[0],
            types::MessageEntity::MessageEntityBold(_)
        ));
    }

    #[test]
    fn edit_story_request_defaults_missing_entities_when_caption_is_present() {
        for caption in ["caption", ""] {
            let decoded = round_trip(Some(caption.into()), None);
            assert_eq!(decoded.caption.as_deref(), Some(caption));
            assert_eq!(decoded.entities, Some(Vec::new()));
        }
    }

    #[test]
    fn edit_story_request_omits_caption_fields_when_caption_is_absent() {
        let decoded = round_trip(None, None);
        assert_eq!(decoded.caption, None);
        assert_eq!(decoded.entities, None);
    }

    #[test]
    fn edit_story_request_rejects_orphan_entities() {
        let err = edit_story_request(self_peer(), 97, None, None, Some(vec![entity()]), None)
            .expect_err("entities without caption must be rejected");
        assert!(matches!(
            err,
            ClientError::InvalidArgument("story entities require a caption")
        ));
    }
}
