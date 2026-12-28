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
use std::sync::Arc;
use std::time::Duration;

pub async fn get_sticker_set(
    client: Arc<Client>,
    stickerset: types::InputStickerSet,
) -> Result<types::MessagesStickerSet, ClientError> {
    client
        .invoke(
            &functions::MessagesGetStickerSet {
                stickerset: Box::new(stickerset),
                hash: 0,
            },
            Duration::from_secs(20),
        )
        .await
}

/// Fetch custom emoji sticker documents by Telegram document ID, as a user
/// or bot. This returns metadata in server response order without downloading
/// files. Pass up to 200 IDs; an empty list returns without making a request.
pub async fn get_custom_emoji_stickers(
    client: Arc<Client>,
    document_ids: Vec<i64>,
) -> Result<Vec<types::Document>, ClientError> {
    let Some(request) = custom_emoji_request(document_ids)? else {
        return Ok(Vec::new());
    };
    client
        .invoke_with_retry(
            &request,
            Duration::from_secs(20),
            crate::RetryPolicy::RetrySafe,
        )
        .await
}

fn custom_emoji_request(
    document_ids: Vec<i64>,
) -> Result<Option<functions::MessagesGetCustomEmojiDocuments>, ClientError> {
    if document_ids.len() > 200 {
        return Err(ClientError::InvalidArgument(
            "custom emoji lookup accepts at most 200 IDs",
        ));
    }
    Ok(
        (!document_ids.is_empty()).then_some(functions::MessagesGetCustomEmojiDocuments {
            document_id: document_ids,
        }),
    )
}

pub async fn create_sticker_set(
    client: Arc<Client>,
    user: types::InputUser,
    title: String,
    short_name: String,
    stickers: Vec<types::InputStickerSetItem>,
    masks: bool,
) -> Result<types::MessagesStickerSet, ClientError> {
    client
        .invoke(
            &functions::StickersCreateStickerSet {
                masks,
                emojis: false,
                text_color: false,
                user_id: Box::new(user),
                title,
                short_name,
                thumb: None,
                stickers,
                software: None,
            },
            Duration::from_secs(30),
        )
        .await
}

pub async fn add_sticker_to_set(
    client: Arc<Client>,
    stickerset: types::InputStickerSet,
    sticker: types::InputStickerSetItem,
) -> Result<types::MessagesStickerSet, ClientError> {
    client
        .invoke(
            &functions::StickersAddStickerToSet {
                stickerset: Box::new(stickerset),
                sticker: Box::new(sticker),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn remove_sticker_from_set(
    client: Arc<Client>,
    sticker: types::InputDocument,
) -> Result<types::MessagesStickerSet, ClientError> {
    client
        .invoke(
            &functions::StickersRemoveStickerFromSet {
                sticker: Box::new(sticker),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn change_sticker_position(
    client: Arc<Client>,
    sticker: types::InputDocument,
    position: i32,
) -> Result<types::MessagesStickerSet, ClientError> {
    client
        .invoke(
            &functions::StickersChangeStickerPosition {
                sticker: Box::new(sticker),
                position,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn delete_sticker_set(
    client: Arc<Client>,
    stickerset: types::InputStickerSet,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::StickersDeleteStickerSet {
                stickerset: Box::new(stickerset),
            },
            Duration::from_secs(20),
        )
        .await
}

pub fn sticker_set_item(
    document: types::InputDocument,
    emoji: String,
    keywords: Option<String>,
) -> types::InputStickerSetItem {
    types::InputStickerSetItem::InputStickerSetItem(types::ctor::InputStickerSetItem {
        document: Box::new(document),
        emoji,
        mask_coords: None,
        keywords,
    })
}

pub async fn change_sticker(
    client: Arc<Client>,
    sticker: types::InputDocument,
    emoji: Option<String>,
    keywords: Option<String>,
    mask_coords: Option<types::MaskCoords>,
) -> Result<types::MessagesStickerSet, ClientError> {
    client
        .invoke(
            &functions::StickersChangeSticker {
                sticker: Box::new(sticker),
                emoji,
                mask_coords: mask_coords.map(Box::new),
                keywords,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn rename_sticker_set(
    client: Arc<Client>,
    stickerset: types::InputStickerSet,
    title: impl Into<String>,
) -> Result<types::MessagesStickerSet, ClientError> {
    client
        .invoke(
            &functions::StickersRenameStickerSet {
                stickerset: Box::new(stickerset),
                title: title.into(),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn check_sticker_short_name(
    client: Arc<Client>,
    short_name: impl Into<String>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::StickersCheckShortName {
                short_name: short_name.into(),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn suggest_sticker_short_name(
    client: Arc<Client>,
    title: impl Into<String>,
) -> Result<types::StickersSuggestedShortName, ClientError> {
    client
        .invoke(
            &functions::StickersSuggestShortName {
                title: title.into(),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn set_sticker_set_thumb(
    client: Arc<Client>,
    stickerset: types::InputStickerSet,
    thumb: Option<types::InputDocument>,
    thumb_document_id: Option<i64>,
) -> Result<types::MessagesStickerSet, ClientError> {
    client
        .invoke(
            &functions::StickersSetStickerSetThumb {
                stickerset: Box::new(stickerset),
                thumb: thumb.map(Box::new),
                thumb_document_id,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn replace_sticker(
    client: Arc<Client>,
    sticker: types::InputDocument,
    new_sticker: types::InputStickerSetItem,
) -> Result<types::MessagesStickerSet, ClientError> {
    client
        .invoke(
            &functions::StickersReplaceSticker {
                sticker: Box::new(sticker),
                new_sticker: Box::new(new_sticker),
            },
            Duration::from_secs(20),
        )
        .await
}

/// List the account's saved GIFs without downloading them. Requires a user
/// session. Pass 0 for a full list, or reuse the returned hash to check for
/// changes. A `NotModified` result means the caller's cache is still current.
pub async fn get_saved_gifs(
    client: Arc<Client>,
    hash: i64,
) -> Result<types::MessagesSavedGifs, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "listing saved GIFs requires a user session",
        ));
    }
    client
        .invoke_with_retry(
            &functions::MessagesGetSavedGifs { hash },
            Duration::from_secs(20),
            crate::RetryPolicy::RetrySafe,
        )
        .await
}

/// Save or remove a received GIF document from a user session's saved list.
/// The original file reference is reused. If it has expired, fetch the
/// document again before retrying. Telegram checks animation eligibility.
pub async fn save_gif_from_document(
    client: Arc<Client>,
    document: &types::Document,
    unsave: bool,
) -> Result<bool, ClientError> {
    let input = gif_input_document(client.stored().is_bot, document)?;
    save_gif(client, input, unsave).await
}

fn gif_input_document(
    is_bot: bool,
    document: &types::Document,
) -> Result<types::InputDocument, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "saving GIFs requires a user session",
        ));
    }
    let types::Document::Document(document) = document else {
        return Err(ClientError::InvalidArgument(
            "saving a GIF requires a complete document",
        ));
    };
    Ok(types::ctor::InputDocument {
        id: document.id,
        access_hash: document.access_hash,
        file_reference: document.file_reference.clone(),
    }
    .into())
}

pub async fn save_gif(
    client: Arc<Client>,
    document: types::InputDocument,
    unsave: bool,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::MessagesSaveGif {
                id: Box::new(document),
                unsave,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn save_recent_sticker(
    client: Arc<Client>,
    document: types::InputDocument,
    unsave: bool,
    attached: bool,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::MessagesSaveRecentSticker {
                attached,
                id: Box::new(document),
                unsave,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn add_favorite_sticker(
    client: Arc<Client>,
    document: types::InputDocument,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::MessagesFaveSticker {
                id: Box::new(document),
                unfave: false,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn remove_favorite_sticker(
    client: Arc<Client>,
    document: types::InputDocument,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::MessagesFaveSticker {
                id: Box::new(document),
                unfave: true,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_faved_stickers(
    client: Arc<Client>,
    hash: i64,
) -> Result<types::MessagesFavedStickers, ClientError> {
    client
        .invoke(
            &functions::MessagesGetFavedStickers { hash },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_recent_stickers(
    client: Arc<Client>,
    hash: i64,
    attached: bool,
) -> Result<types::MessagesRecentStickers, ClientError> {
    client
        .invoke(
            &functions::MessagesGetRecentStickers { attached, hash },
            Duration::from_secs(20),
        )
        .await
}

pub async fn clear_recent_stickers(
    client: Arc<Client>,
    attached: bool,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::MessagesClearRecentStickers { attached },
            Duration::from_secs(20),
        )
        .await
}

#[allow(clippy::too_many_arguments)]
pub async fn search_stickers(
    client: Arc<Client>,
    query: impl Into<String>,
    emoticon: impl Into<String>,
    lang_code: Vec<String>,
    offset: i32,
    limit: i32,
    hash: i64,
    emojis: bool,
) -> Result<types::MessagesFoundStickers, ClientError> {
    client
        .invoke(
            &functions::MessagesSearchStickers {
                emojis,
                q: query.into(),
                emoticon: emoticon.into(),
                lang_code,
                offset,
                limit,
                hash,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_stickers_by_emoticon(
    client: Arc<Client>,
    emoticon: impl Into<String>,
    hash: i64,
) -> Result<types::MessagesStickers, ClientError> {
    client
        .invoke(
            &functions::MessagesGetStickers {
                emoticon: emoticon.into(),
                hash,
            },
            Duration::from_secs(20),
        )
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_emoji_lookup_preserves_full_width_ids_and_batch_boundary() {
        use crate::tl::{TlRead, TlWrite};
        let ids = vec![9_000_000_001, -9_000_000_002, 9_000_000_001];
        let bytes = custom_emoji_request(ids.clone())
            .unwrap()
            .unwrap()
            .write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesGetCustomEmojiDocuments::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.document_id, ids);
        assert!(custom_emoji_request(vec![]).unwrap().is_none());
        assert!(custom_emoji_request(vec![1; 200]).unwrap().is_some());
        assert!(custom_emoji_request(vec![1; 201]).is_err());
    }

    #[test]
    fn gif_save_preserves_document_reference_without_interpreting_its_ids() {
        use crate::tl::{TlRead, TlWrite};
        use types::ctor;
        let doc: types::Document = ctor::Document {
            id: 9_000_000_001,
            access_hash: -2_000_000_001,
            file_reference: crate::tl::primitives::TlBytes(vec![0xff, 0, 0x80]),
            date: 100,
            mime_type: "video/mp4".into(),
            size: 8,
            thumbs: None,
            video_thumbs: None,
            dc_id: 2,
            attributes: vec![ctor::DocumentAttributeAnimated {}.into()],
        }
        .into();
        for unsave in [false, true] {
            let request = functions::MessagesSaveGif {
                id: Box::new(gif_input_document(false, &doc).unwrap()),
                unsave,
            };
            let encoded = request.write_vec();
            let mut bytes = encoded.as_slice();
            let decoded = functions::MessagesSaveGif::read_body(&mut bytes).unwrap();
            assert!(bytes.is_empty());
            assert_eq!(decoded.unsave, unsave);
            let types::InputDocument::InputDocument(value) = *decoded.id else {
                panic!("expected concrete document")
            };
            assert_eq!(
                (value.id, value.access_hash, value.file_reference.0),
                (9_000_000_001, -2_000_000_001, vec![0xff, 0, 0x80])
            );
        }
        assert!(gif_input_document(true, &doc).is_err());
        assert!(gif_input_document(false, &ctor::DocumentEmpty { id: 9 }.into()).is_err());
    }
}
