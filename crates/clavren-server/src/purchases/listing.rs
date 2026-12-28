/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/23 10:48:19.328998
+ Revised: 	2026/12/28 22:23:00.667368
*/

//! The administrator's list of purchases: narrowed by state, product and customer, newest first,
//! with the licences each paid for.

use sqlx::PgExecutor;
use uuid::Uuid;

use super::repository::select_purchases;
use super::{Purchase, State};
use crate::http::pagination::Cursor;

/// What the list can be narrowed to.
#[derive(Debug, Default)]
pub struct Filter {
    pub state: Option<State>,
    pub product: Option<Uuid>,
    /// An `ILIKE` pattern on the customer's name or email.
    pub pattern: Option<String>,
    /// Only what waits for the seller: a dispute nobody has won or lost, or money owed back because
    /// the product was gone and no key could be issued.
    pub waiting: bool,
}

/// Newest first (IDs are UUIDv7, so ID order is the order they started in), after `cursor`.
pub async fn page(
    executor: impl PgExecutor<'_>,
    filter: &Filter,
    cursor: Option<&Cursor>,
    count: i64,
) -> Result<Vec<Purchase>, sqlx::Error> {
    sqlx::query_as(select_purchases!(
        "WHERE ($1::text IS NULL
                OR ($1 = 'paid' AND paid_at IS NOT NULL)
                OR ($1 = 'ended' AND paid_at IS NULL AND ended_at IS NOT NULL)
                OR ($1 = 'pending' AND paid_at IS NULL AND ended_at IS NULL))
           AND ($2::uuid IS NULL OR product_id = $2)
           AND ($3::text IS NULL OR customer_id IN (SELECT id FROM customers WHERE name ILIKE $3 OR email ILIKE $3))
           AND ($4::uuid IS NULL OR id < $4)
           AND (NOT $6
                OR (disputed_at IS NOT NULL AND dispute_lost_at IS NULL)
                OR (paid_at IS NOT NULL AND product_id IS NULL AND keys_collected_at IS NULL
                    AND dispute_lost_at IS NULL
                    AND (refunded_amount = 0 OR refunded_amount < quantity * unit_amount)
                    AND NOT EXISTS (SELECT 1 FROM licenses WHERE purchase_id = purchases.id)))
         ORDER BY id DESC LIMIT $5"
    ))
    .bind(filter.state.map(State::as_str))
    .bind(filter.product)
    .bind(filter.pattern.as_deref())
    .bind(cursor.map(|cursor| cursor.id))
    .bind(count)
    .bind(filter.waiting)
    .fetch_all(executor)
    .await
}

/// The licences each of `purchases` paid for, as `(purchase, licence)`, oldest licence first.
pub async fn licences_of(executor: impl PgExecutor<'_>, purchases: &[Uuid]) -> Result<Vec<(Uuid, Uuid)>, sqlx::Error> {
    sqlx::query_as("SELECT purchase_id, id FROM licenses WHERE purchase_id = ANY($1) ORDER BY id")
        .bind(purchases)
        .fetch_all(executor)
        .await
}
