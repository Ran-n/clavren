/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:10.853558
+ Revised: 	2026/12/28 15:17:10.853558
*/

//! How many purchases were paid lately and how many are in dispute, with the newest of each: what a
//! paired device asks for in the background.

use chrono::{DateTime, Utc};
use sqlx::PgExecutor;

use crate::database::Tally;

/// The purchases paid after `since`.
pub async fn paid_since(executor: impl PgExecutor<'_>, since: DateTime<Utc>) -> Result<Tally, sqlx::Error> {
    sqlx::query_as("SELECT count(*) AS count, max(paid_at) AS newest_at FROM purchases WHERE paid_at > $1")
        .bind(since)
        .fetch_one(executor)
        .await
}

/// The disputes nobody has won or lost yet.
pub async fn open_disputes(executor: impl PgExecutor<'_>) -> Result<Tally, sqlx::Error> {
    sqlx::query_as(
        "SELECT count(*) AS count, max(disputed_at) AS newest_at FROM purchases
         WHERE disputed_at IS NOT NULL AND dispute_lost_at IS NULL",
    )
    .fetch_one(executor)
    .await
}
