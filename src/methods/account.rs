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

pub async fn get_active_sessions(
    client: Arc<Client>,
) -> Result<Vec<types::Authorization>, ClientError> {
    let response: types::AccountAuthorizations = client
        .invoke(
            &functions::AccountGetAuthorizations {},
            Duration::from_secs(15),
        )
        .await?;
    match response {
        types::AccountAuthorizations::AccountAuthorizations(value) => Ok(value.authorizations),
    }
}

pub async fn terminate_session(client: Arc<Client>, hash: i64) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::AccountResetAuthorization { hash },
            Duration::from_secs(15),
        )
        .await
}

pub async fn terminate_all_other_sessions(client: Arc<Client>) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::AuthResetAuthorizations {},
            Duration::from_secs(20),
        )
        .await
}

pub async fn log_out(client: Arc<Client>) -> Result<bool, ClientError> {
    let response: types::AuthLoggedOut = client
        .invoke(&functions::AuthLogOut {}, Duration::from_secs(20))
        .await?;
    Ok(matches!(response, types::AuthLoggedOut::AuthLoggedOut(_)))
}

pub async fn update_profile(
    client: Arc<Client>,
    first_name: Option<String>,
    last_name: Option<String>,
    about: Option<String>,
) -> Result<types::User, ClientError> {
    client
        .invoke(
            &functions::AccountUpdateProfile {
                first_name,
                last_name,
                about,
            },
            Duration::from_secs(15),
        )
        .await
}

/// Set your profile birthday from a user session, or pass `None` to remove it.
/// The year is optional. Telegram validates the date and age and applies the
/// account's existing birthday privacy setting.
pub async fn update_birthday(
    client: Arc<Client>,
    birthday: Option<types::Birthday>,
) -> Result<bool, ClientError> {
    let request = birthday_request(client.stored().is_bot, birthday)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

fn birthday_request(
    is_bot: bool,
    birthday: Option<types::Birthday>,
) -> Result<functions::AccountUpdateBirthday, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "changing the profile birthday requires a user session",
        ));
    }
    Ok(functions::AccountUpdateBirthday {
        birthday: birthday.map(Box::new),
    })
}

/// Choose the first tab shown on your profile. Requires a user session and
/// does not change any of the content or privacy settings of that tab.
pub async fn set_main_profile_tab(
    client: Arc<Client>,
    tab: types::ProfileTab,
) -> Result<bool, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "changing the main profile tab requires a user session",
        ));
    }
    client
        .invoke_with_retry(
            &functions::AccountSetMainProfileTab { tab: Box::new(tab) },
            Duration::from_secs(20),
            crate::RetryPolicy::Never,
        )
        .await
}

/// A change to the music list on your profile.
#[derive(Clone, Debug)]
pub enum ProfileAudioChange {
    /// Add a track or move an existing track. `None` places it first; an
    /// anchor must already be on the profile.
    Place { after: Option<types::InputDocument> },
    /// Remove the track from the profile without deleting its source message.
    Remove,
}

/// Add, move, or remove a Telegram audio document on your profile from a
/// user session. This does not upload files. Telegram can return `false`
/// if the placement anchor is no longer on the profile.
pub async fn update_profile_audio(
    client: Arc<Client>,
    document: types::InputDocument,
    change: ProfileAudioChange,
) -> Result<bool, ClientError> {
    let request = profile_audio_request(client.stored().is_bot, document, change)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

/// Add an existing Telegram audio document to the beginning of your profile.
/// Requires a user session and does not upload a local file.
pub async fn add_profile_audio(
    client: Arc<Client>,
    document: types::InputDocument,
) -> Result<bool, ClientError> {
    update_profile_audio(client, document, ProfileAudioChange::Place { after: None }).await
}

/// Remove an existing Telegram audio document from your profile without
/// deleting its source message. Requires a user session.
pub async fn remove_profile_audio(
    client: Arc<Client>,
    document: types::InputDocument,
) -> Result<bool, ClientError> {
    update_profile_audio(client, document, ProfileAudioChange::Remove).await
}

/// Move a profile audio document. Pass `None` as the anchor to move it to the
/// beginning, or an existing profile document to place it after that anchor.
pub async fn set_profile_audio_position(
    client: Arc<Client>,
    document: types::InputDocument,
    after: Option<types::InputDocument>,
) -> Result<bool, ClientError> {
    update_profile_audio(client, document, ProfileAudioChange::Place { after }).await
}

fn profile_audio_request(
    is_bot: bool,
    document: types::InputDocument,
    change: ProfileAudioChange,
) -> Result<functions::AccountSaveMusic, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "changing profile audio requires a user session",
        ));
    }
    let types::InputDocument::InputDocument(track) = &document else {
        return Err(ClientError::InvalidArgument(
            "profile audio requires a concrete document",
        ));
    };
    let (unsave, after_id) = match change {
        ProfileAudioChange::Remove => (true, None),
        ProfileAudioChange::Place { after } => {
            if let Some(anchor) = &after {
                let types::InputDocument::InputDocument(anchor) = anchor else {
                    return Err(ClientError::InvalidArgument(
                        "the profile audio anchor must be a concrete document",
                    ));
                };
                if anchor.id == track.id {
                    return Err(ClientError::InvalidArgument(
                        "a track cannot be placed after itself",
                    ));
                }
            }
            (false, after.map(Box::new))
        }
    };
    Ok(functions::AccountSaveMusic {
        unsave,
        id: Box::new(document),
        after_id,
    })
}

/// Fetch the unordered list of your saved profile audio IDs from a user
/// session. Pass 0 for a full list or provide a cache hash to check for changes.
pub async fn get_profile_audio_ids(
    client: Arc<Client>,
    hash: i64,
) -> Result<types::AccountSavedMusicIds, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "listing your profile audio IDs requires a user session",
        ));
    }
    client
        .invoke_with_retry(
            &functions::AccountGetSavedMusicIds { hash },
            Duration::from_secs(20),
            crate::RetryPolicy::RetrySafe,
        )
        .await
}

/// Fetch an ordered page of audio documents from a profile, as a user or bot.
/// `offset` is a list offset, not a document ID. Pass 0 for an uncached fetch
/// or the cache hash for the same page. Preserves the server count and
/// `NotModified` result. Does not download the audio or bypass privacy.
pub async fn get_profile_audio_page(
    client: Arc<Client>,
    user: types::InputUser,
    offset: i32,
    limit: i32,
    hash: i64,
) -> Result<types::UsersSavedMusic, ClientError> {
    if matches!(user, types::InputUser::InputUserEmpty(_)) || offset < 0 || limit <= 0 {
        return Err(ClientError::InvalidArgument(
            "profile audio requires a concrete user, nonnegative offset, and positive limit",
        ));
    }
    client
        .invoke_with_retry(
            &functions::UsersGetSavedMusic {
                id: Box::new(user),
                offset,
                limit,
                hash,
            },
            Duration::from_secs(20),
            crate::RetryPolicy::RetrySafe,
        )
        .await
}

/// Fetch Telegram's default profile emoji status catalog from a user session.
/// Pass 0 for the full catalog, or reuse its hash. A `NotModified` result
/// means the caller should retain its cached catalog.
pub async fn get_default_emoji_statuses(
    client: Arc<Client>,
    hash: i64,
) -> Result<types::AccountEmojiStatuses, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "listing profile emoji statuses requires a user session",
        ));
    }
    client
        .invoke_with_retry(
            &functions::AccountGetDefaultEmojiStatuses { hash },
            Duration::from_secs(20),
            crate::RetryPolicy::RetrySafe,
        )
        .await
}

/// Profile emoji status to set on your account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileEmojiStatus {
    CustomEmoji {
        document_id: i64,
        /// Optional expiration as Unix seconds.
        until: Option<i32>,
    },
    /// An already owned collectible gift. This does not buy or transfer it.
    Collectible {
        collectible_id: i64,
        /// Optional expiration as Unix seconds.
        until: Option<i32>,
    },
}

/// Set your profile emoji status, or pass `None` to clear it. Requires a user
/// session. Telegram validates Premium eligibility, emoji IDs, and ownership.
pub async fn set_emoji_status(
    client: Arc<Client>,
    status: Option<ProfileEmojiStatus>,
) -> Result<bool, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "setting a profile emoji status requires a user session",
        ));
    }
    let request = emoji_status_request(status);
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

fn emoji_status_request(status: Option<ProfileEmojiStatus>) -> functions::AccountUpdateEmojiStatus {
    use types::ctor;
    let emoji_status = match status {
        None => ctor::EmojiStatusEmpty {}.into(),
        Some(ProfileEmojiStatus::CustomEmoji { document_id, until }) => {
            ctor::EmojiStatus { document_id, until }.into()
        }
        Some(ProfileEmojiStatus::Collectible {
            collectible_id,
            until,
        }) => ctor::InputEmojiStatusCollectible {
            collectible_id,
            until,
        }
        .into(),
    };
    functions::AccountUpdateEmojiStatus {
        emoji_status: Box::new(emoji_status),
    }
}

/// Where Telegram uses an accent palette and background pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccentColorTarget {
    Messages,
    Profile,
}

/// Fetch the palette catalog for message accents or profile backgrounds.
/// Requires a user session. Pass 0 for the full catalog, or reuse the hash
/// returned for the same target. A `NotModified` result retains that cache.
pub async fn get_accent_colors(
    client: Arc<Client>,
    target: AccentColorTarget,
    hash: i32,
) -> Result<types::HelpPeerColors, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "listing accent colors requires a user session",
        ));
    }
    let timeout = Duration::from_secs(20);
    let retry = crate::RetryPolicy::RetrySafe;
    match target {
        AccentColorTarget::Messages => {
            client
                .invoke_with_retry(&functions::HelpGetPeerColors { hash }, timeout, retry)
                .await
        }
        AccentColorTarget::Profile => {
            client
                .invoke_with_retry(
                    &functions::HelpGetPeerProfileColors { hash },
                    timeout,
                    retry,
                )
                .await
        }
    }
}

/// A palette for your account's message or profile accent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountAccentColor {
    Palette {
        /// Telegram palette ID, not an RGB value.
        color_id: i32,
        background_emoji_id: Option<i64>,
    },
    /// Use an eligible collectible gift as a message palette.
    /// This does not buy, transfer, or upgrade a gift.
    Collectible { collectible_id: i64 },
}

/// Change your own account's palette. Requires a user session. For a
/// collectible profile palette, use [`set_emoji_status`] instead.
/// Changing a profile palette can remove an existing collectible status.
pub async fn update_color(
    client: Arc<Client>,
    target: AccentColorTarget,
    color: AccountAccentColor,
) -> Result<bool, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "changing account accent colors requires a user session",
        ));
    }
    let request = account_color_request(target, color)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

fn account_color_request(
    target: AccentColorTarget,
    color: AccountAccentColor,
) -> Result<functions::AccountUpdateColor, ClientError> {
    let for_profile = target == AccentColorTarget::Profile;
    let color = match color {
        AccountAccentColor::Palette {
            color_id,
            background_emoji_id,
        } => types::ctor::PeerColor {
            color: Some(color_id),
            background_emoji_id,
        }
        .into(),
        AccountAccentColor::Collectible { collectible_id } if !for_profile => {
            types::ctor::InputPeerColorCollectible { collectible_id }.into()
        }
        AccountAccentColor::Collectible { .. } => {
            return Err(ClientError::InvalidArgument(
                "collectible profile colors must be set through the emoji status",
            ));
        }
    };
    Ok(functions::AccountUpdateColor {
        for_profile,
        color: Some(Box::new(color)),
    })
}

/// Feature an eligible public broadcast channel on your profile, or pass
/// `None` to remove it. Requires a user session. Use
/// [`crate::channels::get_personal_channels`] to discover eligible channels.
pub async fn set_personal_channel(
    client: Arc<Client>,
    channel: Option<types::InputChannel>,
) -> Result<bool, ClientError> {
    let request = personal_channel_request(client.stored().is_bot, channel)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

fn personal_channel_request(
    is_bot: bool,
    channel: Option<types::InputChannel>,
) -> Result<functions::AccountUpdatePersonalChannel, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "setting a personal channel requires a user session",
        ));
    }
    if matches!(channel, Some(types::InputChannel::InputChannelEmpty(_))) {
        return Err(ClientError::InvalidArgument(
            "use None to remove the personal channel",
        ));
    }
    Ok(functions::AccountUpdatePersonalChannel {
        channel: Box::new(channel.unwrap_or_else(|| types::ctor::InputChannelEmpty {}.into())),
    })
}

pub async fn check_username(client: Arc<Client>, username: String) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::AccountCheckUsername { username },
            Duration::from_secs(10),
        )
        .await
}

pub async fn update_username(
    client: Arc<Client>,
    username: String,
) -> Result<types::User, ClientError> {
    client
        .invoke(
            &functions::AccountUpdateUsername { username },
            Duration::from_secs(15),
        )
        .await
}

pub async fn get_privacy(
    client: Arc<Client>,
    key: types::InputPrivacyKey,
) -> Result<types::AccountPrivacyRules, ClientError> {
    client
        .invoke(
            &functions::AccountGetPrivacy { key: Box::new(key) },
            Duration::from_secs(15),
        )
        .await
}

pub async fn set_privacy(
    client: Arc<Client>,
    key: types::InputPrivacyKey,
    rules: Vec<types::InputPrivacyRule>,
) -> Result<types::AccountPrivacyRules, ClientError> {
    client
        .invoke(
            &functions::AccountSetPrivacy {
                key: Box::new(key),
                rules,
            },
            Duration::from_secs(15),
        )
        .await
}

pub async fn update_status(client: Arc<Client>, offline: bool) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::AccountUpdateStatus { offline },
            Duration::from_secs(10),
        )
        .await
}

pub async fn get_account_ttl(client: Arc<Client>) -> Result<types::AccountDaysTTL, ClientError> {
    client
        .invoke(&functions::AccountGetAccountTTL {}, Duration::from_secs(15))
        .await
}

pub async fn set_account_ttl(
    client: Arc<Client>,
    ttl: types::AccountDaysTTL,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::AccountSetAccountTTL { ttl: Box::new(ttl) },
            Duration::from_secs(15),
        )
        .await
}

pub async fn set_inactive_session_ttl(
    client: Arc<Client>,
    authorization_ttl_days: i32,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::AccountSetAuthorizationTTL {
                authorization_ttl_days,
            },
            Duration::from_secs(15),
        )
        .await
}

pub async fn get_global_privacy_settings(
    client: Arc<Client>,
) -> Result<types::GlobalPrivacySettings, ClientError> {
    client
        .invoke(
            &functions::AccountGetGlobalPrivacySettings {},
            Duration::from_secs(15),
        )
        .await
}

pub async fn set_global_privacy_settings(
    client: Arc<Client>,
    settings: types::GlobalPrivacySettings,
) -> Result<types::GlobalPrivacySettings, ClientError> {
    client
        .invoke(
            &functions::AccountSetGlobalPrivacySettings {
                settings: Box::new(settings),
            },
            Duration::from_secs(15),
        )
        .await
}

pub async fn accept_terms_of_service(
    client: Arc<Client>,
    id: types::DataJSON,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::HelpAcceptTermsOfService { id: Box::new(id) },
            Duration::from_secs(20),
        )
        .await
}

pub async fn delete_account(
    client: Arc<Client>,
    reason: impl Into<String>,
    password: Option<types::InputCheckPasswordSRP>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::AccountDeleteAccount {
                reason: reason.into(),
                password: password.map(Box::new),
            },
            Duration::from_secs(30),
        )
        .await
}

pub async fn send_change_phone_code(
    client: Arc<Client>,
    phone_number: impl Into<String>,
    settings: types::CodeSettings,
) -> Result<types::AuthSentCode, ClientError> {
    client
        .invoke(
            &functions::AccountSendChangePhoneCode {
                phone_number: phone_number.into(),
                settings: Box::new(settings),
            },
            Duration::from_secs(30),
        )
        .await
}

pub async fn change_phone_number(
    client: Arc<Client>,
    phone_number: impl Into<String>,
    phone_code_hash: impl Into<String>,
    phone_code: impl Into<String>,
) -> Result<types::User, ClientError> {
    client
        .invoke(
            &functions::AccountChangePhone {
                phone_number: phone_number.into(),
                phone_code_hash: phone_code_hash.into(),
                phone_code: phone_code.into(),
            },
            Duration::from_secs(30),
        )
        .await
}

/// Fetch the account's current two-factor password state, including the
/// KDF parameters and SRP challenge needed for sensitive operations.
pub async fn get_password(client: Arc<Client>) -> Result<types::AccountPassword, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "password state is available only to user sessions",
        ));
    }
    client
        .invoke(&functions::AccountGetPassword {}, Duration::from_secs(20))
        .await
}

pub async fn update_password_settings(
    client: Arc<Client>,
    password: types::InputCheckPasswordSRP,
    new_settings: types::AccountPasswordInputSettings,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::AccountUpdatePasswordSettings {
                password: Box::new(password),
                new_settings: Box::new(new_settings),
            },
            Duration::from_secs(30),
        )
        .await
}


fn account_password_state(state: types::AccountPassword) -> types::ctor::AccountPassword {
    let types::AccountPassword::AccountPassword(value) = state;
    value
}

fn validate_new_password(password: &str) -> Result<(), ClientError> {
    if password.is_empty() {
        return Err(ClientError::InvalidArgument(
            "cloud passwords cannot be empty",
        ));
    }
    Ok(())
}

fn enable_password_settings(
    state: &types::ctor::AccountPassword,
    password: &str,
    hint: &str,
    email: Option<&str>,
) -> Result<types::AccountPasswordInputSettings, ClientError> {
    if state.has_password {
        return Err(ClientError::InvalidArgument(
            "a cloud password is already enabled; change or remove it instead",
        ));
    }
    validate_new_password(password)?;
    let settings =
        crate::password::build_new_settings(Some(&*state.new_algo), Some(password), hint)?;
    Ok(with_settings_email(settings, email))
}

fn with_settings_email(
    settings: types::AccountPasswordInputSettings,
    email: Option<&str>,
) -> types::AccountPasswordInputSettings {
    if email.is_none() {
        return settings;
    }
    let types::AccountPasswordInputSettings::AccountPasswordInputSettings(mut value) = settings;
    value.email = email.map(str::to_string);
    value.into()
}

fn change_password_settings(
    state: &types::ctor::AccountPassword,
    new_password: &str,
    new_hint: &str,
) -> Result<types::AccountPasswordInputSettings, ClientError> {
    if !state.has_password {
        return Err(ClientError::InvalidArgument(
            "there is no cloud password to change; enable one first",
        ));
    }
    validate_new_password(new_password)?;
    Ok(crate::password::build_new_settings(
        Some(&*state.new_algo),
        Some(new_password),
        new_hint,
    )?)
}

fn removal_password_settings(
    state: &types::ctor::AccountPassword,
) -> Result<types::AccountPasswordInputSettings, ClientError> {
    if !state.has_password {
        return Err(ClientError::InvalidArgument(
            "there is no cloud password to remove",
        ));
    }
    Ok(crate::password::build_new_settings(
        Some(&*state.new_algo),
        None,
        "",
    )?)
}

/// Enable two-step verification on the account, from a user session without
/// an existing cloud password. `hint` is public; `email` sets the recovery
/// address, which Telegram confirms separately. The fresh KDF salt is
/// generated locally and the password never leaves the client. Fails
/// locally when a password is already enabled. The mutation is not retried.
pub async fn enable_cloud_password(
    client: Arc<Client>,
    password: &str,
    hint: &str,
    email: Option<&str>,
) -> Result<bool, ClientError> {
    let state = account_password_state(get_password(client.clone()).await?);
    let settings = enable_password_settings(&state, password, hint, email)?;
    client
        .invoke_with_retry(
            &functions::AccountUpdatePasswordSettings {
                password: Box::new(crate::password::empty_password_check()),
                new_settings: Box::new(settings),
            },
            Duration::from_secs(30),
            crate::RetryPolicy::Never,
        )
        .await
}

/// Change the account's cloud password, proving knowledge of the current
/// one through SRP. `new_hint` replaces the hint entirely. The password
/// never leaves the client. Fails locally when no password is set. The
/// mutation is not retried, so an ambiguous network failure may leave the
/// outcome unknown; sign in with the new password to check.
pub async fn change_cloud_password(
    client: Arc<Client>,
    current_password: &str,
    new_password: &str,
    new_hint: &str,
) -> Result<bool, ClientError> {
    let state = account_password_state(get_password(client.clone()).await?);
    let settings = change_password_settings(&state, new_password, new_hint)?;
    let check = crate::password::compute_password_check(&state, current_password)?;
    client
        .invoke_with_retry(
            &functions::AccountUpdatePasswordSettings {
                password: Box::new(check),
                new_settings: Box::new(settings),
            },
            Duration::from_secs(30),
            crate::RetryPolicy::Never,
        )
        .await
}

/// Turn off two-step verification, proving knowledge of the current
/// password through SRP. Active sessions stay signed in. Fails locally when
/// no password is set. The mutation is not retried.
pub async fn remove_cloud_password(
    client: Arc<Client>,
    password: &str,
) -> Result<bool, ClientError> {
    let state = account_password_state(get_password(client.clone()).await?);
    let settings = removal_password_settings(&state)?;
    let check = crate::password::compute_password_check(&state, password)?;
    client
        .invoke_with_retry(
            &functions::AccountUpdatePasswordSettings {
                password: Box::new(check),
                new_settings: Box::new(settings),
            },
            Duration::from_secs(30),
            crate::RetryPolicy::Never,
        )
        .await
}

/// Return the current two-step verification password hint. `None` means
/// either no hint was set or no password exists; use
/// [`get_password`] when the distinction matters.
pub async fn get_password_hint(client: Arc<Client>) -> Result<Option<String>, ClientError> {
    let password = get_password(client).await?;
    Ok(account_password_state(password).hint)
}

fn recovery_password_request(
    is_bot: bool,
    recovery_code: &str,
) -> Result<functions::AuthCheckRecoveryPassword, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "password recovery requires a user session",
        ));
    }
    if recovery_code.trim().is_empty() {
        return Err(ClientError::InvalidArgument(
            "the recovery code cannot be empty",
        ));
    }
    Ok(functions::AuthCheckRecoveryPassword {
        code: recovery_code.to_string(),
    })
}

/// Email a two-step verification recovery code to the account's recovery
/// address. The returned value carries Telegram's masked email pattern.
/// Since this sends a real email, the request is not retried.
pub async fn send_recovery_code(
    client: Arc<Client>,
) -> Result<types::AuthPasswordRecovery, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "sending a recovery code requires a user session",
        ));
    }
    client
        .invoke_with_retry(
            &functions::AuthRequestPasswordRecovery {},
            Duration::from_secs(20),
            crate::RetryPolicy::Never,
        )
        .await
}

/// Recover access with the code emailed by [`send_recovery_code`]. The
/// raw login authorization is preserved. The code is single-use, so the
/// request is not retried; after recovery, set a new password with
/// [`enable_cloud_password`]. Note that this consumes the recovery code
/// even if a later step fails.
pub async fn recover_password(
    client: Arc<Client>,
    recovery_code: &str,
) -> Result<types::AuthAuthorization, ClientError> {
    let request = recovery_password_request(client.stored().is_bot, recovery_code)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(20), crate::RetryPolicy::Never)
        .await
}

pub async fn change_authorization_settings(
    client: Arc<Client>,
    hash: i64,
    encrypted_requests_disabled: Option<bool>,
    call_requests_disabled: Option<bool>,
    confirmed: bool,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::AccountChangeAuthorizationSettings {
                confirmed,
                hash,
                encrypted_requests_disabled,
                call_requests_disabled,
            },
            Duration::from_secs(20),
        )
        .await
}

#[cfg(test)]
mod tests {
    fn password_state_fixture(has_password: bool) -> types::ctor::AccountPassword {
        use crate::tl::primitives::TlBytes;
        types::ctor::AccountPassword {
            has_recovery: false,
            has_secure_values: false,
            has_password,
            current_algo: None,
            srp__b: None,
            srp_id: None,
            hint: None,
            email_unconfirmed_pattern: None,
            new_algo: Box::new(
                types::ctor::PasswordKdfAlgoSHA256SHA256PBKDF2HMACSHA512iter100000SHA256ModPow {
                    salt1: TlBytes(vec![1; 8]),
                    salt2: TlBytes(vec![2; 8]),
                    g: 2,
                    p: TlBytes(vec![0xff; 32]),
                }
                .into(),
            ),
            new_secure_algo: Box::new(types::ctor::SecurePasswordKdfAlgoUnknown {}.into()),
            secure_random: TlBytes(vec![]),
            pending_reset_date: None,
            login_email_pattern: None,
        }
    }

    #[test]
    fn password_recovery_requests_validate_session_and_code() {
        assert!(recovery_password_request(false, "123456").is_ok());
        assert!(recovery_password_request(true, "123456").is_err());
        assert!(recovery_password_request(false, "").is_err());
        assert!(recovery_password_request(false, "   ").is_err());

        let request = recovery_password_request(false, "email-code").unwrap();
        use crate::tl::{TlRead, TlWrite};
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::AuthCheckRecoveryPassword::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.code, "email-code");

        assert_eq!(
            account_password_state(types::AccountPassword::AccountPassword(
                password_state_fixture(true)
            ))
            .hint,
            None
        );
    }

    #[test]
    fn cloud_password_settings_gate_on_existing_password_and_preserve_fields() {
        let enabled = enable_password_settings(
            &password_state_fixture(false),
            "new-password",
            "hint",
            Some("user@example.com"),
        )
        .unwrap();
        let types::AccountPasswordInputSettings::AccountPasswordInputSettings(value) = &enabled;
        assert!(value.new_algo.is_some());
        assert!(value.new_password_hash.is_some());
        assert_eq!(value.hint.as_deref(), Some("hint"));
        assert_eq!(value.email.as_deref(), Some("user@example.com"));
        let types::PasswordKdfAlgo::PasswordKdfAlgoSHA256SHA256PBKDF2HMACSHA512iter100000SHA256ModPow(
            algo,
        ) = value.new_algo.as_deref().unwrap()
        else {
            panic!("expected modpow KDF algorithm");
        };
        assert_eq!(algo.g, 2);
        assert!(algo.salt1.0.starts_with(&[1; 8]));
        assert_eq!(algo.salt1.0.len(), 40);

        assert!(enable_password_settings(&password_state_fixture(true), "x", "", None).is_err());
        assert!(enable_password_settings(&password_state_fixture(false), "", "", None).is_err());

        let changed =
            change_password_settings(&password_state_fixture(true), "another", "h2").unwrap();
        let types::AccountPasswordInputSettings::AccountPasswordInputSettings(value) = &changed;
        assert!(value.new_password_hash.is_some());
        assert_eq!(value.hint.as_deref(), Some("h2"));
        assert!(change_password_settings(&password_state_fixture(false), "x", "").is_err());

        let removal = removal_password_settings(&password_state_fixture(true)).unwrap();
        let types::AccountPasswordInputSettings::AccountPasswordInputSettings(value) = &removal;
        assert!(matches!(
            value.new_algo.as_deref(),
            Some(types::PasswordKdfAlgo::PasswordKdfAlgoUnknown(_))
        ));
        assert_eq!(
            value.new_password_hash.as_ref().map(|hash| hash.0.len()),
            Some(0)
        );
        assert!(removal_password_settings(&password_state_fixture(false)).is_err());
    }

    use super::*;
    use crate::tl::{TlRead, TlWrite};
    use types::ctor;

    #[test]
    fn profile_audio_request_keeps_placement_and_removal_distinct() {
        let doc = |id, reference| -> types::InputDocument {
            ctor::InputDocument {
                id,
                access_hash: -9,
                file_reference: crate::tl::primitives::TlBytes(reference),
            }
            .into()
        };
        let track = doc(9_000_000_001, vec![0, 0xff]);
        let anchor = doc(9_000_000_002, vec![0x80]);
        for (change, unsave, after) in [
            (ProfileAudioChange::Place { after: None }, false, None),
            (
                ProfileAudioChange::Place {
                    after: Some(anchor.clone()),
                },
                false,
                Some(anchor),
            ),
            (ProfileAudioChange::Remove, true, None),
        ] {
            let bytes = profile_audio_request(false, track.clone(), change)
                .unwrap()
                .write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::AccountSaveMusic::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!(*decoded.id, track);
            assert_eq!(decoded.unsave, unsave);
            assert_eq!(decoded.after_id.as_deref(), after.as_ref());
        }
        assert!(profile_audio_request(true, track.clone(), ProfileAudioChange::Remove).is_err());
        assert!(profile_audio_request(
            false,
            ctor::InputDocumentEmpty {}.into(),
            ProfileAudioChange::Remove
        )
        .is_err());
        assert!(profile_audio_request(
            false,
            track.clone(),
            ProfileAudioChange::Place {
                after: Some(ctor::InputDocumentEmpty {}.into())
            }
        )
        .is_err());
        assert!(profile_audio_request(
            false,
            track,
            ProfileAudioChange::Place {
                after: Some(doc(9_000_000_001, vec![1]))
            }
        )
        .is_err());
    }

    #[test]
    fn birthday_update_distinguishes_missing_year_from_removal() {
        let without_year: types::Birthday = ctor::Birthday {
            day: 29,
            month: 2,
            year: None,
        }
        .into();
        let with_year: types::Birthday = ctor::Birthday {
            day: 29,
            month: 2,
            year: Some(2000),
        }
        .into();
        for birthday in [None, Some(without_year), Some(with_year)] {
            let bytes = birthday_request(false, birthday.clone())
                .unwrap()
                .write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::AccountUpdateBirthday::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!(decoded.birthday.as_deref(), birthday.as_ref());
        }
        assert!(birthday_request(true, None).is_err());
    }

    #[test]
    fn personal_channel_update_distinguishes_selection_and_removal() {
        let channel: types::InputChannel = ctor::InputChannel {
            channel_id: 9_000_000_001,
            access_hash: -9,
        }
        .into();
        let empty: types::InputChannel = ctor::InputChannelEmpty {}.into();
        for (target, expected) in [(Some(channel.clone()), channel), (None, empty.clone())] {
            let bytes = personal_channel_request(false, target).unwrap().write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::AccountUpdatePersonalChannel::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!(*decoded.channel, expected);
        }
        assert!(personal_channel_request(false, Some(empty)).is_err());
        assert!(personal_channel_request(true, None).is_err());
    }

    #[test]
    fn account_color_uses_palette_id_or_collectible_input() {
        let collectible = AccountAccentColor::Collectible {
            collectible_id: 8_000_000_001,
        };
        for (target, color, expected) in [
            (
                AccentColorTarget::Profile,
                AccountAccentColor::Palette {
                    color_id: 0,
                    background_emoji_id: Some(9_000_000_001),
                },
                ctor::PeerColor {
                    color: Some(0),
                    background_emoji_id: Some(9_000_000_001),
                }
                .into(),
            ),
            (
                AccentColorTarget::Messages,
                collectible,
                ctor::InputPeerColorCollectible {
                    collectible_id: 8_000_000_001,
                }
                .into(),
            ),
        ] {
            let bytes = account_color_request(target, color).unwrap().write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::AccountUpdateColor::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!(decoded.for_profile, target == AccentColorTarget::Profile);
            assert_eq!(decoded.color.as_deref(), Some(&expected));
        }
        assert!(account_color_request(AccentColorTarget::Profile, collectible).is_err());
    }

    #[test]
    fn profile_emoji_status_uses_the_right_wire_variant_or_clears() {
        for (status, expected) in [
            (None, ctor::EmojiStatusEmpty {}.into()),
            (
                Some(ProfileEmojiStatus::CustomEmoji {
                    document_id: 9_000_000_001,
                    until: None,
                }),
                ctor::EmojiStatus {
                    document_id: 9_000_000_001,
                    until: None,
                }
                .into(),
            ),
            (
                Some(ProfileEmojiStatus::CustomEmoji {
                    document_id: 9_000_000_001,
                    until: Some(1_900_000_000),
                }),
                ctor::EmojiStatus {
                    document_id: 9_000_000_001,
                    until: Some(1_900_000_000),
                }
                .into(),
            ),
            (
                Some(ProfileEmojiStatus::Collectible {
                    collectible_id: 8_000_000_001,
                    until: Some(1_900_000_001),
                }),
                ctor::InputEmojiStatusCollectible {
                    collectible_id: 8_000_000_001,
                    until: Some(1_900_000_001),
                }
                .into(),
            ),
        ] {
            let bytes = emoji_status_request(status).write_vec();
            let mut body = bytes.as_slice();
            let decoded = functions::AccountUpdateEmojiStatus::read_body(&mut body).unwrap();
            assert!(body.is_empty());
            assert_eq!(*decoded.emoji_status, expected);
        }
    }
}
