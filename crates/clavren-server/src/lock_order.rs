/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 14:12:44.515457
+ Revised: 	2026/12/29 00:30:06.656005
*/

//! The order every transaction locks rows of different tables in, so two of them never wait for each
//! other: the product, its applications, its purchases, the customer, the licences; within a table,
//! by ID. Deleting one of them also changes the rows that point at it, so a deletion locks those
//! here, before the row it deletes when they come first.
//!
//! The admins' own rows never share a transaction with those, and have an order of their own: the
//! admin, their device invite, their devices, their API tokens, their sessions. Deleting a device deletes its sessions,
//! so whatever changes both starts with the device ([`crate::devices::cleanup::remove_all`] before
//! ending the sessions).

use sqlx::PgConnection;
use uuid::Uuid;

/// What deleting a product changes, once the product itself is locked: its applications and
/// purchases. Its licences come next.
pub async fn before_product_licences(connection: &mut PgConnection, product: Uuid) -> Result<(), sqlx::Error> {
    lock(connection, "SELECT 1 FROM license_applications WHERE product_id = $1 ORDER BY id FOR UPDATE", product)
        .await?;
    lock(connection, "SELECT 1 FROM purchases WHERE product_id = $1 ORDER BY id FOR UPDATE", product).await
}

/// What deleting a customer changes that comes before them: the applications of their licences or
/// sent from their address, and their purchases.
pub async fn before_customer(connection: &mut PgConnection, customer: Uuid) -> Result<(), sqlx::Error> {
    let applications = "SELECT 1 FROM license_applications
         WHERE license_id IN (SELECT id FROM licenses WHERE customer_id = $1)
            OR lower(email) = (SELECT lower(email) FROM customers WHERE id = $1)
         ORDER BY id FOR UPDATE";
    lock(connection, applications, customer).await?;
    lock(connection, "SELECT 1 FROM purchases WHERE customer_id = $1 ORDER BY id FOR UPDATE", customer).await
}

/// The licences of a customer, once the customer is locked.
pub async fn licences_of_customer(connection: &mut PgConnection, customer: Uuid) -> Result<(), sqlx::Error> {
    lock(connection, "SELECT 1 FROM licenses WHERE customer_id = $1 ORDER BY id FOR UPDATE", customer).await
}

/// What deleting licences changes that comes before them: the applications they came from.
pub async fn before_licences(connection: &mut PgConnection, ids: &[Uuid]) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT 1 FROM license_applications WHERE license_id = ANY($1) ORDER BY id FOR UPDATE")
        .bind(ids)
        .execute(connection)
        .await?;
    Ok(())
}

async fn lock(connection: &mut PgConnection, query: &'static str, id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query(query).bind(id).execute(connection).await?;
    Ok(())
}
