/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 17:30:05.822591
+ Revised: 	2026/12/28 14:23:37.886869
*/

//! Opening Stripe's checkout page: one Checkout Session per purchase, sold by Stripe itself
//! (`managed_payments`). A session Stripe would open without that is refused, never used: the
//! administrator would become the seller, taxes included, without knowing.
//! Parameters: <https://docs.stripe.com/payments/managed-payments/update-checkout>.

use serde::Deserialize;

use super::{API_VERSION, Checkout, CheckoutPage};
use crate::config::{STRIPE_SECRET_KEY_VAR, StripeSettings};

/// Stripe's tax code for downloadable software; it must be one Managed Payments takes.
const TAX_CODE: &str = "txcd_10202000";

/// Currencies Stripe counts otherwise than ISO 4217: ISK and UGX in hundredths although they have
/// no minor unit, MGA in whole units although it has one. An amount sent as it is would charge a
/// hundredth of the price, or a hundred times it.
const COUNTED_OTHERWISE: [&str; 3] = ["ISK", "MGA", "UGX"];

#[derive(Deserialize)]
struct Session {
    id: String,
    url: Option<String>,
    managed_payments: Option<ManagedPayments>,
}

#[derive(Deserialize)]
struct ManagedPayments {
    enabled: bool,
}

#[derive(Deserialize)]
struct Refusal {
    error: RefusalDetail,
}

#[derive(Deserialize)]
struct RefusalDetail {
    message: Option<String>,
}

/// Asks Stripe for a checkout page (blocking). The purchase's ID is the idempotency key, so a
/// request Stripe already took opens the same page.
pub fn open(agent: &ureq::Agent, settings: &StripeSettings, checkout: &Checkout) -> Result<CheckoutPage, String> {
    let currency = checkout.unit_price.currency.as_str();
    if COUNTED_OTHERWISE.contains(&currency) {
        return Err(format!("prices in {currency} can't be sold through Stripe"));
    }
    let mut response = agent
        .post(format!("{}/v1/checkout/sessions", settings.api_url))
        .header("Authorization", format!("Bearer {}", settings.secret_key))
        .header("Stripe-Version", API_VERSION)
        .header("Idempotency-Key", checkout.purchase.to_string())
        .send_form(parameters(checkout))
        .map_err(|error| error.to_string())?;
    let status = response.status().as_u16();
    let text = response.body_mut().read_to_string().map_err(|error| error.to_string())?;
    if status != 200 {
        return Err(refusal(status, &text));
    }
    page(&text)
}

/// The session's parameters. Tax is included in the price, as the buy page says; the purchase's ID
/// goes on the payment too, because reports of refunds carry the payment and not the session.
fn parameters(checkout: &Checkout) -> Vec<(&'static str, String)> {
    let purchase = checkout.purchase.to_string();
    vec![
        ("mode", "payment".into()),
        ("managed_payments[enabled]", "true".into()),
        ("client_reference_id", purchase.clone()),
        ("payment_intent_data[metadata][purchase]", purchase),
        ("line_items[0][quantity]", checkout.quantity.to_string()),
        ("line_items[0][price_data][currency]", checkout.unit_price.currency.as_str().to_ascii_lowercase()),
        ("line_items[0][price_data][unit_amount]", checkout.unit_price.amount.to_string()),
        ("line_items[0][price_data][tax_behavior]", "inclusive".into()),
        ("line_items[0][price_data][product_data][name]", checkout.product_name.clone()),
        ("line_items[0][price_data][product_data][tax_code]", TAX_CODE.into()),
        ("line_items[0][price_data][product_data][metadata][code]", checkout.product_code.clone()),
        ("success_url", checkout.return_url.clone()),
        ("cancel_url", checkout.return_url.clone()),
    ]
}

/// The page in Stripe's answer, if Stripe is the seller on it.
fn page(text: &str) -> Result<CheckoutPage, String> {
    let session: Session =
        serde_json::from_str(text).map_err(|error| format!("Stripe's answer is malformed: {error}"))?;
    if !session.managed_payments.is_some_and(|managed| managed.enabled) {
        return Err("Stripe opened a checkout without Managed Payments: turn it on in Stripe's settings".into());
    }
    let url = session.url.ok_or("Stripe's checkout has no address")?;
    Ok(CheckoutPage { url, reference: session.id })
}

/// Why Stripe refused, in its own words (it masks the key in them).
fn refusal(status: u16, text: &str) -> String {
    let message = serde_json::from_str::<Refusal>(text).ok().and_then(|refusal| refusal.error.message);
    let hint = if matches!(status, 401 | 403) { format!(" (check {STRIPE_SECRET_KEY_VAR})") } else { String::new() };
    format!("Stripe answered HTTP {status}{hint}: {}", message.as_deref().unwrap_or("no reason given"))
}
