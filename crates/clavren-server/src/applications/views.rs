/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/11 16:32:49.071634
+ Revised: 	2026/12/29 00:30:05.850625
*/

//! What the admin API shows of an application. The product and the licence it was approved with
//! are IDs unless expanded (`product`, `licence`, and the licence's own fields as
//! `licence.customer`…); a page is expanded with one query per field. The secret never leaves the
//! server, and neither does its hash.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use super::{ApplicationRow, State};
use crate::http::expand::{Expand, Expandable, by_id, distinct};
use crate::licences::{self, LicenceView};
use crate::products::{self, Product};

pub const EXPANDABLE: [&str; 5] =
    ["product", "licence", "licence.product", "licence.customer", "licence.active_activation"];

#[derive(Debug, Clone, Serialize)]
pub struct ApplicationView {
    pub id: Uuid,
    pub product: Expandable<Product>,
    /// The name and the email are `None` only for a reader that may not see personal data.
    pub name: Option<String>,
    pub email: Option<String>,
    pub message: Option<String>,
    /// `app` or `web`.
    pub source: String,
    pub state: State,
    pub created_at: DateTime<Utc>,
    pub decided_at: Option<DateTime<Utc>>,
    /// The licence the approval issued; `None` until approved, and once that licence is deleted.
    pub licence: Option<Expandable<LicenceView>>,
    pub rejection_reason: Option<String>,
    /// When the applicant first collected the key.
    pub key_collected_at: Option<DateTime<Utc>>,
}

impl ApplicationView {
    /// Without who applied, and without the texts they and the administrator wrote.
    pub fn without_personal_data(self) -> Self {
        Self {
            licence: self.licence.map(|it| it.map(LicenceView::without_personal_data)),
            name: None,
            email: None,
            message: None,
            rejection_reason: None,
            ..self
        }
    }
}

pub async fn present(
    pool: &PgPool,
    rows: Vec<ApplicationRow>,
    expand: &Expand,
) -> Result<Vec<ApplicationView>, sqlx::Error> {
    let products = expanded_products(pool, &rows, expand).await?;
    let licences = expanded_licences(pool, &rows, expand).await?;
    Ok(rows.into_iter().map(|row| view(row, &products, &licences)).collect())
}

/// The products the rows were made for, when the request expands them; empty otherwise.
async fn expanded_products(
    pool: &PgPool,
    rows: &[ApplicationRow],
    expand: &Expand,
) -> Result<HashMap<Uuid, Product>, sqlx::Error> {
    if !expand.has("product") {
        return Ok(HashMap::new());
    }
    let found = products::repository::find_many(pool, &distinct(rows, |row| Some(row.product_id))).await?;
    Ok(by_id(found, |product| product.id))
}

/// The licences the rows were issued, when the request expands them; empty otherwise.
async fn expanded_licences(
    pool: &PgPool,
    rows: &[ApplicationRow],
    expand: &Expand,
) -> Result<HashMap<Uuid, LicenceView>, sqlx::Error> {
    if !expand.has("licence") {
        return Ok(HashMap::new());
    }
    let found = licences::repository::find_many(pool, &distinct(rows, |row| row.license_id)).await?;
    Ok(by_id(licences::present(pool, found, &expand.nested("licence")).await?, |licence| licence.id))
}

fn view(
    row: ApplicationRow,
    products: &HashMap<Uuid, Product>,
    licences: &HashMap<Uuid, LicenceView>,
) -> ApplicationView {
    ApplicationView {
        id: row.id,
        product: Expandable::of(row.product_id, products),
        state: row.state(),
        licence: row.license_id.map(|id| Expandable::of(id, licences)),
        name: Some(row.name),
        email: Some(row.email),
        message: row.message,
        source: row.source,
        created_at: row.created_at,
        decided_at: row.decided_at,
        rejection_reason: row.rejection_reason,
        key_collected_at: row.key_collected_at,
    }
}
