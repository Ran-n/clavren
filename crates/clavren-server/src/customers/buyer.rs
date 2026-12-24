// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/23 01:27:34.950592
//+ Revised: 	2026/11/23 01:27:34.950592
// -----------------------------------------------------------------------------

//! The customer a paid purchase's keys go to: the buyer, as the payment provider names them. A
//! buyer whose email a customer already has (ignoring case) is that customer; anyone else becomes
//! a new one. Providers check addresses loosely, so a name or email that doesn't meet a
//! customer's rules is tidied rather than refused: the buyer has paid.

use sqlx::PgConnection;
use uuid::Uuid;

use super::{Customer, MAX_NAME, repository};
use crate::audit::{self, Actor, AuditAction, AuditEntry};
use crate::http::error::ApiError;
use crate::http::fields;

/// Who paid, as the provider reports them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Buyer {
    pub name: String,
    pub email: String,
}

/// A buyer who gave no usable name.
const UNNAMED: &str = "Buyer";

/// The customer for `buyer`: found by email and share-locked, or created and audited. Two
/// purchases by one new buyer paid at once get one customer: the second insert finds the first.
pub async fn for_buyer(connection: &mut PgConnection, actor: &Actor, buyer: &Buyer) -> Result<Customer, ApiError> {
    let new = new_customer(buyer, actor);
    if let Some(email) = new.email.as_deref()
        && let Some(existing) = repository::find_by_email_for_share(&mut *connection, email).await?
    {
        return Ok(existing);
    }
    if repository::insert_unless_email_taken(&mut *connection, &new).await? {
        audit::record(&mut *connection, AuditEntry::by(actor, AuditAction::CustomerCreated, new.id)).await?;
        return Ok(new);
    }
    let email = new.email.as_deref().unwrap_or_default();
    repository::find_by_email_for_share(connection, email)
        .await?
        .ok_or_else(|| ApiError::internal("a buyer's customer vanished while it was being found"))
}

/// The customer `buyer` would become: the name trimmed and cut to [`MAX_NAME`] characters
/// ([`UNNAMED`] when blank), the email kept only when it is a usable address.
fn new_customer(buyer: &Buyer, actor: &Actor) -> Customer {
    let trimmed = buyer.name.trim();
    let name = if trimmed.is_empty() { UNNAMED.to_string() } else { trimmed.chars().take(MAX_NAME).collect() };
    let email = fields::email(Some(&buyer.email)).ok().flatten();
    if email.is_none() {
        tracing::warn!("a buyer's email isn't a usable address; their customer has none");
    }
    Customer { id: Uuid::now_v7(), name, email, notes: None, created_at: actor.at, updated_at: actor.at }
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};

    use super::{Buyer, UNNAMED, new_customer};
    use crate::audit::Actor;
    use crate::customers::MAX_NAME;

    fn actor() -> Actor {
        Actor::system(Utc.with_ymd_and_hms(2026, 11, 23, 12, 0, 0).unwrap())
    }

    #[test]
    fn a_buyer_becomes_a_customer_with_their_name_and_email() {
        let customer = new_customer(&Buyer { name: "  Ana Pérez ".into(), email: "Ana@Example.com".into() }, &actor());
        assert_eq!((customer.name.as_str(), customer.email.as_deref()), ("Ana Pérez", Some("Ana@Example.com")));
    }

    #[test]
    fn a_blank_name_and_a_bad_email_are_tidied_not_refused() {
        let customer = new_customer(&Buyer { name: " ".into(), email: "not an address".into() }, &actor());
        assert_eq!((customer.name.as_str(), customer.email), (UNNAMED, None));
    }

    #[test]
    fn a_long_name_is_cut_to_the_limit() {
        let customer = new_customer(&Buyer { name: "é".repeat(MAX_NAME + 5), email: String::new() }, &actor());
        assert_eq!(customer.name.chars().count(), MAX_NAME);
    }
}
