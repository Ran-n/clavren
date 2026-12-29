/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/03 04:54:16.059583
+ Revised: 	2026/12/29 17:38:20.889034
*/

//! Database access for products.

use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use super::{Product, Usage, checks};
use crate::http::pagination::Cursor;

/// The unique constraint on `products.code`.
pub const CODE_CONSTRAINT: &str = "products_code_key";

macro_rules! select_products {
    ($rest:literal) => {
        concat!(
            "SELECT id, code, name, description, message_template, is_active, accepts_applications, key_instructions,
                    key_instructions_gl, key_instructions_es, website_url, (logo_svg IS NOT NULL) AS has_logo, offline_days, trial_minutes,
                    price_amount, price_currency, sells_online, created_at, updated_at
             FROM products ",
            $rest
        )
    };
}

pub async fn insert(executor: impl PgExecutor<'_>, product: &Product) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO products
             (id, code, name, description, message_template, is_active, accepts_applications, key_instructions,
              website_url, offline_days, price_amount, price_currency, sells_online, created_at, updated_at,
              trial_minutes, key_instructions_gl, key_instructions_es)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18)",
    )
    .bind(product.id)
    .bind(&product.code)
    .bind(&product.name)
    .bind(&product.description)
    .bind(&product.message_template)
    .bind(product.is_active)
    .bind(product.accepts_applications)
    .bind(&product.key_instructions)
    .bind(&product.website_url)
    .bind(product.offline_days)
    .bind(product.price.price_amount)
    .bind(&product.price.price_currency)
    .bind(product.sells_online)
    .bind(product.created_at)
    .bind(product.updated_at)
    .bind(product.trial_minutes)
    .bind(&product.key_instructions_gl)
    .bind(&product.key_instructions_es)
    .execute(executor)
    .await?;
    Ok(())
}

pub async fn find(executor: impl PgExecutor<'_>, id: Uuid) -> Result<Option<Product>, sqlx::Error> {
    sqlx::query_as(select_products!("WHERE id = $1")).bind(id).fetch_optional(executor).await
}

/// The product, locked until the transaction ends, so two edits can't overwrite each other.
pub async fn find_for_update(connection: &mut PgConnection, id: Uuid) -> Result<Option<Product>, sqlx::Error> {
    sqlx::query_as(select_products!("WHERE id = $1 FOR UPDATE")).bind(id).fetch_optional(connection).await
}

pub async fn update(executor: impl PgExecutor<'_>, product: &Product) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE products SET code = $2, name = $3, description = $4, message_template = $5, is_active = $6,
         accepts_applications = $7, key_instructions = $8, website_url = $9, offline_days = $10,
         price_amount = $11, price_currency = $12, sells_online = $13, updated_at = $14,
         trial_minutes = $15, key_instructions_gl = $16, key_instructions_es = $17 WHERE id = $1",
    )
    .bind(product.id)
    .bind(&product.code)
    .bind(&product.name)
    .bind(&product.description)
    .bind(&product.message_template)
    .bind(product.is_active)
    .bind(product.accepts_applications)
    .bind(&product.key_instructions)
    .bind(&product.website_url)
    .bind(product.offline_days)
    .bind(product.price.price_amount)
    .bind(&product.price.price_currency)
    .bind(product.sells_online)
    .bind(product.updated_at)
    .bind(product.trial_minutes)
    .bind(&product.key_instructions_gl)
    .bind(&product.key_instructions_es)
    .execute(executor)
    .await?;
    Ok(())
}

pub async fn delete(executor: impl PgExecutor<'_>, id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM products WHERE id = $1").bind(id).execute(executor).await?;
    Ok(())
}

/// The product with this code, typed in any case as when it was given one.
pub async fn find_by_code(executor: impl PgExecutor<'_>, code: &str) -> Result<Option<Product>, sqlx::Error> {
    let Ok(code) = checks::code(code) else { return Ok(None) };
    sqlx::query_as(select_products!("WHERE code = $1")).bind(code).fetch_optional(executor).await
}

/// The active product with this code: what its key page at `/apply?product=<code>` shows.
pub async fn find_active_by_code(executor: impl PgExecutor<'_>, code: &str) -> Result<Option<Product>, sqlx::Error> {
    let Ok(code) = checks::code(code) else { return Ok(None) };
    sqlx::query_as(select_products!("WHERE code = $1 AND is_active")).bind(code).fetch_optional(executor).await
}

/// The active products that take licence applications, by name: what the application form offers.
pub async fn accepting_applications(executor: impl PgExecutor<'_>) -> Result<Vec<Product>, sqlx::Error> {
    sqlx::query_as(select_products!("WHERE is_active AND accepts_applications ORDER BY lower(name), id"))
        .fetch_all(executor)
        .await
}

/// The active products that take applications or are set to sell online, by name. Whether one that
/// sells can be paid for now is the caller's to check (it needs a payment provider).
pub async fn accepting_or_selling(executor: impl PgExecutor<'_>) -> Result<Vec<Product>, sqlx::Error> {
    sqlx::query_as(select_products!(
        "WHERE is_active AND (accepts_applications OR sells_online) ORDER BY lower(name), id"
    ))
    .fetch_all(executor)
    .await
}

/// The product's logo; `None` without one, or without the product.
pub async fn logo(executor: impl PgExecutor<'_>, id: Uuid) -> Result<Option<String>, sqlx::Error> {
    let found = sqlx::query_scalar("SELECT logo_svg FROM products WHERE id = $1").bind(id).fetch_optional(executor);
    Ok(found.await?.flatten())
}

/// The logo of the active product with this code.
pub async fn active_logo_by_code(executor: impl PgExecutor<'_>, code: &str) -> Result<Option<String>, sqlx::Error> {
    let Ok(code) = checks::code(code) else { return Ok(None) };
    let query = sqlx::query_scalar("SELECT logo_svg FROM products WHERE code = $1 AND is_active").bind(code);
    Ok(query.fetch_optional(executor).await?.flatten())
}

pub async fn set_logo(
    executor: impl PgExecutor<'_>,
    id: Uuid,
    svg: Option<&str>,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE products SET logo_svg = $2, updated_at = $3 WHERE id = $1")
        .bind(id)
        .bind(svg)
        .bind(now)
        .execute(executor)
        .await?;
    Ok(())
}

pub async fn code_exists(executor: impl PgExecutor<'_>, code: &str) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM products WHERE code = $1)").bind(code).fetch_one(executor).await
}

/// How many licences the product has, and how many of them are in use on a computer.
pub async fn usage(executor: impl PgExecutor<'_>, id: Uuid) -> Result<Usage, sqlx::Error> {
    sqlx::query_as(
        "SELECT count(*) AS licences, count(*) FILTER (WHERE s.state = 'redeemed') AS in_use
         FROM licenses l JOIN license_states s ON s.license_id = l.id
         WHERE l.product_id = $1",
    )
    .bind(id)
    .fetch_one(executor)
    .await
}

/// Products by name, after `cursor`, optionally only active or inactive ones.
pub async fn page(
    executor: impl PgExecutor<'_>,
    active: Option<bool>,
    cursor: Option<&Cursor>,
    count: i64,
) -> Result<Vec<Product>, sqlx::Error> {
    sqlx::query_as(select_products!(
        "WHERE ($1::boolean IS NULL OR is_active = $1)
           AND ($2::text IS NULL OR (lower(name), id) > (lower($2), $3))
         ORDER BY lower(name), id LIMIT $4"
    ))
    .bind(active)
    .bind(cursor.and_then(|cursor| cursor.key.clone()))
    .bind(cursor.map(|cursor| cursor.id))
    .bind(count)
    .fetch_all(executor)
    .await
}

/// Whether anyone ever tried the product: its computers are known by codes made with its own.
pub async fn has_trials(executor: impl PgExecutor<'_>, id: Uuid) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM trials WHERE product_id = $1)").bind(id).fetch_one(executor).await
}

/// Where a page ending at `product` continues.
pub fn cursor_after(product: &Product) -> Cursor {
    Cursor { key: Some(product.name.clone()), id: product.id }
}

pub async fn find_many(executor: impl PgExecutor<'_>, ids: &[Uuid]) -> Result<Vec<Product>, sqlx::Error> {
    sqlx::query_as(select_products!("WHERE id = ANY($1)")).bind(ids).fetch_all(executor).await
}

/// The product, share-locked until the transaction ends: licences can be issued for it in
/// parallel, but its code can't change meanwhile.
pub async fn find_for_share(connection: &mut PgConnection, id: Uuid) -> Result<Option<Product>, sqlx::Error> {
    sqlx::query_as(select_products!("WHERE id = $1 FOR SHARE")).bind(id).fetch_optional(connection).await
}
