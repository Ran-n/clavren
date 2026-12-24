// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:49.044649
//+ Revised: 	2026/11/22 00:10:49.044649
// -----------------------------------------------------------------------------

//! The Issue panel's remembered customer, kept in step with the customers table.

use sqlx::PgExecutor;
use uuid::Uuid;

/// Removes `customer` from every admin's remembered Issue panel, in the caller's transaction, so
/// deleting a customer leaves no ID of theirs behind.
pub async fn forget_customer(executor: impl PgExecutor<'_>, customer: Uuid) -> Result<u64, sqlx::Error> {
    let forgotten = sqlx::query(
        "UPDATE admin_preferences SET preferences = preferences #- '{tables,licences,issue,customer}'
         WHERE preferences #>> '{tables,licences,issue,customer}' = $1::text",
    )
    .bind(customer)
    .execute(executor)
    .await?;
    Ok(forgotten.rows_affected())
}
