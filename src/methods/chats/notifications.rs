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

use crate::tl::generated::{functions, types};
use crate::{Client, ClientError};
use std::sync::Arc;
use std::time::Duration;

pub async fn update_notify_settings(
    client: Arc<Client>,
    peer: types::InputNotifyPeer,
    settings: types::InputPeerNotifySettings,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::AccountUpdateNotifySettings {
                peer: Box::new(peer),
                settings: Box::new(settings),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_notify_settings(
    client: Arc<Client>,
    peer: types::InputNotifyPeer,
) -> Result<types::PeerNotifySettings, ClientError> {
    client
        .invoke(
            &functions::AccountGetNotifySettings {
                peer: Box::new(peer),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn reset_notify_settings(client: Arc<Client>) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::AccountResetNotifySettings {},
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_web_authorizations(
    client: Arc<Client>,
) -> Result<types::AccountWebAuthorizations, ClientError> {
    client
        .invoke(
            &functions::AccountGetWebAuthorizations {},
            Duration::from_secs(20),
        )
        .await
}

pub async fn reset_web_authorization(client: Arc<Client>, hash: i64) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::AccountResetWebAuthorization { hash },
            Duration::from_secs(20),
        )
        .await
}

pub async fn reset_web_authorizations(client: Arc<Client>) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::AccountResetWebAuthorizations {},
            Duration::from_secs(20),
        )
        .await
}

pub async fn set_content_settings(
    client: Arc<Client>,
    sensitive_enabled: bool,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::AccountSetContentSettings { sensitive_enabled },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_content_settings(
    client: Arc<Client>,
) -> Result<types::AccountContentSettings, ClientError> {
    client
        .invoke(
            &functions::AccountGetContentSettings {},
            Duration::from_secs(20),
        )
        .await
}

pub async fn register_device(
    client: Arc<Client>,
    token_type: i32,
    token: impl Into<String>,
    app_sandbox: bool,
    secret: Vec<u8>,
    other_uids: Vec<i64>,
    no_muted: bool,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::AccountRegisterDevice {
                no_muted,
                token_type,
                token: token.into(),
                app_sandbox,
                secret: crate::tl::primitives::TlBytes(secret),
                other_uids,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn unregister_device(
    client: Arc<Client>,
    token_type: i32,
    token: impl Into<String>,
    other_uids: Vec<i64>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::AccountUnregisterDevice {
                token_type,
                token: token.into(),
                other_uids,
            },
            Duration::from_secs(20),
        )
        .await
}

/// Per-chat notification changes for [`update_chat_notifications`]. Every
/// field is optional; omitted fields keep their current values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChatNotificationUpdate {
    /// `Some(true)` mutes the chat, `Some(false)` unmutes it.
    pub mute: Option<bool>,
    /// Unmute time as Unix seconds. Only sent with `mute = Some(true)`;
    /// defaults to forever. With `mute = Some(false)` the unmute time is
    /// reset to zero, and with `mute` omitted no mute time is sent at all,
    /// so unrelated settings never reset an existing mute.
    pub mute_until: Option<i32>,
    pub stories_muted: Option<bool>,
    pub stories_hide_sender: Option<bool>,
    pub show_previews: Option<bool>,
}

fn chat_notifications_request(
    is_bot: bool,
    peer: types::InputPeer,
    update: ChatNotificationUpdate,
) -> Result<functions::AccountUpdateNotifySettings, ClientError> {
    if is_bot || matches!(peer, types::InputPeer::InputPeerEmpty(_)) {
        return Err(ClientError::InvalidArgument(
            "chat notification settings require a user session and concrete peer",
        ));
    }
    let mute_until = match update.mute {
        Some(true) => Some(update.mute_until.unwrap_or(i32::MAX)),
        Some(false) => Some(0),
        None => None,
    };
    Ok(functions::AccountUpdateNotifySettings {
        peer: Box::new(
            types::ctor::InputNotifyPeer {
                peer: Box::new(peer),
            }
            .into(),
        ),
        settings: Box::new(
            types::ctor::InputPeerNotifySettings {
                show_previews: update.show_previews,
                silent: update.mute,
                mute_until,
                sound: None,
                stories_muted: update.stories_muted,
                stories_hide_sender: update.stories_hide_sender,
                stories_sound: None,
            }
            .into(),
        ),
    })
}

/// Update one chat's notification settings from a user session. Pass
/// `mute = Some(true)` to mute, optionally with `mute_until` as a Unix
/// timestamp (forever when omitted), or `mute = Some(false)` to unmute.
/// Story and preview toggles are independent. Unlike PyroBlack, changing
/// only unrelated settings never rewrites the mute expiry. The mutation is
/// not retried.
pub async fn update_chat_notifications(
    client: Arc<Client>,
    peer: types::InputPeer,
    update: ChatNotificationUpdate,
) -> Result<bool, ClientError> {
    let request = chat_notifications_request(client.stored().is_bot, peer, update)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tl::{TlRead, TlWrite};
    use types::ctor;

    #[test]
    fn chat_notifications_encode_mute_expiry_and_independent_toggles() {
        let peer: types::InputPeer = ctor::InputPeerChat { chat_id: 17 }.into();

        let muted = chat_notifications_request(
            false,
            peer.clone(),
            ChatNotificationUpdate {
                mute: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
        let types::InputPeerNotifySettings::InputPeerNotifySettings(value) =
            *muted.settings.clone();
        assert_eq!(value.silent, Some(true));
        assert_eq!(value.mute_until, Some(i32::MAX));
        assert!(value.show_previews.is_none());

        let timed = chat_notifications_request(
            false,
            peer.clone(),
            ChatNotificationUpdate {
                mute: Some(true),
                mute_until: Some(1_700_000_000),
                stories_muted: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
        let types::InputPeerNotifySettings::InputPeerNotifySettings(value) =
            *timed.settings.clone();
        assert_eq!(value.mute_until, Some(1_700_000_000));
        assert_eq!(value.stories_muted, Some(true));

        let unmuted = chat_notifications_request(
            false,
            peer.clone(),
            ChatNotificationUpdate {
                mute: Some(false),
                ..Default::default()
            },
        )
        .unwrap();
        let types::InputPeerNotifySettings::InputPeerNotifySettings(value) =
            *unmuted.settings.clone();
        assert_eq!(value.mute_until, Some(0));

        let unrelated = chat_notifications_request(
            false,
            peer.clone(),
            ChatNotificationUpdate {
                show_previews: Some(false),
                mute_until: Some(123),
                ..Default::default()
            },
        )
        .unwrap();
        let types::InputPeerNotifySettings::InputPeerNotifySettings(value) =
            *unrelated.settings.clone();
        assert_eq!(value.mute_until, None);
        assert_eq!(value.silent, None);
        assert_eq!(value.show_previews, Some(false));

        let bytes = unrelated.write_vec();
        let mut body = bytes.as_slice();
        let _decoded = functions::AccountUpdateNotifySettings::read_body(&mut body).unwrap();
        assert!(body.is_empty());

        assert!(
            chat_notifications_request(true, peer.clone(), ChatNotificationUpdate::default())
                .is_err()
        );
        let empty: types::InputPeer = ctor::InputPeerEmpty {}.into();
        assert!(
            chat_notifications_request(false, empty, ChatNotificationUpdate::default()).is_err()
        );
    }
}
