/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 10:41:40.096177
+ Revised: 	2026/12/28 14:23:41.599458
*/

//! Database access for trials.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

/// A computer's trial: who holds it, what it used and what it was given, in seconds.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct Trial {
    pub installation_hash: Vec<u8>,
    pub used_seconds: i64,
    pub granted_seconds: i64,
    /// When the installation that holds it last asked.
    pub last_asked_at: DateTime<Utc>,
}

/// Makes sure the computer has a row, `new` if it had none, and whether it had. Of two first
/// requests at once, the second waits for the first and finds its row.
pub async fn insert_if_new(
    connection: &mut PgConnection,
    (product, computer): (Uuid, &[u8; 32]),
    new: &Trial,
) -> Result<bool, sqlx::Error> {
    let inserted = sqlx::query(
        "INSERT INTO trials (product_id, computer_hash, installation_hash, used_seconds, granted_seconds, started_at,
                             last_asked_at)
         VALUES ($1, $2, $3, $4, $5, $6, $6) ON CONFLICT (product_id, computer_hash) DO NOTHING",
    )
    .bind(product)
    .bind(computer.as_slice())
    .bind(&new.installation_hash)
    .bind(new.used_seconds)
    .bind(new.granted_seconds)
    .bind(new.last_asked_at)
    .execute(connection)
    .await?;
    Ok(inserted.rows_affected() > 0)
}

/// The computer's trial, locked until the transaction ends.
pub async fn find_for_update(
    connection: &mut PgConnection,
    (product, computer): (Uuid, &[u8; 32]),
) -> Result<Trial, sqlx::Error> {
    sqlx::query_as(
        "SELECT installation_hash, used_seconds, granted_seconds, last_asked_at FROM trials
         WHERE product_id = $1 AND computer_hash = $2 FOR UPDATE",
    )
    .bind(product)
    .bind(computer.as_slice())
    .fetch_one(connection)
    .await
}

pub async fn update(
    connection: &mut PgConnection,
    (product, computer): (Uuid, &[u8; 32]),
    trial: &Trial,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE trials SET installation_hash = $3, used_seconds = $4, granted_seconds = $5, last_asked_at = $6
         WHERE product_id = $1 AND computer_hash = $2",
    )
    .bind(product)
    .bind(computer.as_slice())
    .bind(&trial.installation_hash)
    .bind(trial.used_seconds)
    .bind(trial.granted_seconds)
    .bind(trial.last_asked_at)
    .execute(connection)
    .await?;
    Ok(())
}
