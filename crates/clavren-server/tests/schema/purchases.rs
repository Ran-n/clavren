// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/23 01:27:35.340625
//+ Revised: 	2026/11/23 10:48:21.678996
// -----------------------------------------------------------------------------

//! The database's own rules for purchases and selling online.

use sqlx::PgPool;

async fn refuses(pool: &PgPool, statement: &'static str) -> bool {
    sqlx::query(statement).execute(pool).await.is_err()
}

async fn a_product(pool: &PgPool) {
    sqlx::query("INSERT INTO products (id, code, name, price_amount, price_currency) VALUES ('00000000-0000-7000-8000-000000000001', 'sold', 'Sold', 1999, 'EUR')")
        .execute(pool)
        .await
        .unwrap();
}

/// Inserts a purchase of `quantity` keys at `amount` cents of the product; `false` if refused.
async fn purchase(pool: &PgPool, quantity: i32, amount: i64) -> bool {
    sqlx::query(
        "INSERT INTO purchases (id, product_id, quantity, unit_amount, currency, method, provider, secret_hash, created_at)
         VALUES (gen_random_uuid(), '00000000-0000-7000-8000-000000000001', $1, $2, 'EUR', 'card', 'fake',
                 decode(md5(random()::text), 'hex'), now())",
    )
    .bind(quantity)
    .bind(amount)
    .execute(pool)
    .await
    .is_ok()
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn only_a_product_with_a_price_above_zero_sells_online(pool: PgPool) {
    a_product(&pool).await;
    assert!(!refuses(&pool, "UPDATE products SET sells_online = true").await);
    assert!(refuses(&pool, "UPDATE products SET price_amount = 0").await, "free while selling");
    assert!(
        refuses(&pool, "UPDATE products SET price_amount = NULL, price_currency = NULL").await,
        "no price while selling"
    );
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_purchase_buys_one_to_ten_keys_at_a_price_above_zero(pool: PgPool) {
    a_product(&pool).await;
    assert!(purchase(&pool, 1, 1999).await);
    assert!(purchase(&pool, 10, 1).await);
    for (quantity, amount) in [(0, 1999), (11, 1999), (1, 0)] {
        assert!(!purchase(&pool, quantity, amount).await, "{quantity} keys at {amount}");
    }
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_paid_purchase_has_a_payment_reference_and_one_payment_is_one_purchase(pool: PgPool) {
    a_product(&pool).await;
    assert!(purchase(&pool, 1, 1999).await && purchase(&pool, 1, 1999).await);
    assert!(refuses(&pool, "UPDATE purchases SET paid_at = now()").await, "paid without a reference");
    assert!(refuses(&pool, "UPDATE purchases SET keys_collected_at = now()").await, "collected before paid");
    assert!(
        refuses(&pool, "UPDATE purchases SET payment_ref = 'pi_1', paid_at = now()").await,
        "one payment, two purchases"
    );
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn deleting_the_product_keeps_its_purchases(pool: PgPool) {
    a_product(&pool).await;
    assert!(purchase(&pool, 1, 1999).await);
    sqlx::query("DELETE FROM products").execute(&pool).await.unwrap();
    let orphans: i64 =
        sqlx::query_scalar("SELECT count(*) FROM purchases WHERE product_id IS NULL").fetch_one(&pool).await.unwrap();
    assert_eq!(orphans, 1);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn only_a_paid_purchase_is_refunded_or_disputed_and_never_beyond_its_total(pool: PgPool) {
    a_product(&pool).await;
    assert!(purchase(&pool, 2, 1999).await);
    for (statement, why) in [
        ("UPDATE purchases SET refunded_amount = 100, refunded_at = now()", "refunded before paid"),
        ("UPDATE purchases SET disputed_at = now()", "disputed before paid"),
    ] {
        assert!(refuses(&pool, statement).await, "{why}");
    }
    sqlx::query("UPDATE purchases SET payment_ref = 'pi_1', paid_at = now()").execute(&pool).await.unwrap();
    for (statement, why) in [
        ("UPDATE purchases SET refunded_amount = 3999, refunded_at = now()", "beyond the total"),
        ("UPDATE purchases SET refunded_amount = -1, refunded_at = now()", "below zero"),
        ("UPDATE purchases SET refunded_amount = 100", "an amount without a time"),
        ("UPDATE purchases SET refunded_at = now()", "a time without an amount"),
        ("UPDATE purchases SET dispute_lost_at = now()", "lost without a dispute"),
    ] {
        assert!(refuses(&pool, statement).await, "{why}");
    }
    assert!(!refuses(&pool, "UPDATE purchases SET refunded_amount = 3998, refunded_at = now()").await);
    assert!(!refuses(&pool, "UPDATE purchases SET disputed_at = now(), dispute_lost_at = now()").await);
}
