/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:11.080873
+ Revised: 	2026/12/28 15:17:11.080873
*/

//! Paired devices: a device's session is its own admin's, and goes with the device.

use super::*;

async fn admin(pool: &PgPool, username: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO admin_users (username, password_hash, totp_secret_ciphertext, totp_secret_nonce)
         VALUES ($1, 'x', $2, $3) RETURNING id",
    )
    .bind(username)
    .bind([1u8; 32].as_slice())
    .bind([1u8; 24].as_slice())
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn device(pool: &PgPool, admin: Uuid, key: &[u8]) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO admin_devices (id, admin_user_id, name, platform, public_key, alert_token_hash, created_at)
         VALUES (gen_random_uuid(), $1, 'Phone', 'android', $2, $3, now()) RETURNING id",
    )
    .bind(admin)
    .bind(key)
    .bind(Uuid::new_v4().as_bytes().repeat(2))
    .fetch_one(pool)
    .await
}

async fn session(pool: &PgPool, admin: Uuid, device: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO admin_sessions (admin_user_id, token_hash, expires_at, device_id)
         VALUES ($1, $2, now() + interval '1 hour', $3)",
    )
    .bind(admin)
    .bind(Uuid::new_v4().as_bytes().repeat(2))
    .bind(device)
    .execute(pool)
    .await?;
    Ok(())
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_devices_session_is_its_admins_and_goes_with_the_device(pool: PgPool) {
    let (alice, bob) = (admin(&pool, "alice").await, admin(&pool, "bob").await);
    let phone = device(&pool, alice, &[7; 91]).await.unwrap();
    session(&pool, alice, phone).await.unwrap();
    let foreign = session(&pool, bob, phone).await.unwrap_err();
    assert_eq!(foreign.as_database_error().unwrap().code().unwrap(), "23503", "another admin's device");

    sqlx::query("DELETE FROM admin_devices WHERE id = $1").bind(phone).execute(&pool).await.unwrap();
    let sessions: i64 = sqlx::query_scalar("SELECT count(*) FROM admin_sessions").fetch_one(&pool).await.unwrap();
    assert_eq!(sessions, 0);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn only_the_two_lengths_of_key_are_stored(pool: PgPool) {
    let alice = admin(&pool, "alice").await;
    for length in [0, 90, 92, 293, 422] {
        let error = device(&pool, alice, &vec![7; length]).await.unwrap_err();
        assert!(is_check_or_unique_violation(&error), "{length}");
    }
    device(&pool, alice, &[7; 294]).await.unwrap();
}
