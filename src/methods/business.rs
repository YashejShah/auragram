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
use std::sync::Arc;
use std::time::Duration;

pub async fn update_business_work_hours(
    client: Arc<Client>,
    hours: Option<types::BusinessWorkHours>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::AccountUpdateBusinessWorkHours {
                business_work_hours: hours.map(Box::new),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn update_business_location(
    client: Arc<Client>,
    address: Option<String>,
    geo_point: Option<types::InputGeoPoint>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::AccountUpdateBusinessLocation {
                geo_point: geo_point.map(Box::new),
                address,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn update_business_greeting_message(
    client: Arc<Client>,
    message: Option<types::InputBusinessGreetingMessage>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::AccountUpdateBusinessGreetingMessage {
                message: message.map(Box::new),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn update_business_away_message(
    client: Arc<Client>,
    message: Option<types::InputBusinessAwayMessage>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::AccountUpdateBusinessAwayMessage {
                message: message.map(Box::new),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn update_business_intro(
    client: Arc<Client>,
    intro: Option<types::InputBusinessIntro>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::AccountUpdateBusinessIntro {
                intro: intro.map(Box::new),
            },
            Duration::from_secs(20),
        )
        .await
}

/// Recover a bot's business connection when its connect update was missed.
/// Use later `UpdateBotBusinessConnect` updates for changes rather than
/// polling. The returned record retains its rights, disabled flag and DC ID.
pub async fn get_business_connection(
    client: Arc<Client>,
    connection_id: impl Into<String>,
) -> Result<types::BotBusinessConnection, ClientError> {
    let request = business_connection_request(client.stored().is_bot, connection_id.into())?;
    let response = client
        .invoke_with_retry(
            &request,
            Duration::from_secs(20),
            crate::RetryPolicy::RetrySafe,
        )
        .await?;
    let connection = business_connection_from_updates(&response, &request.connection_id)?;
    match &response {
        types::Updates::Updates(value) => {
            client.cache_users(&value.users);
            client.cache_chats(&value.chats);
        }
        types::Updates::UpdatesCombined(value) => {
            client.cache_users(&value.users);
            client.cache_chats(&value.chats);
        }
        _ => {}
    }
    Ok(connection)
}

fn business_connection_request(
    is_bot: bool,
    connection_id: String,
) -> Result<functions::AccountGetBotBusinessConnection, ClientError> {
    if !is_bot || connection_id.is_empty() {
        return Err(ClientError::InvalidArgument(
            "business connection recovery requires a bot session and a nonempty connection ID",
        ));
    }
    Ok(functions::AccountGetBotBusinessConnection { connection_id })
}

fn business_connection_from_updates(
    response: &types::Updates,
    connection_id: &str,
) -> Result<types::BotBusinessConnection, ClientError> {
    let updates = match response {
        types::Updates::Updates(value) => value.updates.as_slice(),
        types::Updates::UpdatesCombined(value) => value.updates.as_slice(),
        types::Updates::UpdateShort(value) => std::slice::from_ref(value.update.as_ref()),
        _ => &[],
    };
    let mut matches = updates.iter().filter_map(|update| {
        let types::Update::UpdateBotBusinessConnect(value) = update else {
            return None;
        };
        let types::BotBusinessConnection::BotBusinessConnection(connection) =
            value.connection.as_ref();
        (connection.connection_id == connection_id).then_some(value.connection.as_ref())
    });
    let connection = matches.next().ok_or(ClientError::UnexpectedResponse)?;
    if matches.next().is_some() {
        return Err(ClientError::UnexpectedResponse);
    }
    Ok(connection.clone())
}

pub async fn get_connected_bots(
    client: Arc<Client>,
) -> Result<types::AccountConnectedBots, ClientError> {
    client
        .invoke(
            &functions::AccountGetConnectedBots {},
            Duration::from_secs(20),
        )
        .await
}

pub async fn create_business_chat_link(
    client: Arc<Client>,
    link: types::InputBusinessChatLink,
) -> Result<types::BusinessChatLink, ClientError> {
    client
        .invoke(
            &functions::AccountCreateBusinessChatLink {
                link: Box::new(link),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn edit_business_chat_link(
    client: Arc<Client>,
    slug: impl Into<String>,
    link: types::InputBusinessChatLink,
) -> Result<types::BusinessChatLink, ClientError> {
    client
        .invoke(
            &functions::AccountEditBusinessChatLink {
                slug: slug.into(),
                link: Box::new(link),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn delete_business_chat_link(
    client: Arc<Client>,
    slug: impl Into<String>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::AccountDeleteBusinessChatLink { slug: slug.into() },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_business_chat_links(
    client: Arc<Client>,
) -> Result<types::AccountBusinessChatLinks, ClientError> {
    client
        .invoke(
            &functions::AccountGetBusinessChatLinks {},
            Duration::from_secs(20),
        )
        .await
}

pub async fn resolve_business_chat_link(
    client: Arc<Client>,
    slug: impl Into<String>,
) -> Result<types::AccountResolvedBusinessChatLinks, ClientError> {
    client
        .invoke(
            &functions::AccountResolveBusinessChatLink { slug: slug.into() },
            Duration::from_secs(20),
        )
        .await
}
#[cfg(test)]
mod tests {
    use super::*;
    use types::ctor;

    fn connection_update(id: &str, dc_id: i32, disabled: bool) -> types::Update {
        ctor::UpdateBotBusinessConnect {
            connection: Box::new(
                ctor::BotBusinessConnection {
                    disabled,
                    connection_id: id.into(),
                    user_id: 81,
                    dc_id,
                    date: 100,
                    rights: None,
                }
                .into(),
            ),
            qts: 6,
        }
        .into()
    }

    #[test]
    fn business_connection_recovery_selects_the_exact_connection_and_preserves_metadata() {
        let id = " A+/= ";
        let request = business_connection_request(true, id.into()).unwrap();
        assert_eq!(request.connection_id, id);
        assert!(business_connection_request(false, id.into()).is_err());
        assert!(business_connection_request(true, String::new()).is_err());
        let response: types::Updates = ctor::UpdatesCombined {
            updates: vec![
                connection_update("other", 2, false),
                connection_update(id, 4, true),
            ],
            users: vec![],
            chats: vec![],
            date: 101,
            seq_start: 1,
            seq: 2,
        }
        .into();
        let types::BotBusinessConnection::BotBusinessConnection(record) =
            business_connection_from_updates(&response, &request.connection_id).unwrap();
        assert_eq!(record.connection_id, id);
        assert_eq!(record.dc_id, 4);
        assert!(record.disabled);
        assert!(matches!(
            business_connection_from_updates(&response, id.trim()),
            Err(ClientError::UnexpectedResponse)
        ));
    }

    #[test]
    fn business_connection_recovery_accepts_short_updates_but_rejects_ambiguity() {
        let response: types::Updates = ctor::UpdateShort {
            update: Box::new(connection_update("id", 4, false)),
            date: 101,
        }
        .into();
        assert!(business_connection_from_updates(&response, "id").is_ok());
        let response: types::Updates = ctor::Updates {
            updates: vec![
                connection_update("id", 4, false),
                connection_update("id", 2, true),
            ],
            users: vec![],
            chats: vec![],
            date: 101,
            seq: 1,
        }
        .into();
        assert!(matches!(
            business_connection_from_updates(&response, "id"),
            Err(ClientError::UnexpectedResponse)
        ));
    }
}

/// Fetch the Stars balance of the connected business account, scoped
/// through the business connection exactly as Telegram requires. This
/// read-only lookup uses the connection-scoped invocation layer.
pub async fn get_business_account_star_balance(
    client: Arc<Client>,
    connection_id: &str,
    owner: types::InputPeer,
) -> Result<types::StarsAmount, ClientError> {
    if !client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "business account balances require a bot session",
        ));
    }
    if connection_id.is_empty() {
        return Err(ClientError::InvalidArgument(
            "business account lookups require a nonempty connection id",
        ));
    }
    let status: types::PaymentsStarsStatus = client
        .invoke_with_business_connection(
            connection_id,
            &functions::PaymentsGetStarsStatus {
                peer: Box::new(owner),
                ton: false,
            },
            Duration::from_secs(15),
        )
        .await?;
    let types::PaymentsStarsStatus::PaymentsStarsStatus(value) = status;
    Ok(*value.balance)
}

/// Delete business chat messages for everyone through a business
/// connection. Deletion always uses `revoke` semantics, exactly like
/// PyroBlack, and the mutation is not retried. Returns the raw affected
/// messages result, preserving Telegram's `pts_count`.
pub async fn delete_business_messages(
    client: Arc<Client>,
    connection_id: &str,
    message_ids: Vec<i32>,
) -> Result<types::MessagesAffectedMessages, ClientError> {
    if !client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "business messages require a bot session",
        ));
    }
    if connection_id.is_empty() {
        return Err(ClientError::InvalidArgument(
            "business messages require a nonempty connection id",
        ));
    }
    if message_ids.is_empty() || message_ids.iter().any(|id| *id <= 0) {
        return Err(ClientError::InvalidArgument(
            "business message deletion requires nonempty positive message ids",
        ));
    }
    client
        .invoke_with_business_connection_and_retry(
            connection_id,
            &functions::MessagesDeleteMessages {
                revoke: true,
                id: message_ids,
            },
            Duration::from_secs(15),
            crate::RetryPolicy::Never,
        )
        .await
}
