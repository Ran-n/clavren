// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:49.911078
//+ Revised: 	2026/11/22 00:10:49.911078
// -----------------------------------------------------------------------------

//! The licence list's search: the conditions a filter makes, the SQL of one page in each order,
//! and the cursors that continue a page.

use std::sync::LazyLock;

use chrono::DateTime;
use sqlx::postgres::PgArguments;
use sqlx::query::QueryAs;
use sqlx::{PgExecutor, Postgres};

use super::LicenceRow;
use super::filter::{Criteria, Filter, Order};
use super::repository::SELECT_LICENCES;
use crate::http::pagination::Cursor;

/// How many parameters one set of [`Criteria`] takes.
const CRITERIA: usize = 8;
/// The parameter holding `now` in a [`page`] query, after the two sets of criteria ($1 to $16).
const NOW: usize = 2 * CRITERIA + 1;

/// What each [`Criteria`] field matches, from its first parameter `$n` on: the condition, and the
/// parameters that leave it unset when all are `NULL`.
fn matches(n: usize) -> [(String, Vec<usize>); 6] {
    let (product, customer, state, expiry, key, id, pattern) = (n, n + 1, n + 2, n + 3, n + 4, n + 5, n + 6);
    let test = n + 7;
    [
        (format!("l.product_id = ${product}::uuid"), vec![product]),
        (format!("l.customer_id = ${customer}::uuid"), vec![customer]),
        (format!("s.state = ${state}::text"), vec![state]),
        (expiry_condition(expiry), vec![expiry]),
        (text_condition(key, id, pattern), vec![key, id, pattern]),
        (format!("l.is_test = ${test}::boolean"), vec![test]),
    ]
}

/// The expiry criterion: permanent, expiring within 30 days, or already expired.
fn expiry_condition(expiry: usize) -> String {
    format!(
        "(${expiry}::text = 'permanent' AND l.expires_at IS NULL)
         OR (${expiry} = 'expiring' AND l.expires_at > ${NOW}::timestamptz
             AND l.expires_at <= ${NOW} + interval '30 days')
         OR (${expiry} = 'expired' AND l.expires_at <= ${NOW})"
    )
}

/// The search criterion: a key's lookup hash, a licence ID, or part of the customer's name or email.
fn text_condition(key: usize, id: usize, pattern: usize) -> String {
    format!(
        "l.key_lookup = ${key}::bytea OR l.id = ${id}::uuid
         OR c.name ILIKE ${pattern}::text OR c.email ILIKE ${pattern}"
    )
}

/// The `WHERE` condition of a [`Filter`]: every `only` criterion ($1 to $8) holds, and no `except`
/// one ($9 to $16) does. An exclusion is `NOT COALESCE(…, false)` so a licence the criterion can't
/// say anything about (no customer, no expiry) isn't hidden by it.
fn filter_condition() -> String {
    let only = matches(1).map(|(condition, params)| {
        let unset = params.iter().map(|n| format!("${n} IS NULL")).collect::<Vec<_>>().join(" AND ");
        format!("(({unset}) OR {condition})")
    });
    let except = matches(CRITERIA + 1).map(|(condition, _)| format!("NOT COALESCE({condition}, false)"));
    only.into_iter().chain(except).collect::<Vec<_>>().join("\n AND ")
}

/// A [`page`] query in each order; the cursor is $18 (key) and $19 (ID), the count $20.
static NEWEST: LazyLock<String> = LazyLock::new(|| {
    format!(
        "{SELECT_LICENCES} WHERE {} AND ($19::uuid IS NULL OR l.id < $19) ORDER BY l.id DESC LIMIT $20",
        filter_condition()
    )
});
static SOONEST_EXPIRY: LazyLock<String> = LazyLock::new(|| {
    format!(
        "{SELECT_LICENCES} WHERE {}
           AND ($19::uuid IS NULL OR (COALESCE(l.expires_at, 'infinity'), l.id) > ($18::timestamptz, $19))
         ORDER BY COALESCE(l.expires_at, 'infinity'), l.id LIMIT $20",
        filter_condition()
    )
});

fn bind_criteria<'q, O>(
    query: QueryAs<'q, Postgres, O, PgArguments>,
    criteria: &'q Criteria,
) -> QueryAs<'q, Postgres, O, PgArguments> {
    query
        .bind(criteria.product)
        .bind(criteria.customer)
        .bind(criteria.state)
        .bind(criteria.expiry)
        .bind(criteria.key_hash.as_deref())
        .bind(criteria.licence_id)
        .bind(criteria.pattern.as_deref())
        .bind(criteria.test)
}

/// The licences matching `filter`, in `order`, after `cursor`.
pub async fn page(
    executor: impl PgExecutor<'_>,
    filter: &Filter,
    order: Order,
    cursor: Option<&Cursor>,
    count: i64,
) -> Result<Vec<LicenceRow>, sqlx::Error> {
    let sql = match order {
        Order::Newest => NEWEST.as_str(),
        Order::Expiry => SOONEST_EXPIRY.as_str(),
    };
    bind_criteria(bind_criteria(sqlx::query_as(sql), &filter.only), &filter.except)
        .bind(filter.now)
        .bind(cursor.and_then(|cursor| cursor.key.clone()))
        .bind(cursor.map(|cursor| cursor.id))
        .bind(count)
        .fetch_all(executor)
        .await
}

/// Where a page in `order` ending at `licence` continues.
pub fn cursor_after(order: Order) -> impl Fn(&LicenceRow) -> Cursor {
    move |licence| match order {
        Order::Newest => Cursor { key: None, id: licence.id },
        Order::Expiry => Cursor {
            key: Some(licence.expires_at.map_or_else(|| "infinity".to_string(), |at| at.to_rfc3339())),
            id: licence.id,
        },
    }
}

pub fn cursor_fits(order: Order, cursor: &Cursor) -> bool {
    match order {
        Order::Newest => cursor.key.is_none(),
        Order::Expiry => {
            cursor.key.as_deref().is_some_and(|key| key == "infinity" || DateTime::parse_from_rfc3339(key).is_ok())
        }
    }
}
