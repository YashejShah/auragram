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
use crate::tl::generated::{functions, types};
use md5::{Digest, Md5};
use std::sync::Arc;
use std::time::Duration;

pub async fn update_profile_photo(
    client: Arc<Client>,
    photo: types::InputPhoto,
    fallback: bool,
) -> Result<types::PhotosPhoto, ClientError> {
    client
        .invoke(
            &functions::PhotosUpdateProfilePhoto {
                fallback,
                bot: None,
                id: Box::new(photo),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn upload_profile_photo_file(
    client: Arc<Client>,
    file: types::InputFile,
    fallback: bool,
) -> Result<types::PhotosPhoto, ClientError> {
    client
        .invoke(
            &functions::PhotosUploadProfilePhoto {
                fallback,
                bot: None,
                file: Some(Box::new(file)),
                video: None,
                video_start_ts: None,
                video_emoji_markup: None,
            },
            Duration::from_secs(25),
        )
        .await
}

pub async fn delete_profile_photos(
    client: Arc<Client>,
    photos: Vec<types::InputPhoto>,
) -> Result<Vec<i64>, ClientError> {
    client
        .invoke(
            &functions::PhotosDeletePhotos { id: photos },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_user_photos(
    client: Arc<Client>,
    user: types::InputUser,
    offset: i32,
    max_id: i64,
    limit: i32,
) -> Result<types::PhotosPhotos, ClientError> {
    let response = client
        .invoke(
            &functions::PhotosGetUserPhotos {
                user_id: Box::new(user),
                offset,
                max_id,
                limit,
            },
            Duration::from_secs(20),
        )
        .await?;
    cache_photo_users(&client, &response);
    Ok(response)
}

fn cache_photo_users(client: &Client, response: &types::PhotosPhotos) {
    match response {
        types::PhotosPhotos::PhotosPhotos(value) => client.cache_users(&value.users),
        types::PhotosPhotos::PhotosPhotosSlice(value) => client.cache_users(&value.users),
    }
}

fn validate_photo_user(user: &types::InputUser) -> Result<(), ClientError> {
    if matches!(user, types::InputUser::InputUserEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "photo history requires a concrete user",
        ));
    }
    Ok(())
}

async fn fetch_user_photo_page(
    client: &Client,
    user: &types::InputUser,
    offset: i32,
    limit: i32,
) -> Result<types::PhotosPhotos, ClientError> {
    let response = client
        .invoke_with_retry(
            &functions::PhotosGetUserPhotos {
                user_id: Box::new(user.clone()),
                offset,
                max_id: 0,
                limit,
            },
            Duration::from_secs(20),
            crate::RetryPolicy::RetrySafe,
        )
        .await?;
    cache_photo_users(client, &response);
    Ok(response)
}

/// Return Telegram's reported number of user profile photos with one request.
/// This counts the history visible to the current session.
pub async fn get_user_photos_count(
    client: Arc<Client>,
    user: types::InputUser,
) -> Result<usize, ClientError> {
    validate_photo_user(&user)?;
    match fetch_user_photo_page(&client, &user, 0, 1).await? {
        types::PhotosPhotos::PhotosPhotos(value) => Ok(value.photos.len()),
        types::PhotosPhotos::PhotosPhotosSlice(value) => {
            usize::try_from(value.count).map_err(|_| ClientError::UnexpectedResponse)
        }
    }
}

/// Lazily fetch raw profile photo pages for one resolved user.
/// Photos and user metadata are kept intact, including video variants. Pages
/// can overlap if the history changes. An unusable continuation is reported
/// on the call after the last fetched page is returned.
pub struct UserPhotoPager {
    client: Arc<Client>,
    user: types::InputUser,
    page_size: i32,
    cursor: UserPhotoCursor,
}

#[derive(Default)]
struct UserPhotoCursor {
    offset: i32,
    last_ids: Vec<i64>,
    done: bool,
    stalled: bool,
}

impl UserPhotoCursor {
    fn accept(&mut self, response: &types::PhotosPhotos) {
        let photos = match response {
            types::PhotosPhotos::PhotosPhotos(_) => {
                self.done = true;
                return;
            }
            types::PhotosPhotos::PhotosPhotosSlice(value) => &value.photos,
        };
        if photos.is_empty() {
            self.done = true;
            return;
        }
        let ids: Vec<_> = photos
            .iter()
            .map(|photo| match photo {
                types::Photo::Photo(photo) => photo.id,
                types::Photo::PhotoEmpty(photo) => photo.id,
            })
            .collect();
        let next = i32::try_from(ids.len())
            .ok()
            .and_then(|len| self.offset.checked_add(len));
        if let Some(offset) = next.filter(|_| ids != self.last_ids) {
            self.offset = offset;
            self.last_ids = ids;
        } else {
            self.stalled = true;
        }
    }
}

impl UserPhotoPager {
    /// Create a pager without invoking Telegram. `page_size` must be in `1..=100`.
    pub fn new(
        client: Arc<Client>,
        user: types::InputUser,
        page_size: i32,
    ) -> Result<Self, ClientError> {
        validate_photo_user(&user)?;
        if !(1..=100).contains(&page_size) {
            return Err(ClientError::InvalidArgument(
                "photo page size must be 1..=100",
            ));
        }
        Ok(Self {
            client,
            user,
            page_size,
            cursor: UserPhotoCursor::default(),
        })
    }

    /// Fetch the next raw page, or `None` after the terminal page.
    pub async fn next_page(&mut self) -> Result<Option<types::PhotosPhotos>, ClientError> {
        if self.cursor.stalled {
            return Err(ClientError::UnexpectedResponse);
        }
        if self.cursor.done {
            return Ok(None);
        }
        let page =
            fetch_user_photo_page(&self.client, &self.user, self.cursor.offset, self.page_size)
                .await?;
        self.cursor.accept(&page);
        Ok(Some(page))
    }
}

#[derive(Clone, Copy)]
enum ChatPhotoTarget {
    Basic(i64),
    Channel(i64),
}

fn chat_photo_target(peer: &types::InputPeer) -> Result<ChatPhotoTarget, ClientError> {
    match peer {
        types::InputPeer::InputPeerChat(value) if value.chat_id > 0 => {
            Ok(ChatPhotoTarget::Basic(value.chat_id))
        }
        types::InputPeer::InputPeerChannel(value) if value.channel_id > 0 => {
            Ok(ChatPhotoTarget::Channel(value.channel_id))
        }
        types::InputPeer::InputPeerChannelFromMessage(value) if value.channel_id > 0 => {
            Ok(ChatPhotoTarget::Channel(value.channel_id))
        }
        _ => Err(ClientError::InvalidArgument(
            "chat photos require a basic group, supergroup, or channel",
        )),
    }
}

enum ChatPhotoWriteRequest {
    Basic(functions::MessagesEditChatPhoto),
    Channel(functions::ChannelsEditPhoto),
}

fn chat_photo_write_request(
    peer: &types::InputPeer,
    photo: types::InputChatPhoto,
    allow_empty: bool,
) -> Result<ChatPhotoWriteRequest, ClientError> {
    validate_chat_photo_write(&photo, allow_empty)?;
    match peer {
        types::InputPeer::InputPeerChat(value) if value.chat_id > 0 => Ok(
            ChatPhotoWriteRequest::Basic(functions::MessagesEditChatPhoto {
                chat_id: value.chat_id,
                photo: Box::new(photo),
            }),
        ),
        types::InputPeer::InputPeerChannel(_)
        | types::InputPeer::InputPeerChannelFromMessage(_) => {
            let channel = crate::methods::chats::channels::input_channel_from_peer(peer).ok_or(
                ClientError::InvalidArgument("chat photo changes require a channel reference"),
            )?;
            Ok(ChatPhotoWriteRequest::Channel(
                functions::ChannelsEditPhoto {
                    channel: Box::new(channel),
                    photo: Box::new(photo),
                },
            ))
        }
        _ => Err(ClientError::InvalidArgument(
            "chat photo changes require a basic group, supergroup, or channel",
        )),
    }
}

fn validate_chat_photo_write(
    photo: &types::InputChatPhoto,
    allow_empty: bool,
) -> Result<(), ClientError> {
    match photo {
        types::InputChatPhoto::InputChatPhotoEmpty(_) if allow_empty => Ok(()),
        types::InputChatPhoto::InputChatPhotoEmpty(_) => Err(ClientError::InvalidArgument(
            "use delete_chat_photo to remove a chat photo",
        )),
        types::InputChatPhoto::InputChatPhoto(photo)
            if matches!(photo.id.as_ref(), types::InputPhoto::InputPhotoEmpty(_)) =>
        {
            Err(ClientError::InvalidArgument(
                "an existing chat photo requires a concrete photo reference",
            ))
        }
        types::InputChatPhoto::InputChatPhoto(_) => Ok(()),
        types::InputChatPhoto::InputChatUploadedPhoto(uploaded) => {
            let sources = usize::from(uploaded.file.is_some())
                + usize::from(uploaded.video.is_some())
                + usize::from(uploaded.video_emoji_markup.is_some());
            if sources != 1 {
                return Err(ClientError::InvalidArgument(
                    "choose exactly one chat photo file, video, or sticker markup",
                ));
            }
            if uploaded.video_start_ts.is_some()
                && uploaded.video.is_none()
                && uploaded.video_emoji_markup.is_none()
            {
                return Err(ClientError::InvalidArgument(
                    "chat photo start timestamps require video or sticker markup",
                ));
            }
            Ok(())
        }
    }
}

async fn invoke_chat_photo_write(
    client: Arc<Client>,
    request: ChatPhotoWriteRequest,
) -> Result<types::Updates, ClientError> {
    match request {
        ChatPhotoWriteRequest::Basic(request) => {
            client
                .invoke_with_retry(&request, Duration::from_secs(25), crate::RetryPolicy::Never)
                .await
        }
        ChatPhotoWriteRequest::Channel(request) => {
            client
                .invoke_with_retry(&request, Duration::from_secs(25), crate::RetryPolicy::Never)
                .await
        }
    }
}

/// Set the photo of a basic group, supergroup, or channel. Users and bots can
/// use this method; Telegram enforces administrator rights. Pass an existing
/// `InputChatPhoto` reference or a correctly shaped uploaded-photo constructor.
/// Use [`delete_chat_photo`] to remove the photo.
pub async fn set_chat_photo(
    client: Arc<Client>,
    peer: types::InputPeer,
    photo: types::InputChatPhoto,
) -> Result<types::Updates, ClientError> {
    let request = chat_photo_write_request(&peer, photo, false)?;
    invoke_chat_photo_write(client, request).await
}

/// Remove the photo of a basic group, supergroup, or channel. Telegram returns
/// the raw update envelope and enforces administrator rights. This does not
/// delete photo-change service messages from history.
pub async fn delete_chat_photo(
    client: Arc<Client>,
    peer: types::InputPeer,
) -> Result<types::Updates, ClientError> {
    let photo = types::ctor::InputChatPhotoEmpty {}.into();
    let request = chat_photo_write_request(&peer, photo, true)?;
    invoke_chat_photo_write(client, request).await
}

/// Fetch the current photo of a basic group, supergroup, or channel.
/// `None` means Telegram did not return a photo. The raw photo also retains
/// any video sizes. This does not search message history.
pub async fn get_current_chat_photo(
    client: Arc<Client>,
    peer: &types::InputPeer,
) -> Result<Option<types::Photo>, ClientError> {
    use crate::methods::chats::channels;
    let target = chat_photo_target(peer)?;
    let types::MessagesChatFull::MessagesChatFull(page) = match target {
        ChatPhotoTarget::Basic(id) => channels::get_full_basic_chat(client.clone(), id).await?,
        ChatPhotoTarget::Channel(_) => {
            let channel = channels::input_channel_from_peer(peer).ok_or(
                ClientError::InvalidArgument("chat photo lookup requires a channel reference"),
            )?;
            channels::get_full_channel(client.clone(), channel).await?
        }
    };
    let photo = chat_full_photo(target, *page.full_chat)?;
    client.cache_users(&page.users);
    client.cache_chats(&page.chats);
    Ok(photo)
}

fn chat_full_photo(
    target: ChatPhotoTarget,
    full: types::ChatFull,
) -> Result<Option<types::Photo>, ClientError> {
    let photo = match (target, full) {
        (ChatPhotoTarget::Basic(id), types::ChatFull::ChatFull(value)) if value.id == id => {
            value.chat_photo
        }
        (ChatPhotoTarget::Channel(id), types::ChatFull::ChannelFull(value)) if value.id == id => {
            Some(value.chat_photo)
        }
        _ => return Err(ClientError::UnexpectedResponse),
    };
    Ok(photo
        .map(|photo| *photo)
        .filter(|photo| matches!(photo, types::Photo::Photo(_))))
}

/// Browse a group or channel's current photo, then older photo-change events.
/// Bots only get the current photo; history search requires a user session.
/// The raw photos retain video variants. Photo removals and history entries
/// matching the current photo are skipped; other historical repeats remain.
pub struct ChatPhotoHistory {
    client: Arc<Client>,
    peer: types::InputPeer,
    current_loaded: bool,
    current_id: Option<i64>,
    search: Option<crate::methods::messages::ChatSearchPager>,
    pending: std::collections::VecDeque<types::Message>,
}

impl ChatPhotoHistory {
    /// Construct a lazy history with a search page size of 1..=100.
    pub fn new(
        client: Arc<Client>,
        peer: types::InputPeer,
        page_size: i32,
    ) -> Result<Self, ClientError> {
        use crate::methods::messages::{ChatSearchOptions, ChatSearchPager};
        chat_photo_target(&peer)?;
        if !(1..=100).contains(&page_size) {
            return Err(ClientError::InvalidArgument(
                "photo page size must be 1..=100",
            ));
        }
        let search = if client.stored().is_bot {
            None
        } else {
            let options = ChatSearchOptions {
                filter: types::ctor::InputMessagesFilterChatPhotos {}.into(),
                ..ChatSearchOptions::default()
            };
            Some(ChatSearchPager::new(
                client.clone(),
                peer.clone(),
                options,
                page_size,
            )?)
        };
        Ok(Self {
            client,
            peer,
            current_loaded: false,
            current_id: None,
            search,
            pending: Default::default(),
        })
    }

    /// Return the next photo, or `None` when the available history is exhausted.
    pub async fn next(&mut self) -> Result<Option<types::Photo>, ClientError> {
        if !self.current_loaded {
            let photo = get_current_chat_photo(self.client.clone(), &self.peer).await?;
            self.current_loaded = true;
            if let Some(types::Photo::Photo(value)) = photo.as_ref() {
                self.current_id = Some(value.id);
                return Ok(photo);
            }
        }
        loop {
            while let Some(message) = self.pending.pop_front() {
                if let Some(photo) = historical_chat_photo(message, self.current_id) {
                    return Ok(Some(photo));
                }
            }
            let Some(search) = self.search.as_mut() else {
                return Ok(None);
            };
            let Some(page) = search.next_page().await? else {
                return Ok(None);
            };
            self.pending = crate::methods::messages::messages_from_response(page).into();
        }
    }
}

fn historical_chat_photo(message: types::Message, current_id: Option<i64>) -> Option<types::Photo> {
    let types::Message::MessageService(message) = message else {
        return None;
    };
    let types::MessageAction::MessageActionChatEditPhoto(action) = *message.action else {
        return None;
    };
    match *action.photo {
        types::Photo::Photo(photo) if Some(photo.id) != current_id => Some(photo.into()),
        _ => None,
    }
}

/// Get Telegram's count of chat-photo change messages in a group or channel.
/// Requires a user session. The raw counter retains its `inexact` flag; this
/// is not a count of unique photos or a guarantee of a current photo.
pub async fn get_chat_photo_changes_count(
    client: Arc<Client>,
    peer: types::InputPeer,
) -> Result<types::MessagesSearchCounter, ClientError> {
    chat_photo_target(&peer)?;
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "chat photo counters require a user session",
        ));
    }
    let counters: Vec<types::MessagesSearchCounter> = client
        .invoke_with_retry(
            &functions::MessagesGetSearchCounters {
                peer: Box::new(peer),
                saved_peer_id: None,
                top_msg_id: None,
                filters: vec![types::ctor::InputMessagesFilterChatPhotos {}.into()],
            },
            Duration::from_secs(20),
            crate::RetryPolicy::RetrySafe,
        )
        .await?;
    chat_photo_counter(counters)
}

fn chat_photo_counter(
    counters: Vec<types::MessagesSearchCounter>,
) -> Result<types::MessagesSearchCounter, ClientError> {
    counters
        .into_iter()
        .find(|counter| {
            let types::MessagesSearchCounter::MessagesSearchCounter(value) = counter;
            value.count >= 0
                && matches!(
                    value.filter.as_ref(),
                    types::MessagesFilter::InputMessagesFilterChatPhotos(_)
                )
        })
        .ok_or(ClientError::UnexpectedResponse)
}

fn small_file_parts(len: usize) -> Result<i32, ClientError> {
    if len == 0 || len > 10 * 1024 * 1024 {
        return Err(ClientError::InvalidArgument(
            "small upload size must be between 1 byte and 10 MiB",
        ));
    }
    Ok(len.div_ceil(crate::transfers::UPLOAD_PART_SIZE) as i32)
}

/// Upload a small file part-wise and return the `InputFile` handle —
/// the profile-photo upload path.
pub async fn upload_small_file(
    client: Arc<Client>,
    data: Vec<u8>,
    name: &str,
) -> Result<types::InputFile, ClientError> {
    let total_parts = small_file_parts(data.len())?;
    let file_id = rand::random::<i64>();
    let md5_checksum = hex::encode(Md5::digest(&data));
    for (index, chunk) in data.chunks(crate::transfers::UPLOAD_PART_SIZE).enumerate() {
        let ok: bool = client
            .invoke(
                &functions::UploadSaveFilePart {
                    file_id,
                    file_part: index as i32,
                    bytes: crate::tl::primitives::TlBytes(chunk.to_vec()),
                },
                Duration::from_secs(20),
            )
            .await?;
        if !ok {
            return Err(ClientError::UnexpectedResponse);
        }
    }
    Ok(types::InputFile::InputFile(types::ctor::InputFile {
        id: file_id,
        parts: total_parts,
        name: name.to_string(),
        md5_checksum,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn photo_event(action: types::MessageAction) -> types::Message {
        use types::ctor;
        ctor::MessageService {
            out: false,
            mentioned: false,
            media_unread: false,
            reactions_are_possible: false,
            silent: false,
            post: false,
            legacy: false,
            id: 14,
            from_id: None,
            peer_id: Box::new(ctor::PeerChat { chat_id: 70 }.into()),
            saved_peer_id: None,
            reply_to: None,
            date: 100,
            action: Box::new(action),
            reactions: None,
            ttl_period: None,
        }
        .into()
    }

    #[test]
    fn chat_photo_write_routes_basic_groups_and_channels_on_their_methods() {
        use crate::tl::{TlRead, TlWrite};
        use types::ctor;
        let input_photo: types::InputPhoto = ctor::InputPhoto {
            id: 91,
            access_hash: -19,
            file_reference: crate::tl::primitives::TlBytes(vec![1, 2, 3]),
        }
        .into();
        let photo: types::InputChatPhoto = ctor::InputChatPhoto {
            id: Box::new(input_photo),
        }
        .into();

        let basic: types::InputPeer = ctor::InputPeerChat { chat_id: 81 }.into();
        let ChatPhotoWriteRequest::Basic(request) =
            chat_photo_write_request(&basic, photo.clone(), false).unwrap()
        else {
            panic!("basic groups must use messages.editChatPhoto");
        };
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesEditChatPhoto::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.chat_id, 81);
        assert_eq!(*decoded.photo, photo);

        let channel_peer: types::InputPeer = ctor::InputPeerChannelFromMessage {
            peer: Box::new(ctor::InputPeerChat { chat_id: 11 }.into()),
            msg_id: 51,
            channel_id: 9_000_000_001,
        }
        .into();
        let ChatPhotoWriteRequest::Channel(request) =
            chat_photo_write_request(&channel_peer, photo.clone(), false).unwrap()
        else {
            panic!("channels must use channels.editPhoto");
        };
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::ChannelsEditPhoto::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        let expected_channel: types::InputChannel = ctor::InputChannelFromMessage {
            peer: Box::new(ctor::InputPeerChat { chat_id: 11 }.into()),
            msg_id: 51,
            channel_id: 9_000_000_001,
        }
        .into();
        assert_eq!(*decoded.channel, expected_channel);
        assert_eq!(*decoded.photo, photo);
    }

    #[test]
    fn chat_photo_write_enforces_constructor_shape_and_delete_explicitness() {
        use types::ctor;
        let peer: types::InputPeer = ctor::InputPeerChat { chat_id: 81 }.into();
        let file = || -> types::InputFile {
            ctor::InputFile {
                id: 7,
                parts: 1,
                name: "photo.jpg".into(),
                md5_checksum: String::new(),
            }
            .into()
        };
        fn uploaded(
            photo_file: Option<types::InputFile>,
            video: Option<types::InputFile>,
            start: Option<f64>,
        ) -> types::InputChatPhoto {
            ctor::InputChatUploadedPhoto {
                file: photo_file.map(Box::new),
                video: video.map(Box::new),
                video_start_ts: start,
                video_emoji_markup: None,
            }
            .into()
        }
        assert!(chat_photo_write_request(&peer, uploaded(Some(file()), None, None), false).is_ok());
        assert!(
            chat_photo_write_request(&peer, uploaded(None, Some(file()), Some(0.5)), false).is_ok()
        );
        assert!(
            chat_photo_write_request(&peer, uploaded(Some(file()), Some(file()), None), false)
                .is_err()
        );
        assert!(chat_photo_write_request(&peer, uploaded(None, None, None), false).is_err());
        assert!(
            chat_photo_write_request(&peer, uploaded(Some(file()), None, Some(0.5)), false)
                .is_err()
        );
        assert!(
            chat_photo_write_request(&peer, ctor::InputChatPhotoEmpty {}.into(), false).is_err()
        );
        assert!(chat_photo_write_request(&peer, ctor::InputChatPhotoEmpty {}.into(), true).is_ok());
        let empty_photo: types::InputChatPhoto = ctor::InputChatPhoto {
            id: Box::new(ctor::InputPhotoEmpty {}.into()),
        }
        .into();
        assert!(chat_photo_write_request(&peer, empty_photo, false).is_err());
        let user: types::InputPeer = ctor::InputPeerUser {
            user_id: 4_000_000_001,
            access_hash: -4,
        }
        .into();
        assert!(
            chat_photo_write_request(&user, uploaded(Some(file()), None, None), false).is_err()
        );
    }

    #[test]
    fn chat_photo_history_skips_current_photo_removals_and_empty_entries() {
        use types::ctor;
        let original: types::Photo = ctor::Photo {
            has_stickers: false,
            id: 17,
            access_hash: 7,
            file_reference: crate::tl::primitives::TlBytes(vec![1]),
            date: 100,
            sizes: vec![],
            video_sizes: Some(vec![]),
            dc_id: 2,
        }
        .into();
        let edited = |photo| {
            photo_event(
                ctor::MessageActionChatEditPhoto {
                    photo: Box::new(photo),
                }
                .into(),
            )
        };
        assert!(historical_chat_photo(edited(original.clone()), Some(17)).is_none());
        assert_eq!(
            historical_chat_photo(edited(original.clone()), Some(18)),
            Some(original)
        );
        assert!(historical_chat_photo(edited(ctor::PhotoEmpty { id: 19 }.into()), None).is_none());
        assert!(
            historical_chat_photo(
                photo_event(ctor::MessageActionChatDeletePhoto {}.into()),
                None
            )
            .is_none()
        );
    }

    #[test]
    fn photo_pages_advance_by_raw_length_and_report_repeated_slices() {
        let slice = |ids: &[i64]| -> types::PhotosPhotos {
            types::ctor::PhotosPhotosSlice {
                count: 100,
                photos: ids
                    .iter()
                    .map(|&id| types::ctor::PhotoEmpty { id }.into())
                    .collect(),
                users: vec![],
            }
            .into()
        };
        let mut cursor = UserPhotoCursor::default();
        cursor.accept(&slice(&[30, 29]));
        assert_eq!(cursor.offset, 2);
        assert!(!cursor.done);
        cursor.accept(&slice(&[27]));
        assert_eq!(cursor.offset, 3);
        cursor.accept(&slice(&[27]));
        assert!(cursor.stalled);
        let mut terminal = UserPhotoCursor::default();
        terminal.accept(&slice(&[]));
        assert!(terminal.done);
        let mut terminal = UserPhotoCursor::default();
        terminal.accept(
            &types::ctor::PhotosPhotos {
                photos: vec![types::ctor::PhotoEmpty { id: 4 }.into()],
                users: vec![],
            }
            .into(),
        );
        assert!(terminal.done);
    }

    #[test]
    fn photo_counter_preserves_exact_filter_and_inexact_metadata() {
        let counter =
            |filter: types::MessagesFilter, count, inexact| -> types::MessagesSearchCounter {
                types::ctor::MessagesSearchCounter {
                    filter: Box::new(filter),
                    count,
                    inexact,
                }
                .into()
            };
        let wrong = counter(types::ctor::InputMessagesFilterEmpty {}.into(), 200, false);
        let negative = counter(
            types::ctor::InputMessagesFilterChatPhotos {}.into(),
            -1,
            false,
        );
        let expected = counter(
            types::ctor::InputMessagesFilterChatPhotos {}.into(),
            9,
            true,
        );
        assert!(matches!(
            chat_photo_counter(vec![wrong.clone(), negative.clone()]),
            Err(ClientError::UnexpectedResponse)
        ));
        assert_eq!(
            chat_photo_counter(vec![wrong, negative, expected.clone()]).unwrap(),
            expected
        );
    }

    #[test]
    fn small_file_parts_validates_size_and_counts_shared_parts() {
        assert_eq!(small_file_parts(1).expect("one byte"), 1);
        assert_eq!(
            small_file_parts(crate::transfers::UPLOAD_PART_SIZE).expect("one exact part"),
            1
        );
        assert_eq!(
            small_file_parts(crate::transfers::UPLOAD_PART_SIZE + 1).expect("part boundary"),
            2
        );
        assert_eq!(small_file_parts(10 * 1024 * 1024).expect("10 MiB limit"), 20);
        assert!(matches!(small_file_parts(0), Err(ClientError::InvalidArgument(_))));
        assert!(matches!(
            small_file_parts(10 * 1024 * 1024 + 1),
            Err(ClientError::InvalidArgument(_))
        ));
    }
}
