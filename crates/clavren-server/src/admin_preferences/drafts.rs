/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/22 00:10:49.044649
+ Revised: 	2026/12/28 14:23:37.241996
*/

//! The customer remembered in the Issue panel and in the Licences page's filters, kept in step with the customers table.

use sqlx::PgExecutor;
use uuid::Uuid;

/// Removes `customer` from every admin's remembered Issue panel and Licences filters, in the caller's transaction, so
/// deleting a customer leaves no ID of theirs behind.
pub async fn forget_customer(executor: impl PgExecutor<'_>, customer: Uuid) -> Result<u64, sqlx::Error> {
    let forgotten = sqlx::query(
        "UPDATE admin_preferences SET preferences = (
             SELECT CASE WHEN p2 #>> '{tables,licences,filters,not_customer}' = $1::text
                         THEN p2 #- '{tables,licences,filters,not_customer}' ELSE p2 END
             FROM (SELECT CASE WHEN p1 #>> '{tables,licences,filters,customer}' = $1::text
                               THEN p1 #- '{tables,licences,filters,customer}' ELSE p1 END AS p2
                   FROM (SELECT CASE WHEN preferences #>> '{tables,licences,issue,customer}' = $1::text
                                     THEN preferences #- '{tables,licences,issue,customer}'
                                     ELSE preferences END AS p1) AS one) AS two)
         WHERE $1::text IN (preferences #>> '{tables,licences,issue,customer}',
                            preferences #>> '{tables,licences,filters,customer}',
                            preferences #>> '{tables,licences,filters,not_customer}')",
    )
    .bind(customer)
    .execute(executor)
    .await?;
    Ok(forgotten.rows_affected())
}
