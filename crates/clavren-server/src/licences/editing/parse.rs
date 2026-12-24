// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:49.831625
//+ Revised: 	2026/11/22 00:10:49.831625
// -----------------------------------------------------------------------------

//! Checking the changes a request asks for before any of them is written: each field becomes
//! what the database stores, and the fields asked for are named for the audit entries.

use super::{CHANGEABLE, LicenceChanges, writes};
use crate::customers::CustomerChoice;
use crate::http::error::ApiError;
use crate::http::fields;
use crate::http::patch::Patch;
use crate::licences::{MAX_NOTES, MAX_REASON};

/// [`LicenceChanges`] checked: the changes for the database, with the customer still to resolve.
#[derive(Debug)]
pub(super) struct Parsed {
    pub(super) customer: Option<Option<CustomerChoice>>,
    pub(super) changes: writes::Changes,
    pub(super) fields: Vec<&'static str>,
}

fn text(field: &str, patch: Patch<String>, max: usize) -> Result<Option<Option<String>>, ApiError> {
    match patch {
        Patch::Keep => Ok(None),
        Patch::Clear => Ok(Some(None)),
        Patch::Set(text) => Ok(Some(fields::optional(field, Some(&text), max)?)),
    }
}

pub(super) fn parse(changes: LicenceChanges) -> Result<Parsed, ApiError> {
    let customer = match changes.customer {
        Patch::Keep => None,
        Patch::Clear => Some(None),
        Patch::Set(choice) => Some(Some(choice)),
    };
    let for_writes = writes::Changes {
        customer_id: None,
        expires_at: if changes.expires_at.is_keep() { None } else { Some(changes.expires_at.apply(None)) },
        internal_notes: text("internal_notes", changes.internal_notes, MAX_NOTES)?,
        revocation_reason: text("revocation_reason", changes.revocation_reason, MAX_REASON)?,
        price: if changes.price.is_keep() { None } else { Some(changes.price.apply(None)) },
    };
    let fields = asked_fields(&customer, &for_writes);
    if fields.is_empty() {
        return Err(ApiError::invalid_request(
            "give at least one of customer, expires_at, internal_notes, revocation_reason, price",
        ));
    }
    Ok(Parsed { customer, changes: for_writes, fields })
}

/// The fields the request asks to change, in [`CHANGEABLE`]'s order.
fn asked_fields(customer: &Option<Option<CustomerChoice>>, changes: &writes::Changes) -> Vec<&'static str> {
    let asked = [
        customer.is_some(),
        changes.expires_at.is_some(),
        changes.internal_notes.is_some(),
        changes.revocation_reason.is_some(),
        changes.price.is_some(),
    ];
    CHANGEABLE.into_iter().zip(asked).filter_map(|(field, on)| on.then_some(field)).collect()
}
