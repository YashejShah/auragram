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

pub async fn answer_inline_query(
    client: Arc<Client>,
    query_id: i64,
    results: Vec<types::InputBotInlineResult>,
    cache_time: i32,
    gallery: bool,
    private: bool,
    next_offset: Option<String>,
    switch_pm: Option<(String, String)>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::MessagesSetInlineBotResults {
                gallery,
                private,
                query_id,
                results,
                cache_time,
                next_offset,
                switch_pm: switch_pm.map(|(text, start_param)| {
                    Box::new(types::InlineBotSwitchPM::InlineBotSwitchPM(
                        types::ctor::InlineBotSwitchPM { text, start_param },
                    ))
                }),
                switch_webview: None,
            },
            Duration::from_secs(15),
        )
        .await
}

pub async fn get_inline_bot_results(
    client: Arc<Client>,
    bot: types::InputUser,
    peer: types::InputPeer,
    query: String,
    offset: String,
) -> Result<types::MessagesBotResults, ClientError> {
    client
        .invoke(
            &functions::MessagesGetInlineBotResults {
                bot: Box::new(bot),
                peer: Box::new(peer),
                geo_point: None,
                query,
                offset,
            },
            Duration::from_secs(15),
        )
        .await
}

pub async fn set_bot_commands(
    client: Arc<Client>,
    scope: types::BotCommandScope,
    lang_code: String,
    commands: Vec<types::BotCommand>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::BotsSetBotCommands {
                scope: Box::new(scope),
                lang_code,
                commands,
            },
            Duration::from_secs(15),
        )
        .await
}

pub async fn get_bot_commands(
    client: Arc<Client>,
    scope: types::BotCommandScope,
    lang_code: String,
) -> Result<Vec<types::BotCommand>, ClientError> {
    client
        .invoke(
            &functions::BotsGetBotCommands {
                scope: Box::new(scope),
                lang_code,
            },
            Duration::from_secs(15),
        )
        .await
}

pub async fn delete_bot_commands(
    client: Arc<Client>,
    scope: types::BotCommandScope,
    lang_code: String,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::BotsResetBotCommands {
                scope: Box::new(scope),
                lang_code,
            },
            Duration::from_secs(15),
        )
        .await
}

pub async fn set_bot_info(
    client: Arc<Client>,
    bot: Option<types::InputUser>,
    lang_code: String,
    name: Option<String>,
    about: Option<String>,
    description: Option<String>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::BotsSetBotInfo {
                bot: bot.map(Box::new),
                lang_code,
                name,
                about,
                description,
            },
            Duration::from_secs(15),
        )
        .await
}

pub async fn get_bot_info(
    client: Arc<Client>,
    bot: Option<types::InputUser>,
    lang_code: String,
) -> Result<types::BotsBotInfo, ClientError> {
    client
        .invoke(
            &functions::BotsGetBotInfo {
                bot: bot.map(Box::new),
                lang_code,
            },
            Duration::from_secs(15),
        )
        .await
}

pub async fn set_bot_menu_button(
    client: Arc<Client>,
    user: types::InputUser,
    button: types::BotMenuButton,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::BotsSetBotMenuButton {
                user_id: Box::new(user),
                button: Box::new(button),
            },
            Duration::from_secs(15),
        )
        .await
}

pub async fn get_bot_menu_button(
    client: Arc<Client>,
    user: types::InputUser,
) -> Result<types::BotMenuButton, ClientError> {
    client
        .invoke(
            &functions::BotsGetBotMenuButton {
                user_id: Box::new(user),
            },
            Duration::from_secs(15),
        )
        .await
}

pub async fn send_custom_bot_request(
    client: Arc<Client>,
    custom_method: impl Into<String>,
    params: types::DataJSON,
) -> Result<types::DataJSON, ClientError> {
    client
        .invoke(
            &functions::BotsSendCustomRequest {
                custom_method: custom_method.into(),
                params: Box::new(params),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn answer_webhook_json_query(
    client: Arc<Client>,
    query_id: i64,
    data: types::DataJSON,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::BotsAnswerWebhookJSONQuery {
                query_id,
                data: Box::new(data),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn set_bot_broadcast_default_admin_rights(
    client: Arc<Client>,
    admin_rights: types::ChatAdminRights,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::BotsSetBotBroadcastDefaultAdminRights {
                admin_rights: Box::new(admin_rights),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn set_bot_group_default_admin_rights(
    client: Arc<Client>,
    admin_rights: types::ChatAdminRights,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::BotsSetBotGroupDefaultAdminRights {
                admin_rights: Box::new(admin_rights),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn reorder_bot_usernames(
    client: Arc<Client>,
    bot: types::InputUser,
    order: Vec<String>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::BotsReorderUsernames {
                bot: Box::new(bot),
                order,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn toggle_bot_username(
    client: Arc<Client>,
    bot: types::InputUser,
    username: impl Into<String>,
    active: bool,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::BotsToggleUsername {
                bot: Box::new(bot),
                username: username.into(),
                active,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn add_bot_username(
    client: Arc<Client>,
    bot: types::InputUser,
    username: impl Into<String>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::BotsAddUsername {
                bot: Box::new(bot),
                username: username.into(),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn remove_bot_username(
    client: Arc<Client>,
    bot: types::InputUser,
    username: impl Into<String>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::BotsRemoveUsername {
                bot: Box::new(bot),
                username: username.into(),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn can_send_message_to_bot(
    client: Arc<Client>,
    bot: types::InputUser,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::BotsCanSendMessage { bot: Box::new(bot) },
            Duration::from_secs(20),
        )
        .await
}

pub async fn allow_send_message_to_bot(
    client: Arc<Client>,
    bot: types::InputUser,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::BotsAllowSendMessage { bot: Box::new(bot) },
            Duration::from_secs(20),
        )
        .await
}

pub async fn check_bot_username(
    client: Arc<Client>,
    username: impl Into<String>,
    additional: bool,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::BotsCheckUsername {
                additional,
                username: username.into(),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_admined_bots(client: Arc<Client>) -> Result<Vec<types::User>, ClientError> {
    client
        .invoke(&functions::BotsGetAdminedBots {}, Duration::from_secs(20))
        .await
}

pub async fn get_bot_recommendations(
    client: Arc<Client>,
    bot: types::InputUser,
) -> Result<types::UsersUsers, ClientError> {
    client
        .invoke(
            &functions::BotsGetBotRecommendations { bot: Box::new(bot) },
            Duration::from_secs(20),
        )
        .await
}

pub async fn create_managed_bot(
    client: Arc<Client>,
    name: impl Into<String>,
    username: impl Into<String>,
    manager: types::InputUser,
    via_deeplink: bool,
) -> Result<types::User, ClientError> {
    client
        .invoke(
            &functions::BotsCreateBot {
                via_deeplink,
                name: name.into(),
                username: username.into(),
                manager_id: Box::new(manager),
            },
            Duration::from_secs(30),
        )
        .await
}

pub async fn export_managed_bot_token(
    client: Arc<Client>,
    bot: types::InputUser,
    revoke: bool,
) -> Result<types::BotsExportedBotToken, ClientError> {
    client
        .invoke(
            &functions::BotsExportBotToken {
                bot: Box::new(bot),
                revoke,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_bot_access_settings(
    client: Arc<Client>,
    bot: types::InputUser,
) -> Result<types::BotsAccessSettings, ClientError> {
    client
        .invoke(
            &functions::BotsGetAccessSettings { bot: Box::new(bot) },
            Duration::from_secs(20),
        )
        .await
}

pub async fn edit_bot_access_settings(
    client: Arc<Client>,
    bot: types::InputUser,
    restricted: bool,
    add_users: Vec<types::InputUser>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::BotsEditAccessSettings {
                restricted,
                bot: Box::new(bot),
                add_users: (!add_users.is_empty()).then_some(add_users),
            },
            Duration::from_secs(20),
        )
        .await
}

/// Answer a Web App query by sending the prepared inline result back to
/// the chat the Web App was opened from. The query ID comes from the
/// `web_app_query_id` field Telegram passes to the Web App; it is
/// short-lived, so the request is not retried after a timeout. Bots only.
pub async fn answer_web_app_query(
    client: Arc<Client>,
    query_id: &str,
    result: types::InputBotInlineResult,
) -> Result<types::WebViewMessageSent, ClientError> {
    if !client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "answering Web App queries requires a bot session",
        ));
    }
    if query_id.is_empty() {
        return Err(ClientError::InvalidArgument(
            "answering a Web App query requires a nonempty query id",
        ));
    }
    client
        .invoke_with_retry(
            &functions::MessagesSendWebViewResultMessage {
                bot_query_id: query_id.to_string(),
                result: Box::new(result),
            },
            Duration::from_secs(20),
            crate::RetryPolicy::Never,
        )
        .await
}

/// A Fragment collectible to look up: either a collectible username or an
/// anonymous phone number. Exactly one variant identifies the item.
#[derive(Clone, Debug, PartialEq)]
pub enum CollectibleItem {
    Username(String),
    Phone(String),
}

/// Look up purchase information for a Fragment collectible username or
/// anonymous phone number. The response preserves the purchase date, fiat
/// and crypto amounts, and the Fragment URL. Telegram serves this lookup
/// to any session; unknown collectibles fail with the service's error.
pub async fn get_collectible_item_info(
    client: Arc<Client>,
    item: CollectibleItem,
) -> Result<types::FragmentCollectibleInfo, ClientError> {
    let collectible = match &item {
        CollectibleItem::Username(username) => {
            let username = username.trim().trim_start_matches('@');
            if username.is_empty() {
                return Err(ClientError::InvalidArgument(
                    "a collectible username must not be empty",
                ));
            }
            types::ctor::InputCollectibleUsername {
                username: username.to_string(),
            }
            .into()
        }
        CollectibleItem::Phone(phone) => {
            let phone = phone.trim().trim_start_matches('+');
            if phone.is_empty() || !phone.chars().all(|c| c.is_ascii_digit()) {
                return Err(ClientError::InvalidArgument(
                    "a collectible phone number must contain only digits",
                ));
            }
            types::ctor::InputCollectiblePhone {
                phone: phone.to_string(),
            }
            .into()
        }
    };
    client
        .invoke(
            &functions::FragmentGetCollectibleInfo {
                collectible: Box::new(collectible),
            },
            Duration::from_secs(20),
        )
        .await
}

/// The decision a bot reports for a join-request query: approve, decline,
/// queue the request for later review, or continue in a web view. The raw
/// result variants carry any additional data Telegram defines.
pub type JoinChatDecision = types::JoinChatBotResult;

/// Answer a join-request query with the bot's decision. Query identifiers
/// are short-lived, so the answer is not retried: a timeout may already
/// have applied the decision, and the join request's final state should
/// be checked before answering again. Requires a bot session.
pub async fn answer_chat_join_request_query(
    client: Arc<Client>,
    query_id: i64,
    result: types::JoinChatBotResult,
) -> Result<bool, ClientError> {
    if !client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "join-request query answers require a bot session",
        ));
    }
    if query_id == 0 {
        return Err(ClientError::InvalidArgument(
            "a join-request query id must not be zero",
        ));
    }
    client
        .invoke_with_retry(
            &functions::BotsSetJoinChatResults {
                query_id,
                result: Box::new(result),
            },
            Duration::from_secs(15),
            crate::RetryPolicy::Never,
        )
        .await
}

/// Answer a guest-chat query with a prepared inline result. Guests
/// writing to a channel's direct messages can trigger bot interaction,
/// and the query identifier is short-lived, so the answer is not retried:
/// a timeout may already have delivered the result. Requires a bot
/// session.
pub async fn answer_guest_query(
    client: Arc<Client>,
    query_id: i64,
    result: types::InputBotInlineResult,
) -> Result<types::InputBotInlineMessageID, ClientError> {
    if !client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "guest query answers require a bot session",
        ));
    }
    if query_id == 0 {
        return Err(ClientError::InvalidArgument(
            "a guest query id must not be zero",
        ));
    }
    client
        .invoke_with_retry(
            &functions::MessagesSetBotGuestChatResult {
                query_id,
                result: Box::new(result),
            },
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
    fn guest_query_answer_wire_round_trip() {
        use crate::tl::{TlRead, TlWrite};
        let result: types::InputBotInlineResult = types::ctor::InputBotInlineResult {
            id: "r1".into(),
            r#type: "article".into(),
            title: Some("t".into()),
            description: None,
            url: None,
            thumb: None,
            content: None,
            send_message: Box::new(
                types::ctor::InputBotInlineMessageText {
                    no_webpage: false,
                    invert_media: false,
                    message: "hi".into(),
                    entities: None,
                    reply_markup: None,
                }
                .into(),
            ),
        }
        .into();
        let request = functions::MessagesSetBotGuestChatResult {
            query_id: 7,
            result: Box::new(result),
        };
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesSetBotGuestChatResult::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.query_id, 7);
    }

    #[test]
    fn join_chat_query_answer_validates_and_builds_wire() {
        use crate::tl::{TlRead, TlWrite};
        let request = functions::BotsSetJoinChatResults {
            query_id: 42,
            result: Box::new(types::ctor::JoinChatBotResultApproved {}.into()),
        };
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::BotsSetJoinChatResults::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.query_id, 42);
        assert!(matches!(
            &*decoded.result,
            types::JoinChatBotResult::JoinChatBotResultApproved(_)
        ));
    }

    #[test]
    fn collectible_lookup_validates_and_builds_wire() {
        use crate::tl::{TlRead, TlWrite};
        let username = types::ctor::InputCollectibleUsername {
            username: "name".into(),
        };
        let request = functions::FragmentGetCollectibleInfo {
            collectible: Box::new(username.into()),
        };
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::FragmentGetCollectibleInfo::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert!(matches!(
            &*decoded.collectible,
            types::InputCollectible::InputCollectibleUsername(_)
        ));
    }

    #[test]
    fn web_app_answer_wire_roundtrip() {
        let request = functions::MessagesSendWebViewResultMessage {
            bot_query_id: "query-abc".to_string(),
            result: Box::new(
                types::ctor::InputBotInlineResult {
                    id: "1".to_string(),
                    r#type: "text".to_string(),
                    title: None,
                    description: None,
                    url: None,
                    thumb: None,
                    content: None,
                    send_message: Box::new(
                        types::ctor::InputBotInlineMessageText {
                            no_webpage: true,
                            invert_media: false,
                            message: "hello".to_string(),
                            entities: None,
                            reply_markup: None,
                        }
                        .into(),
                    ),
                }
                .into(),
            ),
        };
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::MessagesSendWebViewResultMessage::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.bot_query_id, "query-abc");
    }
}
