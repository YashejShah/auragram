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

pub async fn get_stars_status(
    client: Arc<Client>,
    peer: types::InputPeer,
    ton: bool,
) -> Result<types::PaymentsStarsStatus, ClientError> {
    client
        .invoke(
            &functions::PaymentsGetStarsStatus {
                ton,
                peer: Box::new(peer),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_stars_transactions(
    client: Arc<Client>,
    peer: types::InputPeer,
    offset: String,
    limit: i32,
    inbound: bool,
    outbound: bool,
    ascending: bool,
    ton: bool,
) -> Result<types::PaymentsStarsStatus, ClientError> {
    client
        .invoke(
            &functions::PaymentsGetStarsTransactions {
                inbound,
                outbound,
                ascending,
                ton,
                subscription_id: None,
                peer: Box::new(peer),
                offset,
                limit,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn refund_stars_charge(
    client: Arc<Client>,
    user: types::InputUser,
    charge_id: String,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::PaymentsRefundStarsCharge {
                user_id: Box::new(user),
                charge_id,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn send_stars_form(
    client: Arc<Client>,
    form_id: i64,
    invoice: types::InputInvoice,
) -> Result<types::PaymentsPaymentResult, ClientError> {
    client
        .invoke(
            &functions::PaymentsSendStarsForm {
                form_id,
                invoice: Box::new(invoice),
            },
            Duration::from_secs(30),
        )
        .await
}

pub async fn get_star_gifts(
    client: Arc<Client>,
    hash: i32,
) -> Result<types::PaymentsStarGifts, ClientError> {
    client
        .invoke(
            &functions::PaymentsGetStarGifts { hash },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_unique_star_gift(
    client: Arc<Client>,
    slug: String,
) -> Result<types::PaymentsUniqueStarGift, ClientError> {
    client
        .invoke(
            &functions::PaymentsGetUniqueStarGift { slug },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_saved_star_gifts(
    client: Arc<Client>,
    peer: types::InputPeer,
    offset: String,
    limit: i32,
) -> Result<types::PaymentsSavedStarGifts, ClientError> {
    client
        .invoke(
            &functions::PaymentsGetSavedStarGifts {
                exclude_unsaved: false,
                exclude_saved: false,
                exclude_unlimited: false,
                exclude_unique: false,
                sort_by_value: false,
                exclude_upgradable: false,
                exclude_unupgradable: false,
                peer_color_available: false,
                exclude_hosted: false,
                peer: Box::new(peer),
                collection_id: None,
                offset,
                limit,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn convert_star_gift(
    client: Arc<Client>,
    stargift: types::InputSavedStarGift,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::PaymentsConvertStarGift {
                stargift: Box::new(stargift),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn upgrade_star_gift(
    client: Arc<Client>,
    stargift: types::InputSavedStarGift,
    keep_original_details: bool,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::PaymentsUpgradeStarGift {
                keep_original_details,
                stargift: Box::new(stargift),
            },
            Duration::from_secs(30),
        )
        .await
}

pub async fn transfer_star_gift(
    client: Arc<Client>,
    stargift: types::InputSavedStarGift,
    to_peer: types::InputPeer,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::PaymentsTransferStarGift {
                stargift: Box::new(stargift),
                to_id: Box::new(to_peer),
            },
            Duration::from_secs(30),
        )
        .await
}

pub async fn get_payment_form(
    client: Arc<Client>,
    invoice: types::InputInvoice,
    theme_params: Option<types::DataJSON>,
) -> Result<types::PaymentsPaymentForm, ClientError> {
    client
        .invoke(
            &functions::PaymentsGetPaymentForm {
                invoice: Box::new(invoice),
                theme_params: theme_params.map(Box::new),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_payment_receipt(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
) -> Result<types::PaymentsPaymentReceipt, ClientError> {
    client
        .invoke(
            &functions::PaymentsGetPaymentReceipt {
                peer: Box::new(peer),
                msg_id: message_id,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn validate_requested_info(
    client: Arc<Client>,
    invoice: types::InputInvoice,
    info: types::PaymentRequestedInfo,
    save: bool,
) -> Result<types::PaymentsValidatedRequestedInfo, ClientError> {
    client
        .invoke(
            &functions::PaymentsValidateRequestedInfo {
                save,
                invoice: Box::new(invoice),
                info: Box::new(info),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn send_payment_form(
    client: Arc<Client>,
    form_id: i64,
    invoice: types::InputInvoice,
    requested_info_id: Option<String>,
    shipping_option_id: Option<String>,
    credentials: types::InputPaymentCredentials,
    tip_amount: Option<i64>,
) -> Result<types::PaymentsPaymentResult, ClientError> {
    client
        .invoke(
            &functions::PaymentsSendPaymentForm {
                form_id,
                invoice: Box::new(invoice),
                requested_info_id,
                shipping_option_id,
                credentials: Box::new(credentials),
                tip_amount,
            },
            Duration::from_secs(30),
        )
        .await
}

pub async fn get_saved_payment_info(
    client: Arc<Client>,
) -> Result<types::PaymentsSavedInfo, ClientError> {
    client
        .invoke(&functions::PaymentsGetSavedInfo {}, Duration::from_secs(20))
        .await
}

pub async fn clear_saved_payment_info(
    client: Arc<Client>,
    credentials: bool,
    info: bool,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::PaymentsClearSavedInfo { credentials, info },
            Duration::from_secs(20),
        )
        .await
}

pub async fn export_invoice(
    client: Arc<Client>,
    invoice_media: types::InputMedia,
) -> Result<types::PaymentsExportedInvoice, ClientError> {
    client
        .invoke(
            &functions::PaymentsExportInvoice {
                invoice_media: Box::new(invoice_media),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_bank_card_data(
    client: Arc<Client>,
    number: impl Into<String>,
) -> Result<types::PaymentsBankCardData, ClientError> {
    client
        .invoke(
            &functions::PaymentsGetBankCardData {
                number: number.into(),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_premium_gift_code_options(
    client: Arc<Client>,
    boost_peer: Option<types::InputPeer>,
) -> Result<Vec<types::PremiumGiftCodeOption>, ClientError> {
    client
        .invoke(
            &functions::PaymentsGetPremiumGiftCodeOptions {
                boost_peer: boost_peer.map(Box::new),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn check_gift_code(
    client: Arc<Client>,
    slug: impl Into<String>,
) -> Result<types::PaymentsCheckedGiftCode, ClientError> {
    client
        .invoke(
            &functions::PaymentsCheckGiftCode { slug: slug.into() },
            Duration::from_secs(20),
        )
        .await
}

pub async fn apply_gift_code(
    client: Arc<Client>,
    slug: impl Into<String>,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::PaymentsApplyGiftCode { slug: slug.into() },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_giveaway_info(
    client: Arc<Client>,
    peer: types::InputPeer,
    message_id: i32,
) -> Result<types::PaymentsGiveawayInfo, ClientError> {
    client
        .invoke(
            &functions::PaymentsGetGiveawayInfo {
                peer: Box::new(peer),
                msg_id: message_id,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_stars_topup_options(
    client: Arc<Client>,
) -> Result<Vec<types::StarsTopupOption>, ClientError> {
    client
        .invoke(
            &functions::PaymentsGetStarsTopupOptions {},
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_stars_gift_options(
    client: Arc<Client>,
    user: Option<types::InputUser>,
) -> Result<Vec<types::StarsGiftOption>, ClientError> {
    client
        .invoke(
            &functions::PaymentsGetStarsGiftOptions {
                user_id: user.map(Box::new),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_stars_revenue_stats(
    client: Arc<Client>,
    peer: types::InputPeer,
    dark: bool,
    ton: bool,
) -> Result<types::PaymentsStarsRevenueStats, ClientError> {
    client
        .invoke(
            &functions::PaymentsGetStarsRevenueStats {
                dark,
                ton,
                peer: Box::new(peer),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_stars_revenue_ads_account_url(
    client: Arc<Client>,
    peer: types::InputPeer,
) -> Result<types::PaymentsStarsRevenueAdsAccountUrl, ClientError> {
    client
        .invoke(
            &functions::PaymentsGetStarsRevenueAdsAccountUrl {
                peer: Box::new(peer),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_stars_transactions_by_id(
    client: Arc<Client>,
    peer: types::InputPeer,
    transactions: Vec<types::InputStarsTransaction>,
    ton: bool,
) -> Result<types::PaymentsStarsStatus, ClientError> {
    client
        .invoke(
            &functions::PaymentsGetStarsTransactionsByID {
                ton,
                peer: Box::new(peer),
                id: transactions,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_stars_revenue_withdrawal_url(
    client: Arc<Client>,
    peer: types::InputPeer,
    amount: Option<i64>,
    password: types::InputCheckPasswordSRP,
    ton: bool,
) -> Result<types::PaymentsStarsRevenueWithdrawalUrl, ClientError> {
    client
        .invoke(
            &functions::PaymentsGetStarsRevenueWithdrawalUrl {
                ton,
                peer: Box::new(peer),
                amount,
                password: Box::new(password),
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn get_currency_rates(
    client: Arc<Client>,
) -> Result<types::PaymentsCurrencyRates, ClientError> {
    client
        .invoke(
            &functions::PaymentsGetCurrencyRates {},
            Duration::from_secs(20),
        )
        .await
}

pub async fn answer_shipping_query(
    client: Arc<Client>,
    query_id: i64,
    error: Option<String>,
    shipping_options: Option<Vec<types::ShippingOption>>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::MessagesSetBotShippingResults {
                query_id,
                error,
                shipping_options,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn answer_pre_checkout_query(
    client: Arc<Client>,
    query_id: i64,
    error: Option<String>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::MessagesSetBotPrecheckoutResults {
                success: error.is_none(),
                query_id,
                error,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn create_invoice_link(
    client: Arc<Client>,
    invoice_media: types::InputMedia,
) -> Result<String, ClientError> {
    let result = export_invoice(client, invoice_media).await?;
    match result {
        types::PaymentsExportedInvoice::PaymentsExportedInvoice(value) => Ok(value.url),
    }
}

pub async fn create_star_gift_collection(
    client: Arc<Client>,
    peer: types::InputPeer,
    title: impl Into<String>,
    gifts: Vec<types::InputSavedStarGift>,
) -> Result<types::StarGiftCollection, ClientError> {
    client
        .invoke(
            &functions::PaymentsCreateStarGiftCollection {
                peer: Box::new(peer),
                title: title.into(),
                stargift: gifts,
            },
            Duration::from_secs(20),
        )
        .await
}

#[allow(clippy::too_many_arguments)]
pub async fn update_star_gift_collection(
    client: Arc<Client>,
    peer: types::InputPeer,
    collection_id: i32,
    title: Option<String>,
    delete_gifts: Option<Vec<types::InputSavedStarGift>>,
    add_gifts: Option<Vec<types::InputSavedStarGift>>,
    order: Option<Vec<types::InputSavedStarGift>>,
) -> Result<types::StarGiftCollection, ClientError> {
    client
        .invoke(
            &functions::PaymentsUpdateStarGiftCollection {
                peer: Box::new(peer),
                collection_id,
                title,
                delete_stargift: delete_gifts,
                add_stargift: add_gifts,
                order,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn reorder_star_gift_collections(
    client: Arc<Client>,
    peer: types::InputPeer,
    order: Vec<i32>,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::PaymentsReorderStarGiftCollections {
                peer: Box::new(peer),
                order,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn delete_star_gift_collection(
    client: Arc<Client>,
    peer: types::InputPeer,
    collection_id: i32,
) -> Result<bool, ClientError> {
    client
        .invoke(
            &functions::PaymentsDeleteStarGiftCollection {
                peer: Box::new(peer),
                collection_id,
            },
            Duration::from_secs(20),
        )
        .await
}

pub async fn craft_star_gift(
    client: Arc<Client>,
    gifts: Vec<types::InputSavedStarGift>,
) -> Result<types::Updates, ClientError> {
    client
        .invoke(
            &functions::PaymentsCraftStarGift { stargift: gifts },
            Duration::from_secs(30),
        )
        .await
}

fn validate_saved_star_gift(gift: &types::InputSavedStarGift) -> Result<(), ClientError> {
    match gift {
        types::InputSavedStarGift::InputSavedStarGiftUser(value) if value.msg_id <= 0 => Err(
            ClientError::InvalidArgument("a user's saved gift requires a positive message id"),
        ),
        types::InputSavedStarGift::InputSavedStarGiftChat(value) if value.saved_id == 0 => Err(
            ClientError::InvalidArgument("a channel's saved gift requires a nonzero saved id"),
        ),
        types::InputSavedStarGift::InputSavedStarGiftSlug(value) if value.slug.is_empty() => Err(
            ClientError::InvalidArgument("a unique gift reference requires a nonempty slug"),
        ),
        _ => Ok(()),
    }
}

fn save_star_gift_request(
    is_bot: bool,
    gift: types::InputSavedStarGift,
    visible: bool,
) -> Result<functions::PaymentsSaveStarGift, ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "gift display management requires a user session",
        ));
    }
    validate_saved_star_gift(&gift)?;
    Ok(functions::PaymentsSaveStarGift {
        unsave: !visible,
        stargift: Box::new(gift),
    })
}

/// Hide a saved star gift from the profile without discarding it. The gift
/// can be shown again with [`show_star_gift`]; neither operation transfers
/// or converts it. The mutation is not retried.
pub async fn hide_star_gift(
    client: Arc<Client>,
    gift: types::InputSavedStarGift,
) -> Result<bool, ClientError> {
    let request = save_star_gift_request(client.stored().is_bot, gift, false)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(15), crate::RetryPolicy::Never)
        .await
}

/// Show a previously hidden saved star gift on the profile again. The
/// mutation is not retried.
pub async fn show_star_gift(
    client: Arc<Client>,
    gift: types::InputSavedStarGift,
) -> Result<bool, ClientError> {
    let request = save_star_gift_request(client.stored().is_bot, gift, true)?;
    client
        .invoke_with_retry(&request, Duration::from_secs(15), crate::RetryPolicy::Never)
        .await
}

fn pinned_star_gifts_request(
    is_bot: bool,
    peer: &types::InputPeer,
    gifts: &[types::InputSavedStarGift],
) -> Result<(), ClientError> {
    if is_bot {
        return Err(ClientError::InvalidArgument(
            "pinning profile gifts requires a user session",
        ));
    }
    if gifts.is_empty() {
        return Err(ClientError::InvalidArgument(
            "pinning no gifts is meaningless; pass the gifts to pin",
        ));
    }
    let concrete = match peer {
        types::InputPeer::InputPeerSelf(_) => true,
        types::InputPeer::InputPeerUser(value) => value.user_id > 0,
        types::InputPeer::InputPeerChat(value) => value.chat_id > 0,
        types::InputPeer::InputPeerChannel(value) => value.channel_id > 0,
        types::InputPeer::InputPeerChannelFromMessage(value) => value.channel_id > 0,
        types::InputPeer::InputPeerUserFromMessage(value) => value.user_id > 0,
        _ => false,
    };
    if !concrete {
        return Err(ClientError::InvalidArgument(
            "pinning profile gifts requires a concrete owner peer",
        ));
    }
    for gift in gifts {
        validate_saved_star_gift(gift)?;
    }
    Ok(())
}

/// Pin the given saved star gifts to the top of a profile, replacing the
/// pinned set with exactly this list and order. Pass every gift that
/// should stay pinned; omitted gifts are unpinned. The mutation is not
/// retried.
pub async fn set_pinned_star_gifts(
    client: Arc<Client>,
    peer: types::InputPeer,
    gifts: Vec<types::InputSavedStarGift>,
) -> Result<bool, ClientError> {
    pinned_star_gifts_request(client.stored().is_bot, &peer, &gifts)?;
    client
        .invoke_with_retry(
            &functions::PaymentsToggleStarGiftsPinnedToTop {
                peer: Box::new(peer),
                stargift: gifts,
            },
            Duration::from_secs(15),
            crate::RetryPolicy::Never,
        )
        .await
}

/// Options for [`send_star_gift`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SendStarGiftOptions {
    /// Hide the sender's name from the recipient.
    pub hide_name: bool,
    /// Also pay for the gift's upgrade to a unique gift.
    pub include_upgrade: bool,
    /// Optional congratulatory message with styled entities.
    pub message: Option<types::TextWithEntities>,
}

fn star_gift_invoice(
    peer: types::InputPeer,
    gift_id: i64,
    options: &SendStarGiftOptions,
) -> Result<types::InputInvoice, ClientError> {
    if gift_id <= 0 {
        return Err(ClientError::InvalidArgument(
            "sending a star gift requires a positive catalog gift id",
        ));
    }
    let concrete = match &peer {
        types::InputPeer::InputPeerSelf(_) => true,
        types::InputPeer::InputPeerUser(value) => value.user_id > 0,
        types::InputPeer::InputPeerUserFromMessage(value) => value.user_id > 0,
        types::InputPeer::InputPeerChat(value) => value.chat_id > 0,
        types::InputPeer::InputPeerChannel(value) => value.channel_id > 0,
        types::InputPeer::InputPeerChannelFromMessage(value) => value.channel_id > 0,
        _ => false,
    };
    if !concrete {
        return Err(ClientError::InvalidArgument(
            "sending a star gift requires a concrete recipient peer",
        ));
    }
    Ok(types::ctor::InputInvoiceStarGift {
        hide_name: options.hide_name,
        include_upgrade: options.include_upgrade,
        peer: Box::new(peer),
        gift_id,
        message: options.message.clone().map(Box::new),
    }
    .into())
}

fn payment_form_id(form: &types::PaymentsPaymentForm) -> i64 {
    match form {
        types::PaymentsPaymentForm::PaymentsPaymentForm(value) => value.form_id,
        types::PaymentsPaymentForm::PaymentsPaymentFormStars(value) => value.form_id,
        types::PaymentsPaymentForm::PaymentsPaymentFormStarGift(value) => value.form_id,
    }
}

/// Send a star gift from the catalog to a user or channel. This composes
/// the required two-step flow internally: the invoice is first turned
/// into a payment form, whose form ID is then submitted. Sending spends
/// Stars, so the payment step is never retried; if it fails after a
/// timeout, check [`get_stars_transactions`] before trying again instead
/// of risking a duplicate purchase. The raw payment result is preserved.
pub async fn send_star_gift(
    client: Arc<Client>,
    peer: types::InputPeer,
    gift_id: i64,
    options: SendStarGiftOptions,
) -> Result<types::PaymentsPaymentResult, ClientError> {
    let invoice = star_gift_invoice(peer, gift_id, &options)?;
    let form = get_payment_form(client.clone(), invoice.clone(), None).await?;
    client
        .invoke_with_retry(
            &functions::PaymentsSendStarsForm {
                form_id: payment_form_id(&form),
                invoice: Box::new(invoice),
            },
            Duration::from_secs(30),
            crate::RetryPolicy::Never,
        )
        .await
}

fn subscription_id_valid(subscription_id: &str) -> Result<(), ClientError> {
    if subscription_id.is_empty() {
        return Err(ClientError::InvalidArgument(
            "a Stars subscription operation requires a nonempty subscription id",
        ));
    }
    Ok(())
}

/// Cancel or reactivate a Telegram Stars subscription. The subscription
/// belongs to the current account; passing `cancel = false` resumes a
/// canceled one. The mutation is not retried.
pub async fn set_star_subscription_canceled(
    client: Arc<Client>,
    subscription_id: &str,
    cancel: bool,
) -> Result<bool, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "Stars subscriptions require a user session",
        ));
    }
    subscription_id_valid(subscription_id)?;
    client
        .invoke_with_retry(
            &functions::PaymentsChangeStarsSubscription {
                peer: Box::new(types::ctor::InputPeerSelf {}.into()),
                subscription_id: subscription_id.to_string(),
                canceled: Some(cancel),
            },
            Duration::from_secs(15),
            crate::RetryPolicy::Never,
        )
        .await
}

/// Reuse a Stars subscription whose renewal failed for lack of balance,
/// paying the due amount now. This spends Stars, so the request is never
/// retried; after a timeout, check the subscription state before trying
/// again.
pub async fn reuse_star_subscription(
    client: Arc<Client>,
    subscription_id: &str,
) -> Result<bool, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "Stars subscriptions require a user session",
        ));
    }
    subscription_id_valid(subscription_id)?;
    client
        .invoke_with_retry(
            &functions::PaymentsFulfillStarsSubscription {
                peer: Box::new(types::ctor::InputPeerSelf {}.into()),
                subscription_id: subscription_id.to_string(),
            },
            Duration::from_secs(15),
            crate::RetryPolicy::Never,
        )
        .await
}

fn premium_gift_invoice(
    recipient: types::InputUser,
    months: i32,
    message: Option<types::TextWithEntities>,
) -> Result<types::InputInvoice, ClientError> {
    let user_ok = match &recipient {
        types::InputUser::InputUserSelf(_) => true,
        types::InputUser::InputUser(value) => value.user_id > 0,
        types::InputUser::InputUserFromMessage(value) => value.user_id > 0,
        types::InputUser::InputUserEmpty(_) => false,
    };
    if !user_ok {
        return Err(ClientError::InvalidArgument(
            "gifting Premium requires a concrete user recipient",
        ));
    }
    if months <= 0 {
        return Err(ClientError::InvalidArgument(
            "gifting Premium requires a positive month count",
        ));
    }
    Ok(types::ctor::InputInvoicePremiumGiftStars {
        user_id: Box::new(recipient),
        months,
        message: message.map(Box::new),
    }
    .into())
}

/// Gift Telegram Premium to a user, paying with Stars. The payment-form
/// step is composed internally exactly like [`send_star_gift`], and the
/// payment is never retried because it spends Stars. The raw payment
/// result is preserved.
pub async fn gift_premium_with_stars(
    client: Arc<Client>,
    recipient: types::InputUser,
    months: i32,
    message: Option<types::TextWithEntities>,
) -> Result<types::PaymentsPaymentResult, ClientError> {
    let invoice = premium_gift_invoice(recipient, months, message)?;
    let form = get_payment_form(client.clone(), invoice.clone(), None).await?;
    client
        .invoke_with_retry(
            &functions::PaymentsSendStarsForm {
                form_id: payment_form_id(&form),
                invoice: Box::new(invoice),
            },
            Duration::from_secs(30),
            crate::RetryPolicy::Never,
        )
        .await
}

fn validate_catalog_gift_id(gift_id: i64) -> Result<(), ClientError> {
    if gift_id <= 0 {
        return Err(ClientError::InvalidArgument(
            "the operation requires a positive catalog gift id",
        ));
    }
    Ok(())
}

/// Preview the possible upgrade outcomes for a catalog gift before paying
/// for an upgrade. This is a read-only lookup; it neither buys nor
/// upgrades anything.
pub async fn get_star_gift_upgrade_preview(
    client: Arc<Client>,
    gift_id: i64,
) -> Result<types::PaymentsStarGiftUpgradePreview, ClientError> {
    validate_catalog_gift_id(gift_id)?;
    client
        .invoke_with_retry(
            &functions::PaymentsGetStarGiftUpgradePreview { gift_id },
            Duration::from_secs(15),
            crate::RetryPolicy::RetrySafe,
        )
        .await
}

/// List the attribute variants an upgrade of this catalog gift can
/// receive. This is a read-only lookup.
pub async fn get_star_gift_upgrade_variants(
    client: Arc<Client>,
    gift_id: i64,
) -> Result<types::PaymentsStarGiftUpgradeAttributes, ClientError> {
    validate_catalog_gift_id(gift_id)?;
    client
        .invoke_with_retry(
            &functions::PaymentsGetStarGiftUpgradeAttributes { gift_id },
            Duration::from_secs(15),
            crate::RetryPolicy::RetrySafe,
        )
        .await
}

/// Fetch Telegram's value information for an upgraded unique gift by its
/// slug, as found in the gift's URL. Spaces are stripped like PyroBlack
/// does, but an empty slug is rejected locally.
pub async fn get_unique_star_gift_value_info(
    client: Arc<Client>,
    slug: &str,
) -> Result<types::PaymentsUniqueStarGiftValueInfo, ClientError> {
    let slug: String = slug.chars().filter(|c| !c.is_whitespace()).collect();
    if slug.is_empty() {
        return Err(ClientError::InvalidArgument(
            "a unique gift value lookup requires a nonempty slug",
        ));
    }
    client
        .invoke_with_retry(
            &functions::PaymentsGetUniqueStarGiftValueInfo { slug },
            Duration::from_secs(15),
            crate::RetryPolicy::RetrySafe,
        )
        .await
}

/// Suggest a birthday to a contact; Telegram shows them a prompt they can
/// accept or decline. This does not change the contact's birthday
/// directly, and it cannot be used on oneself. The mutation is not
/// retried.
pub async fn suggest_birthday(
    client: Arc<Client>,
    user: types::InputUser,
    birthday: types::Birthday,
) -> Result<types::Updates, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "birthday suggestions require a user session",
        ));
    }
    let valid = match &user {
        types::InputUser::InputUser(value) => value.user_id > 0,
        types::InputUser::InputUserFromMessage(value) => value.user_id > 0,
        _ => false,
    };
    if !valid {
        return Err(ClientError::InvalidArgument(
            "birthday suggestions require a concrete contact user, not oneself",
        ));
    }
    client
        .invoke_with_retry(
            &functions::UsersSuggestBirthday {
                id: Box::new(user),
                birthday: Box::new(birthday),
            },
            Duration::from_secs(15),
            crate::RetryPolicy::Never,
        )
        .await
}

/// Permanently drop a unique gift's original details (the original
/// purchase information), paying the fee in Stars. This is irreversible:
/// the details cannot be restored afterwards. The payment is never
/// retried; after a timeout, check recent transactions before trying
/// again.
pub async fn drop_star_gift_original_details(
    client: Arc<Client>,
    gift: types::InputSavedStarGift,
) -> Result<types::PaymentsPaymentResult, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "dropping gift details requires a user session",
        ));
    }
    validate_saved_star_gift(&gift)?;
    let invoice: types::InputInvoice = types::ctor::InputInvoiceStarGiftDropOriginalDetails {
        stargift: Box::new(gift),
    }
    .into();
    let form = get_payment_form(client.clone(), invoice.clone(), None).await?;
    client
        .invoke_with_retry(
            &functions::PaymentsSendStarsForm {
                form_id: payment_form_id(&form),
                invoice: Box::new(invoice),
            },
            Duration::from_secs(30),
            crate::RetryPolicy::Never,
        )
        .await
}

/// Resale listing ordering. The two orderings are mutually exclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResaleGiftOrder {
    Price,
    Number,
}

/// Filters for [`search_gifts_for_resale`]. Currency filters are mutually
/// exclusive.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResaleGiftFilters {
    pub order: Option<ResaleGiftOrder>,
    /// Only listings usable as crafting ingredients.
    pub for_craft: bool,
    /// Only listings priced in Stars.
    pub stars_only: bool,
    /// Only listings priced in TON.
    pub ton_only: bool,
    /// Only listings sold through Fragment.
    pub fragment_only: bool,
    /// Restrict to these attributes.
    pub attributes: Vec<types::StarGiftAttributeId>,
    /// Hash of a previous attribute-filtered response, for cheap refreshes.
    pub attributes_hash: Option<i64>,
}

fn resale_search_request(
    gift_id: i64,
    filters: &ResaleGiftFilters,
    offset: String,
    limit: i32,
) -> Result<functions::PaymentsGetResaleStarGifts, ClientError> {
    validate_catalog_gift_id(gift_id)?;
    if !(1..=100).contains(&limit) {
        return Err(ClientError::InvalidArgument(
            "resale searches require a limit from 1 to 100",
        ));
    }
    let currency_filters =
        filters.stars_only as u8 + filters.ton_only as u8 + filters.fragment_only as u8;
    if currency_filters > 1 {
        return Err(ClientError::InvalidArgument(
            "resale currency filters are mutually exclusive",
        ));
    }
    Ok(functions::PaymentsGetResaleStarGifts {
        sort_by_price: matches!(filters.order, Some(ResaleGiftOrder::Price)),
        sort_by_num: matches!(filters.order, Some(ResaleGiftOrder::Number)),
        for_craft: filters.for_craft,
        stars_only: filters.stars_only,
        ton_only: filters.ton_only,
        fragment_only: filters.fragment_only,
        attributes_hash: if filters.attributes.is_empty() {
            None
        } else {
            filters.attributes_hash
        },
        gift_id,
        attributes: if filters.attributes.is_empty() {
            None
        } else {
            Some(filters.attributes.clone())
        },
        offset,
        limit,
    })
}

/// Search resale listings for a catalog gift. The raw response preserves
/// the next-offset continuation token, attribute counters, and associated
/// users and chats. This is a read-only lookup; pass the returned offset
/// for the next page.
pub async fn search_gifts_for_resale(
    client: Arc<Client>,
    gift_id: i64,
    filters: ResaleGiftFilters,
    offset: String,
    limit: i32,
) -> Result<types::PaymentsResaleStarGifts, ClientError> {
    let request = resale_search_request(gift_id, &filters, offset, limit)?;
    client
        .invoke_with_retry(
            &request,
            Duration::from_secs(20),
            crate::RetryPolicy::RetrySafe,
        )
        .await
}

/// Put one of your unique gifts up for resale at the given price, or
/// delist it by passing `None`. The mutation is not retried.
pub async fn set_star_gift_resale_price(
    client: Arc<Client>,
    gift: types::InputSavedStarGift,
    price: Option<types::StarsAmount>,
) -> Result<types::Updates, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "gift resale requires a user session",
        ));
    }
    validate_saved_star_gift(&gift)?;
    let resell_amount = price.unwrap_or_else(|| {
        types::ctor::StarsAmount {
            amount: 0,
            nanos: 0,
        }
        .into()
    });
    client
        .invoke_with_retry(
            &functions::PaymentsUpdateStarGiftPrice {
                stargift: Box::new(gift),
                resell_amount: Box::new(resell_amount),
            },
            Duration::from_secs(15),
            crate::RetryPolicy::Never,
        )
        .await
}

/// Fetch the live state of a star gift auction, including current bids.
/// Pass the version of a previously fetched state so Telegram can answer
/// cheaply when nothing changed; zero always fetches. Read-only.
pub async fn get_star_gift_auction_state(
    client: Arc<Client>,
    auction: types::InputStarGiftAuction,
    version: i32,
) -> Result<types::PaymentsStarGiftAuctionState, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "gift auctions require a user session",
        ));
    }
    client
        .invoke_with_retry(
            &functions::PaymentsGetStarGiftAuctionState {
                auction: Box::new(auction),
                version,
            },
            Duration::from_secs(15),
            crate::RetryPolicy::RetrySafe,
        )
        .await
}

/// List currently active star gift auctions. Pass the hash of a previous
/// response for cheap refreshes. Read-only.
pub async fn get_star_gift_active_auctions(
    client: Arc<Client>,
    hash: i64,
) -> Result<types::PaymentsStarGiftActiveAuctions, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "gift auctions require a user session",
        ));
    }
    client
        .invoke_with_retry(
            &functions::PaymentsGetStarGiftActiveAuctions { hash },
            Duration::from_secs(15),
            crate::RetryPolicy::RetrySafe,
        )
        .await
}

fn auction_bid_invoice(
    gift_id: i64,
    bid_amount: i64,
    peer: Option<types::InputPeer>,
    hide_name: bool,
    update_bid: bool,
    message: Option<types::TextWithEntities>,
) -> Result<types::InputInvoice, ClientError> {
    validate_catalog_gift_id(gift_id)?;
    if bid_amount <= 0 {
        return Err(ClientError::InvalidArgument(
            "an auction bid requires a positive Stars amount",
        ));
    }
    if !update_bid && peer.is_none() {
        return Err(ClientError::InvalidArgument(
            "placing a new auction bid requires the recipient peer",
        ));
    }
    Ok(types::ctor::InputInvoiceStarGiftAuctionBid {
        hide_name,
        update_bid,
        peer: peer.map(Box::new),
        gift_id,
        bid_amount,
        message: message.map(Box::new),
    }
    .into())
}

async fn pay_auction_bid(
    client: Arc<Client>,
    invoice: types::InputInvoice,
) -> Result<types::PaymentsPaymentResult, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "gift auctions require a user session",
        ));
    }
    let form = get_payment_form(client.clone(), invoice.clone(), None).await?;
    client
        .invoke_with_retry(
            &functions::PaymentsSendStarsForm {
                form_id: payment_form_id(&form),
                invoice: Box::new(invoice),
            },
            Duration::from_secs(30),
            crate::RetryPolicy::Never,
        )
        .await
}

/// Place a new bid in a star gift auction, optionally hiding your name
/// and attaching a message for the recipient. Bidding spends Stars if
/// you win, so the payment is never retried; after a timeout, check the
/// auction state before trying again.
pub async fn place_gift_auction_bid(
    client: Arc<Client>,
    gift_id: i64,
    bid_amount: i64,
    recipient: types::InputPeer,
    hide_name: bool,
    message: Option<types::TextWithEntities>,
) -> Result<types::PaymentsPaymentResult, ClientError> {
    let invoice = auction_bid_invoice(
        gift_id,
        bid_amount,
        Some(recipient),
        hide_name,
        false,
        message,
    )?;
    pay_auction_bid(client, invoice).await
}

/// Increase an existing auction bid. The payment is never retried; after
/// a timeout, check the auction state before trying again.
pub async fn increase_gift_auction_bid(
    client: Arc<Client>,
    gift_id: i64,
    bid_amount: i64,
) -> Result<types::PaymentsPaymentResult, ClientError> {
    let invoice = auction_bid_invoice(gift_id, bid_amount, None, false, true, None)?;
    pay_auction_bid(client, invoice).await
}

/// Offer to buy a unique gift from its owner at the given price. The
/// offer is binding for `duration` seconds and appears as a message the
/// owner can accept or decline. `allow_paid_stars` caps how much of the
/// price may be covered by paid-message Stars. The mutation is not
/// retried.
pub async fn send_gift_purchase_offer(
    client: Arc<Client>,
    owner: types::InputPeer,
    slug: &str,
    price: types::StarsAmount,
    duration: i32,
    allow_paid_stars: Option<i64>,
) -> Result<types::Updates, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "gift purchase offers require a user session",
        ));
    }
    if slug.is_empty() {
        return Err(ClientError::InvalidArgument(
            "a purchase offer requires the unique gift's slug",
        ));
    }
    if duration <= 0 {
        return Err(ClientError::InvalidArgument(
            "a purchase offer requires a positive duration in seconds",
        ));
    }
    client
        .invoke_with_retry(
            &functions::PaymentsSendStarGiftOffer {
                peer: Box::new(owner),
                slug: slug.to_string(),
                price: Box::new(price),
                duration,
                random_id: rand::random(),
                allow_paid_stars,
            },
            Duration::from_secs(15),
            crate::RetryPolicy::Never,
        )
        .await
}

/// Accept or decline a gift purchase offer received as a message. The
/// mutation is not retried.
pub async fn process_gift_purchase_offer(
    client: Arc<Client>,
    offer_message_id: i32,
    accept: bool,
) -> Result<types::Updates, ClientError> {
    if client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "gift purchase offers require a user session",
        ));
    }
    if offer_message_id <= 0 {
        return Err(ClientError::InvalidArgument(
            "processing an offer requires a positive message id",
        ));
    }
    client
        .invoke_with_retry(
            &functions::PaymentsResolveStarGiftOffer {
                decline: !accept,
                offer_msg_id: offer_message_id,
            },
            Duration::from_secs(15),
            crate::RetryPolicy::Never,
        )
        .await
}

/// Fetch the account's TON balance in one cheap request. Telegram only
/// exposes this through the transaction-list method, so the balance is
/// read with an empty page, exactly as PyroBlack does. Read-only.
pub async fn get_ton_balance(client: Arc<Client>) -> Result<types::StarsAmount, ClientError> {
    let status = get_stars_transactions(
        client,
        types::ctor::InputPeerSelf {}.into(),
        String::new(),
        0,
        false,
        false,
        false,
        true,
    )
    .await?;
    let types::PaymentsStarsStatus::PaymentsStarsStatus(value) = status;
    Ok(*value.balance)
}

/// Transfer Stars from a connected business account to the bot that
/// manages it. The payment-form step is composed internally exactly like
/// [`send_star_gift`], and the transfer is never retried because it moves
/// Stars; after a timeout, check recent transactions on both accounts
/// before trying again. Bots only.
pub async fn transfer_business_account_stars(
    client: Arc<Client>,
    bot: types::InputUser,
    stars: i64,
) -> Result<types::PaymentsPaymentResult, ClientError> {
    if !client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "business account transfers require a bot session",
        ));
    }
    if stars <= 0 {
        return Err(ClientError::InvalidArgument(
            "a business Stars transfer requires a positive amount",
        ));
    }
    let recipient_ok = match &bot {
        types::InputUser::InputUserSelf(_) => true,
        types::InputUser::InputUser(value) => value.user_id > 0,
        types::InputUser::InputUserFromMessage(value) => value.user_id > 0,
        types::InputUser::InputUserEmpty(_) => false,
    };
    if !recipient_ok {
        return Err(ClientError::InvalidArgument(
            "a business Stars transfer requires a concrete bot recipient",
        ));
    }
    let invoice: types::InputInvoice = types::ctor::InputInvoiceBusinessBotTransferStars {
        bot: Box::new(bot),
        stars,
    }
    .into();
    let form = get_payment_form(client.clone(), invoice.clone(), None).await?;
    client
        .invoke_with_retry(
            &functions::PaymentsSendStarsForm {
                form_id: payment_form_id(&form),
                invoice: Box::new(invoice),
            },
            Duration::from_secs(30),
            crate::RetryPolicy::Never,
        )
        .await
}

/// Everything needed to price an invoice: currency and line items plus
/// the optional purchase data collection flags.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InvoiceDetails {
    /// Three-letter ISO 4217 currency code, or `XTR` for Telegram Stars.
    pub currency: String,
    pub prices: Vec<types::LabeledPrice>,
    pub test: bool,
    pub name_requested: bool,
    pub phone_requested: bool,
    pub email_requested: bool,
    pub shipping_address_requested: bool,
    pub flexible: bool,
    pub phone_to_provider: bool,
    pub email_to_provider: bool,
    pub recurring: bool,
    pub max_tip_amount: Option<i64>,
    pub suggested_tip_amounts: Option<Vec<i64>>,
    pub terms_url: Option<String>,
    /// Seconds between recurring charges for subscription invoices.
    pub subscription_period: Option<i32>,
}

fn invoice_wire(details: &InvoiceDetails) -> Result<types::Invoice, ClientError> {
    if details.currency.len() != 3 {
        return Err(ClientError::InvalidArgument(
            "an invoice requires a three-letter currency code such as USD or XTR",
        ));
    }
    if details.prices.is_empty() {
        return Err(ClientError::InvalidArgument(
            "an invoice requires at least one price line item",
        ));
    }
    let invalid_price = details.prices.iter().any(|price| {
        let types::LabeledPrice::LabeledPrice(value) = price;
        value.label.is_empty() || value.amount <= 0
    });
    if invalid_price {
        return Err(ClientError::InvalidArgument(
            "invoice line items require nonempty labels and positive amounts",
        ));
    }
    Ok(types::ctor::Invoice {
        test: details.test,
        name_requested: details.name_requested,
        phone_requested: details.phone_requested,
        email_requested: details.email_requested,
        shipping_address_requested: details.shipping_address_requested,
        flexible: details.flexible,
        phone_to_provider: details.phone_to_provider,
        email_to_provider: details.email_to_provider,
        recurring: details.recurring,
        currency: details.currency.clone(),
        prices: details.prices.clone(),
        max_tip_amount: details.max_tip_amount,
        suggested_tip_amounts: details.suggested_tip_amounts.clone(),
        terms_url: details.terms_url.clone(),
        subscription_period: details.subscription_period,
    }
    .into())
}

/// Optional invoice presentation and provider data for [`send_invoice`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InvoicePresentation {
    pub photo: Option<types::InputWebDocument>,
    /// Payment provider token name, empty for Telegram Stars invoices.
    pub provider: Option<String>,
    /// Provider-specific JSON data; required by the wire format.
    pub provider_data: Option<String>,
    pub start_param: Option<String>,
    pub extended_media: Option<types::InputMedia>,
}

fn invoice_media(
    title: &str,
    description: &str,
    payload: &[u8],
    details: &InvoiceDetails,
    presentation: &InvoicePresentation,
) -> Result<types::InputMedia, ClientError> {
    if title.is_empty() || description.is_empty() {
        return Err(ClientError::InvalidArgument(
            "an invoice requires a nonempty title and description",
        ));
    }
    if payload.is_empty() {
        return Err(ClientError::InvalidArgument(
            "an invoice requires a nonempty bot payload for payment reconciliation",
        ));
    }
    let invoice = invoice_wire(details)?;
    Ok(types::ctor::InputMediaInvoice {
        title: title.to_string(),
        description: description.to_string(),
        photo: presentation.photo.clone().map(Box::new),
        invoice: Box::new(invoice),
        payload: crate::tl::primitives::TlBytes(payload.to_vec()),
        provider: presentation.provider.clone(),
        provider_data: Box::new(
            types::ctor::DataJSON {
                data: presentation.provider_data.clone().unwrap_or_default(),
            }
            .into(),
        ),
        start_param: presentation.start_param.clone(),
        extended_media: presentation.extended_media.clone().map(Box::new),
    }
    .into())
}

/// Send a payment invoice to a chat. This composes the invoice media
/// constructor with the existing media-send pipeline, so captions,
/// replies, scheduling, and sender selection behave exactly like other
/// media sends. Telegram enforces provider eligibility; Stars invoices
/// use the `XTR` currency with an empty provider. The mutation is not
/// retried.
pub async fn send_invoice(
    client: Arc<Client>,
    peer: types::InputPeer,
    title: &str,
    description: &str,
    payload: &[u8],
    details: InvoiceDetails,
    presentation: InvoicePresentation,
) -> Result<Option<i32>, ClientError> {
    let media = invoice_media(title, description, payload, &details, &presentation)?;
    crate::methods::messages::send_input_media(client, peer, media, String::new(), None).await
}

/// Cancel or restore a user's Telegram Stars subscription as the bot that
/// issued it. `restore` reverses a previous cancellation; it does not
/// refund past payments. Requires a bot session, and the mutation is not
/// retried because charging state is externally visible.
pub async fn edit_user_star_subscription(
    client: Arc<Client>,
    user: types::InputUser,
    charge_id: &str,
    restore: bool,
) -> Result<bool, ClientError> {
    if !client.stored().is_bot {
        return Err(ClientError::InvalidArgument(
            "editing user subscriptions requires a bot session",
        ));
    }
    if charge_id.is_empty() {
        return Err(ClientError::InvalidArgument(
            "a subscription charge id must not be empty",
        ));
    }
    client
        .invoke_with_retry(
            &functions::PaymentsBotCancelStarsSubscription {
                restore,
                user_id: Box::new(user),
                charge_id: charge_id.to_string(),
            },
            Duration::from_secs(20),
            crate::RetryPolicy::Never,
        )
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tl::{TlRead, TlWrite};

    fn user_gift(msg_id: i32) -> types::InputSavedStarGift {
        types::ctor::InputSavedStarGiftUser { msg_id }.into()
    }

    #[test]
    fn bot_subscription_edit_wire_round_trip() {
        use crate::tl::{TlRead, TlWrite};
        let user: types::InputUser = types::ctor::InputUser {
            user_id: 55,
            access_hash: 3,
        }
        .into();
        let request = functions::PaymentsBotCancelStarsSubscription {
            restore: true,
            user_id: Box::new(user),
            charge_id: "charge-1".into(),
        };
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::PaymentsBotCancelStarsSubscription::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert!(decoded.restore);
        assert_eq!(decoded.charge_id, "charge-1");
    }

    #[test]
    fn invoice_media_validates_and_builds_wire_shape() {
        let details = InvoiceDetails {
            currency: "XTR".to_string(),
            prices: vec![types::ctor::LabeledPrice {
                label: "item".to_string(),
                amount: 100,
            }
            .into()],
            ..Default::default()
        };
        let media =
            invoice_media("title", "desc", b"payload-1", &details, &Default::default()).unwrap();
        let types::InputMedia::InputMediaInvoice(value) = &media else {
            panic!("expected invoice media");
        };
        assert_eq!(value.title, "title");
        assert_eq!(value.payload.0, b"payload-1");
        let types::Invoice::Invoice(invoice) = &*value.invoice;
        assert_eq!(invoice.currency, "XTR");
        assert_eq!(invoice.prices.len(), 1);

        assert!(invoice_media("", "desc", b"p", &details, &Default::default()).is_err());
        assert!(invoice_media("t", "desc", b"", &details, &Default::default()).is_err());
        let bad_currency = InvoiceDetails {
            currency: "US".to_string(),
            ..details.clone()
        };
        assert!(invoice_media("t", "d", b"p", &bad_currency, &Default::default()).is_err());
        let no_prices = InvoiceDetails {
            currency: "USD".to_string(),
            ..Default::default()
        };
        assert!(invoice_media("t", "d", b"p", &no_prices, &Default::default()).is_err());

        use crate::tl::{TlRead, TlWrite};
        let bytes = media.write_vec();
        let mut body = bytes.as_slice();
        let decoded = types::InputMedia::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert!(matches!(decoded, types::InputMedia::InputMediaInvoice(_)));
    }

    #[test]
    fn business_transfer_invoice_wire_roundtrip() {
        use crate::tl::{TlRead, TlWrite};
        let invoice: types::InputInvoice = types::ctor::InputInvoiceBusinessBotTransferStars {
            bot: Box::new(types::ctor::InputUserSelf {}.into()),
            stars: 750,
        }
        .into();
        let request = functions::PaymentsSendStarsForm {
            form_id: 3,
            invoice: Box::new(invoice),
        };
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::PaymentsSendStarsForm::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.form_id, 3);
        let types::InputInvoice::InputInvoiceBusinessBotTransferStars(value) = &*decoded.invoice
        else {
            panic!("expected business transfer invoice");
        };
        assert_eq!(value.stars, 750);
    }

    #[test]
    fn purchase_offer_wire_roundtrip() {
        use crate::tl::{TlRead, TlWrite};
        let request = functions::PaymentsResolveStarGiftOffer {
            decline: true,
            offer_msg_id: 42,
        };
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::PaymentsResolveStarGiftOffer::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert!(decoded.decline);
        assert_eq!(decoded.offer_msg_id, 42);

        let offer = functions::PaymentsSendStarGiftOffer {
            peer: Box::new(types::ctor::InputPeerSelf {}.into()),
            slug: "gift-slug".to_string(),
            price: Box::new(
                types::ctor::StarsAmount {
                    amount: 500,
                    nanos: 0,
                }
                .into(),
            ),
            duration: 3600,
            random_id: -7,
            allow_paid_stars: Some(100),
        };
        let bytes = offer.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::PaymentsSendStarGiftOffer::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.slug, "gift-slug");
        assert_eq!(decoded.duration, 3600);
        assert_eq!(decoded.allow_paid_stars, Some(100));
    }

    #[test]
    fn auction_bid_invoice_distinguishes_new_and_updated_bids() {
        let peer: types::InputPeer = types::ctor::InputPeerSelf {}.into();
        let placed = auction_bid_invoice(42, 500, Some(peer), true, false, None).unwrap();
        let types::InputInvoice::InputInvoiceStarGiftAuctionBid(value) = &placed else {
            panic!("expected auction bid invoice");
        };
        assert!(!value.update_bid);
        assert!(value.peer.is_some());
        assert!(value.hide_name);
        assert_eq!(value.bid_amount, 500);

        let raised = auction_bid_invoice(42, 900, None, false, true, None).unwrap();
        let types::InputInvoice::InputInvoiceStarGiftAuctionBid(value) = &raised else {
            panic!("expected auction bid invoice");
        };
        assert!(value.update_bid);
        assert!(value.peer.is_none());

        assert!(auction_bid_invoice(0, 500, None, false, true, None).is_err());
        assert!(auction_bid_invoice(42, 0, None, false, true, None).is_err());
        assert!(auction_bid_invoice(42, 500, None, false, false, None).is_err());
    }

    #[test]
    fn resale_search_validates_exclusive_filters() {
        let request = resale_search_request(
            42,
            &ResaleGiftFilters {
                order: Some(ResaleGiftOrder::Price),
                stars_only: true,
                ..Default::default()
            },
            String::new(),
            50,
        )
        .unwrap();
        assert!(request.sort_by_price);
        assert!(!request.sort_by_num);
        assert!(request.stars_only);
        assert!(request.attributes.is_none());
        use crate::tl::{TlRead, TlWrite};
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::PaymentsGetResaleStarGifts::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.gift_id, 42);

        let conflicting = ResaleGiftFilters {
            stars_only: true,
            ton_only: true,
            ..Default::default()
        };
        assert!(resale_search_request(42, &conflicting, String::new(), 50).is_err());
        assert!(
            resale_search_request(0, &ResaleGiftFilters::default(), String::new(), 50).is_err()
        );
        assert!(
            resale_search_request(42, &ResaleGiftFilters::default(), String::new(), 0).is_err()
        );
        assert!(
            resale_search_request(42, &ResaleGiftFilters::default(), String::new(), 101).is_err()
        );
    }

    #[test]
    fn gift_lookup_validation_and_slug_cleanup() {
        assert!(validate_catalog_gift_id(1).is_ok());
        assert!(validate_catalog_gift_id(0).is_err());
        assert!(validate_catalog_gift_id(-9).is_err());

        use crate::tl::{TlRead, TlWrite};
        let request = functions::PaymentsGetUniqueStarGiftValueInfo {
            slug: "abc-123".to_string(),
        };
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::PaymentsGetUniqueStarGiftValueInfo::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.slug, "abc-123");
    }

    #[test]
    fn premium_gift_invoice_validates_recipient_and_months() {
        let recipient: types::InputUser = types::ctor::InputUser {
            user_id: 4_000_000_060,
            access_hash: 3,
        }
        .into();
        let invoice = premium_gift_invoice(recipient, 12, None).unwrap();
        let types::InputInvoice::InputInvoicePremiumGiftStars(value) = &invoice else {
            panic!("expected premium gift invoice");
        };
        assert_eq!(value.months, 12);
        assert!(value.message.is_none());

        assert!(premium_gift_invoice(
            types::ctor::InputUser {
                user_id: 0,
                access_hash: 0
            }
            .into(),
            12,
            None
        )
        .is_err());
        assert!(premium_gift_invoice(types::ctor::InputUserSelf {}.into(), 0, None).is_err());
        assert!(premium_gift_invoice(types::ctor::InputUserSelf {}.into(), -3, None).is_err());
        assert!(premium_gift_invoice(types::ctor::InputUserSelf {}.into(), 6, None).is_ok());
        assert!(subscription_id_valid("abc").is_ok());
        assert!(subscription_id_valid("").is_err());
    }

    #[test]
    fn star_gift_invoice_validates_and_preserves_options() {
        let peer: types::InputPeer = types::ctor::InputPeerUser {
            user_id: 4_000_000_040,
            access_hash: 2,
        }
        .into();
        let options = SendStarGiftOptions {
            hide_name: true,
            include_upgrade: true,
            message: Some(
                types::ctor::TextWithEntities {
                    text: "happy birthday".to_string(),
                    entities: vec![],
                }
                .into(),
            ),
        };
        let invoice = star_gift_invoice(peer.clone(), 9001, &options).unwrap();
        let types::InputInvoice::InputInvoiceStarGift(value) = &invoice else {
            panic!("expected star gift invoice");
        };
        assert!(value.hide_name);
        assert!(value.include_upgrade);
        assert_eq!(value.gift_id, 9001);
        assert!(value.message.is_some());

        assert!(star_gift_invoice(peer.clone(), 0, &options).is_err());
        assert!(star_gift_invoice(peer, -1, &options).is_err());
        let empty: types::InputPeer = types::ctor::InputPeerEmpty {}.into();
        assert!(star_gift_invoice(empty, 9001, &options).is_err());

        use crate::tl::{TlRead, TlWrite};
        let request = functions::PaymentsSendStarsForm {
            form_id: 5,
            invoice: Box::new(invoice),
        };
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::PaymentsSendStarsForm::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.form_id, 5);
    }

    #[test]
    fn star_gift_visibility_roundtrips_and_validates() {
        let request = save_star_gift_request(false, user_gift(42), false).unwrap();
        assert!(request.unsave);
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::PaymentsSaveStarGift::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert!(decoded.unsave);

        let shown = save_star_gift_request(false, user_gift(42), true).unwrap();
        assert!(!shown.unsave);
        assert!(save_star_gift_request(true, user_gift(42), true).is_err());
        assert!(save_star_gift_request(false, user_gift(0), true).is_err());
        assert!(save_star_gift_request(false, user_gift(-3), true).is_err());
        let slug: types::InputSavedStarGift = types::ctor::InputSavedStarGiftSlug {
            slug: String::new(),
        }
        .into();
        assert!(save_star_gift_request(false, slug, true).is_err());
        let chat_gift: types::InputSavedStarGift = types::ctor::InputSavedStarGiftChat {
            peer: Box::new(types::ctor::InputPeerSelf {}.into()),
            saved_id: 0,
        }
        .into();
        assert!(save_star_gift_request(false, chat_gift, true).is_err());
    }

    #[test]
    fn pinned_star_gifts_validate_owner_and_entries() {
        let peer: types::InputPeer = types::ctor::InputPeerSelf {}.into();
        assert!(pinned_star_gifts_request(false, &peer, &[user_gift(7)]).is_ok());
        assert!(pinned_star_gifts_request(true, &peer, &[user_gift(7)]).is_err());
        assert!(pinned_star_gifts_request(false, &peer, &[]).is_err());
        assert!(pinned_star_gifts_request(false, &peer, &[user_gift(0)]).is_err());
        let empty: types::InputPeer = types::ctor::InputPeerEmpty {}.into();
        assert!(pinned_star_gifts_request(false, &empty, &[user_gift(7)]).is_err());

        let request = functions::PaymentsToggleStarGiftsPinnedToTop {
            peer: Box::new(peer),
            stargift: vec![user_gift(7)],
        };
        let bytes = request.write_vec();
        let mut body = bytes.as_slice();
        let decoded = functions::PaymentsToggleStarGiftsPinnedToTop::read_body(&mut body).unwrap();
        assert!(body.is_empty());
        assert_eq!(decoded.stargift.len(), 1);
    }
}
