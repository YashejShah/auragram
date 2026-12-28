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

use crate::entities::{
    ParsedText, parse_html, parse_markdown, parse_pyroblack_markdown, parse_pyroblack_mixed,
};
use crate::storage::PeerKind;
use crate::tl::generated::{functions, types};
use crate::{Client, ClientError};
use std::collections::{HashMap, hash_map::Entry};
use std::future::Future;
use std::time::Duration;

/// Formatting dialect for the opt-in send and edit helpers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TextFormat {
    /// Telegram HTML.
    Html,
    /// Auragram Markdown (`_italic_`, `__underline__`).
    Markdown,
    /// PyroBlack Markdown (`__italic__`, `--underline--`).
    PyroBlackMarkdown,
    /// Telegram HTML and PyroBlack Markdown in the same string.
    PyroBlackMixed,
}

impl TextFormat {
    fn parse(self, text: &str) -> ParsedText {
        match self {
            Self::Html => parse_html(text),
            Self::Markdown => parse_markdown(text),
            Self::PyroBlackMarkdown => parse_pyroblack_markdown(text),
            Self::PyroBlackMixed => parse_pyroblack_mixed(text),
        }
    }
}

pub(in crate::methods) async fn parse_and_resolve(
    client: &Client,
    text: &str,
    format: TextFormat,
) -> Result<ParsedText, ClientError> {
    resolve_mentions(client, format.parse(text)).await
}

fn mention_id(url: &str) -> Option<i64> {
    let digits = url.strip_prefix("tg://user?id=")?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|&id| id > 0)
}

async fn apply_mentions<F, Fut>(
    mut parsed: ParsedText,
    mut resolve: F,
) -> Result<ParsedText, ClientError>
where
    F: FnMut(i64) -> Fut,
    Fut: Future<Output = Result<Option<types::InputUser>, ClientError>>,
{
    if !parsed.entities.iter().any(|entity| {
        matches!(entity, types::MessageEntity::MessageEntityTextUrl(url) if mention_id(&url.url).is_some())
    }) {
        return Ok(parsed);
    }

    let mut mentions = HashMap::new();
    let mut entities = Vec::with_capacity(parsed.entities.len());
    for entity in parsed.entities {
        if let types::MessageEntity::MessageEntityTextUrl(url) = &entity {
            if let Some(id) = mention_id(&url.url) {
                let user = match mentions.entry(id) {
                    Entry::Occupied(entry) => entry.into_mut(),
                    Entry::Vacant(entry) => entry.insert(resolve(id).await?),
                };
                if let Some(user) = user {
                    entities.push(types::MessageEntity::InputMessageEntityMentionName(
                        types::ctor::InputMessageEntityMentionName {
                            offset: url.offset,
                            length: url.length,
                            user_id: Box::new(user.clone()),
                        },
                    ));
                }
                continue;
            }
        }
        entities.push(entity);
    }
    parsed.entities = entities;
    Ok(parsed)
}

pub(super) async fn resolve_mentions(
    client: &Client,
    parsed: ParsedText,
) -> Result<ParsedText, ClientError> {
    apply_mentions(parsed, |id| resolve_mention_user(client, id)).await
}

async fn resolve_mention_user(
    client: &Client,
    id: i64,
) -> Result<Option<types::InputUser>, ClientError> {
    if let Some(types::InputPeer::InputPeerUser(peer)) =
        client.input_peer_of_kind(PeerKind::User, id)
    {
        if peer.access_hash != 0 {
            return Ok(Some(types::InputUser::InputUser(types::ctor::InputUser {
                user_id: peer.user_id,
                access_hash: peer.access_hash,
            })));
        }
    }
    let response = client
        .invoke::<_, Vec<types::User>>(
            &functions::UsersGetUsers {
                id: vec![types::InputUser::InputUser(types::ctor::InputUser {
                    user_id: id,
                    access_hash: 0,
                })],
            },
            Duration::from_secs(20),
        )
        .await;
    let users = match response {
        Ok(users) => users,
        Err(err)
            if matches!(
                err.rpc_error(),
                Some((400, "PEER_ID_INVALID" | "USER_ID_INVALID"))
            ) =>
        {
            return Ok(None);
        }
        Err(err) => return Err(err),
    };
    for user in users {
        let types::User::User(value) = &user else {
            continue;
        };
        if value.id != id || value.deleted {
            continue;
        }
        if value.self_ {
            return Ok(Some(types::InputUser::InputUserSelf(
                types::ctor::InputUserSelf {},
            )));
        }
        if let Some(access_hash) = value.access_hash.filter(|hash| !value.min && *hash != 0) {
            client.cache_users(&[user]);
            return Ok(Some(types::InputUser::InputUser(types::ctor::InputUser {
                user_id: id,
                access_hash,
            })));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn resolves_repeated_mentions_once_and_preserves_utf16_spans_and_other_entities() {
        let parsed = parse_html(concat!(
            "\u{1f642}<a href='tg://user?id=42'><b>Tom</b></a> ",
            "<a href='tg://user?id=42'>T</a> <a href='https://example.com'>web</a>",
        ));
        let mut ids = Vec::new();
        let result = apply_mentions(parsed, |id| {
            ids.push(id);
            std::future::ready(Ok(Some(types::InputUser::InputUser(
                types::ctor::InputUser {
                    user_id: id,
                    access_hash: 99,
                },
            ))))
        })
        .await
        .unwrap();
        assert_eq!(ids, [42]);
        assert_eq!(result.text, "\u{1f642}Tom T web");
        assert!(matches!(result.entities.as_slice(), [
            types::MessageEntity::MessageEntityBold(bold),
            types::MessageEntity::InputMessageEntityMentionName(tom),
            types::MessageEntity::InputMessageEntityMentionName(t),
            types::MessageEntity::MessageEntityTextUrl(web),
        ] if bold.offset == 2 && tom.offset == 2 && tom.length == 3 && t.offset == 6 && t.length == 1
            && matches!(tom.user_id.as_ref(), types::InputUser::InputUser(user) if user.user_id == 42 && user.access_hash == 99)
            && tom.user_id == t.user_id && web.url == "https://example.com"));
    }

    #[tokio::test]
    async fn unresolved_mentions_keep_the_label_and_noncanonical_urls_stay_links() {
        let parsed = parse_markdown(
            "[Alice](tg://user?id=42) [Again](tg://user?id=42) [Other](tg://user?id=42&other=1)",
        );
        let mut lookups = 0;
        let result = apply_mentions(parsed, |id| {
            assert_eq!(id, 42);
            lookups += 1;
            std::future::ready(Ok(None))
        })
        .await
        .unwrap();
        assert_eq!(result.text, "Alice Again Other");
        assert_eq!(lookups, 1);
        assert!(
            matches!(result.entities.as_slice(), [types::MessageEntity::MessageEntityTextUrl(link)] if link.url == "tg://user?id=42&other=1")
        );
        for url in [
            "tg://user?id=0",
            "tg://user?id=-1",
            "tg://user?id=+1",
            "tg://user?id=9223372036854775808",
        ] {
            assert_eq!(mention_id(url), None);
        }
    }

    #[tokio::test]
    async fn mention_lookup_errors_are_not_suppressed() {
        let parsed = parse_markdown("[Alice](tg://user?id=42)");
        let result = apply_mentions(parsed, |_| {
            std::future::ready(Err(ClientError::Session(
                crate::mtproto::session::SessionError::Timeout,
            )))
        })
        .await;
        assert!(matches!(
            result,
            Err(ClientError::Session(
                crate::mtproto::session::SessionError::Timeout
            ))
        ));
    }

    #[test]
    fn text_format_routes_each_dialect_without_changing_delimiter_meanings() {
        use types::MessageEntity::*;
        let legacy = TextFormat::Markdown.parse("__one__");
        let pyro = TextFormat::PyroBlackMarkdown.parse("__one__");
        assert_eq!(legacy.text, "one");
        assert_eq!(pyro.text, "one");
        assert!(matches!(
            legacy.entities.as_slice(),
            [MessageEntityUnderline(_)]
        ));
        assert!(matches!(pyro.entities.as_slice(), [MessageEntityItalic(_)]));
        let html = TextFormat::Html.parse("<b>__one__</b>");
        let mixed = TextFormat::PyroBlackMixed.parse("<b>__one__</b>");
        assert_eq!(html.text, "__one__");
        assert_eq!(mixed.text, "one");
        assert!(matches!(html.entities.as_slice(), [MessageEntityBold(_)]));
        assert!(matches!(
            mixed.entities.as_slice(),
            [MessageEntityItalic(_), MessageEntityBold(_)]
        ));
    }

    #[tokio::test]
    async fn mixed_dialect_resolves_html_and_markdown_mentions_together() {
        use types::MessageEntity::*;
        let parsed = TextFormat::PyroBlackMixed.parse(concat!(
            "\u{1f642}<a href='tg://user?id=42'>__Tom__</a>",
            " [T](tg://user?id=42)"
        ));
        let mut lookups = Vec::new();
        let resolved = apply_mentions(parsed, |id| {
            lookups.push(id);
            std::future::ready(Ok(Some(
                types::ctor::InputUser {
                    user_id: id,
                    access_hash: 7,
                }
                .into(),
            )))
        })
        .await
        .unwrap();
        assert_eq!(lookups, [42]);
        assert_eq!(resolved.text, "\u{1f642}Tom T");
        assert!(matches!(
            resolved.entities.as_slice(),
            [MessageEntityItalic(style), InputMessageEntityMentionName(first), InputMessageEntityMentionName(second)]
            if (style.offset, style.length) == (2, 3)
                && (first.offset, first.length) == (2, 3)
                && (second.offset, second.length) == (6, 1)
                && first.user_id == second.user_id
        ));
    }
}
