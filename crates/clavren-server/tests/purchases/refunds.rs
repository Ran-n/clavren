/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/23 10:48:21.512928
+ Revised: 	2026/12/28 22:23:00.882861
*/

//! The provider reporting money back: a full refund or a lost dispute revokes the purchase's keys
//! (and the buyer's page says it was refunded), a partial refund or an open dispute keeps them, a
//! repeated or stale report changes nothing, and the Overview's sums take the money off.

use clavren::purchases::DisputeOutcome::{Lost, Opened, Won};
use clavren::purchases::Reported;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::paying::{PRICE_CENTS, Selling};

const UNCHANGED: Reported = Reported::Unchanged;

fn revoked(count: usize) -> Reported {
    Reported::Recorded { revoked: count }
}

/// The purchase's licences: (revoked, reason), oldest first.
async fn licence_states(selling: &Selling, purchase: Uuid) -> Vec<(bool, Option<String>)> {
    sqlx::query_as("SELECT revoked_at IS NOT NULL, revocation_reason FROM licenses WHERE purchase_id = $1 ORDER BY id")
        .bind(purchase)
        .fetch_all(selling.pool())
        .await
        .unwrap()
}

async fn paid_purchase(selling: &Selling, quantity: u8) -> Uuid {
    let purchase = selling.start(quantity).await;
    selling.pay(purchase, "ana@example.com").await.unwrap();
    purchase
}

async fn view(selling: &Selling, purchase: Uuid) -> Value {
    selling.licensing.admin.get(&format!("/api/admin/purchases/{purchase}")).await.body
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_full_refund_revokes_every_key_still_working(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let (purchase, secret) = selling.bought(json!({ "quantity": 3 })).await;
    selling.pay(purchase, "ana@example.com").await.unwrap();
    let first = sqlx::query_scalar::<_, Uuid>("SELECT id FROM licenses WHERE purchase_id = $1 ORDER BY id LIMIT 1")
        .bind(purchase)
        .fetch_one(selling.pool())
        .await
        .unwrap();
    let reply = selling
        .licensing
        .admin_post(&format!("/api/admin/licences/{first}/revoke"), json!({ "reason": "Shared" }))
        .await;
    assert!(reply.status.is_success(), "{:?}", reply.body);

    assert_eq!(selling.refund(purchase, PRICE_CENTS * 3).await.unwrap(), revoked(2), "the one revoked before is left");
    let refunded = Some("Refunded".to_string());
    assert_eq!(
        licence_states(&selling, purchase).await,
        [(true, Some("Shared".into())), (true, refunded.clone()), (true, refunded)]
    );
    let shown = view(&selling, purchase).await;
    assert_eq!(shown["refunded"], json!({ "amount": PRICE_CENTS * 3, "currency": "EUR" }));
    assert!(shown["refunded_at"].is_string() && shown["disputed_at"].is_null());
    let asked = selling.ask(&secret).await.body;
    assert_eq!((&asked["status"], &asked["keys"]), (&json!("refunded"), &json!([])));
    assert_eq!(selling.refund(purchase, PRICE_CENTS * 3).await.unwrap(), UNCHANGED, "reported again");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_partial_refund_keeps_the_keys_until_the_rest_goes_back(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let purchase = paid_purchase(&selling, 2).await;
    assert_eq!(selling.refund(purchase, 1000).await.unwrap(), revoked(0));
    assert_eq!(selling.refund(purchase, 1000).await.unwrap(), UNCHANGED, "the same total again");
    assert_eq!(selling.refund(purchase, 500).await.unwrap(), UNCHANGED, "an older, smaller total");
    assert_eq!(licence_states(&selling, purchase).await, [(false, None), (false, None)]);
    assert_eq!(view(&selling, purchase).await["refunded"]["amount"], json!(1000));
    for amount in [0, PRICE_CENTS * 2 + 1] {
        assert_eq!(selling.refund(purchase, amount).await.unwrap_err().code(), "invalid_request", "{amount}");
    }

    assert_eq!(selling.refund(purchase, PRICE_CENTS * 2).await.unwrap(), revoked(2), "the rest refunded too");
    let audited: Vec<Value> = sqlx::query_scalar(
        "SELECT metadata FROM audit_logs WHERE action = 'purchase.refunded' AND entity_id = $1 ORDER BY id",
    )
    .bind(purchase)
    .fetch_all(selling.pool())
    .await
    .unwrap();
    assert_eq!(
        audited,
        [
            json!({ "amount": 1000, "full": false, "licences": 0 }),
            json!({ "amount": PRICE_CENTS * 2, "full": true, "licences": 2 }),
        ]
    );
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_dispute_won_keeps_the_keys(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let purchase = paid_purchase(&selling, 1).await;
    assert_eq!(selling.dispute(purchase, Won).await.unwrap(), revoked(0), "its opening may come late");
    assert_eq!(selling.dispute(purchase, Opened).await.unwrap(), UNCHANGED, "and doesn't open it then");
    selling.licensing.admin.fixture.clock.advance(std::time::Duration::from_secs(60));
    assert_eq!(selling.dispute(purchase, Opened).await.unwrap(), revoked(0));
    assert_eq!(selling.dispute(purchase, Opened).await.unwrap(), UNCHANGED);
    assert!(view(&selling, purchase).await["disputed_at"].is_string());
    assert_eq!(selling.dispute(purchase, Won).await.unwrap(), revoked(0));
    let shown = view(&selling, purchase).await;
    assert!(shown["disputed_at"].is_null() && shown["dispute_lost_at"].is_null());
    assert_eq!(licence_states(&selling, purchase).await, [(false, None)]);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_lost_dispute_revokes_the_keys_for_good(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let purchase = paid_purchase(&selling, 2).await;
    selling.dispute(purchase, Opened).await.unwrap();
    assert_eq!(selling.dispute(purchase, Lost).await.unwrap(), revoked(2));
    let lost = Some("Dispute lost".to_string());
    assert_eq!(licence_states(&selling, purchase).await, [(true, lost.clone()), (true, lost)]);
    for outcome in [Won, Opened, Lost] {
        assert_eq!(selling.dispute(purchase, outcome).await.unwrap(), UNCHANGED, "{outcome:?} after losing");
    }
    let shown = view(&selling, purchase).await;
    assert!(shown["disputed_at"].is_string() && shown["dispute_lost_at"].is_string());

    let lost_without_opening = paid_purchase(&selling, 1).await;
    assert_eq!(selling.dispute(lost_without_opening, Lost).await.unwrap(), revoked(1));
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn only_a_paid_purchase_of_the_same_provider_takes_reports(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let pending = selling.start(1).await;
    assert_eq!(selling.refund(pending, PRICE_CENTS).await.unwrap_err().code(), "purchase_not_paid");
    assert_eq!(selling.dispute(pending, Opened).await.unwrap_err().code(), "purchase_not_paid");
    assert_eq!(selling.refund(Uuid::now_v7(), PRICE_CENTS).await.unwrap_err().code(), "purchase_unknown");

    let purchase = paid_purchase(&selling, 1).await;
    let state = &selling.licensing.admin.fixture.state;
    let foreign =
        clavren::purchases::Refunded { purchase, provider: "other", amount: PRICE_CENTS, at: chrono::Utc::now() };
    assert_eq!(clavren::purchases::refunded(state, foreign).await.unwrap_err().code(), "internal_error");
    assert_eq!(licence_states(&selling, purchase).await, [(false, None)]);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn the_system_audits_the_reports_and_each_revoked_key(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let purchase = paid_purchase(&selling, 1).await;
    selling.dispute(purchase, Opened).await.unwrap();
    selling.dispute(purchase, Lost).await.unwrap();
    let entries: Vec<(String, Option<Uuid>, Value)> = sqlx::query_as(
        "SELECT action, admin_user_id, metadata FROM audit_logs
         WHERE action IN ('purchase.disputed', 'licence.revoked') ORDER BY id",
    )
    .fetch_all(selling.pool())
    .await
    .unwrap();
    let actions: Vec<&str> = entries.iter().map(|(action, ..)| action.as_str()).collect();
    assert_eq!(actions, ["purchase.disputed", "licence.revoked", "purchase.disputed"]);
    assert!(entries.iter().all(|(_, admin, _)| admin.is_none()), "system work: no admin");
    let reported_at = selling.licensing.now();
    assert_eq!(entries[0].2, json!({ "outcome": "opened", "licences": 0, "reported_at": reported_at }));
    assert_eq!(entries[1].2, json!({ "purchase": purchase }));
    assert_eq!(entries[2].2, json!({ "outcome": "lost", "licences": 1, "reported_at": reported_at }));
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn the_overview_takes_the_money_that_went_back_off(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let partly = paid_purchase(&selling, 2).await;
    let disputed = paid_purchase(&selling, 1).await;
    selling.refund(partly, 1000).await.unwrap();
    selling.refund(disputed, 500).await.unwrap();
    selling.dispute(disputed, Lost).await.unwrap();
    let left = PRICE_CENTS * 2 - 1000;
    let overview = selling.licensing.admin.get("/api/admin/overview").await.body;
    assert_eq!(overview["charged"], json!([{ "currency": "EUR", "last_30_days": left, "total": left }]));
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_refund_of_licences_no_longer_there_takes_nothing_off(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let kept = paid_purchase(&selling, 1).await;
    let refunded = paid_purchase(&selling, 1).await;
    selling.refund(refunded, PRICE_CENTS).await.unwrap();
    sqlx::query("DELETE FROM licenses WHERE purchase_id = $1").bind(refunded).execute(selling.pool()).await.unwrap();
    let overview = selling.licensing.admin.get("/api/admin/overview").await.body;
    assert_eq!(
        overview["charged"],
        json!([{ "currency": "EUR", "last_30_days": PRICE_CENTS, "total": PRICE_CENTS }]),
        "only the purchase {kept} counts"
    );
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_purchase_paid_after_its_product_was_deleted_is_refunded_without_keys(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let purchase = selling.start(1).await;
    let path = format!("/api/admin/products/{}", selling.product());
    assert!(selling.licensing.admin.call(axum::http::Method::DELETE, &path, None).await.status.is_success());
    selling.pay(purchase, "ana@example.com").await.unwrap();
    assert_eq!(selling.refund(purchase, PRICE_CENTS).await.unwrap(), revoked(0));
    let overview = selling.licensing.admin.get("/api/admin/overview").await.body;
    assert_eq!(overview["charged"], json!([]), "it never counted, so nothing is taken off");
}

/// The purchases that wait for the seller.
async fn waiting(selling: &Selling) -> Vec<String> {
    let page = selling.licensing.admin.get("/api/admin/purchases?waiting=true").await.body;
    page["data"].as_array().unwrap().iter().map(|row| row["id"].as_str().unwrap().to_owned()).collect()
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn open_disputes_and_money_owed_back_wait_for_the_seller(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let disputed = paid_purchase(&selling, 1).await;
    paid_purchase(&selling, 1).await;
    assert!(waiting(&selling).await.is_empty(), "a sale with its keys waits for nobody");

    selling.dispute(disputed, Opened).await.unwrap();
    assert_eq!(waiting(&selling).await, [disputed.to_string()]);
    selling.dispute(disputed, Lost).await.unwrap();
    assert!(waiting(&selling).await.is_empty(), "nothing is left to answer");

    let unpaid = selling.start(1).await;
    let keyless = selling.start(2).await;
    let lost = selling.start(1).await;
    let path = format!("/api/admin/products/{}", selling.product());
    assert!(selling.licensing.admin.call(axum::http::Method::DELETE, &path, None).await.status.is_success());
    selling.pay(keyless, "ana@example.com").await.unwrap();
    assert!(waiting(&selling).await.contains(&keyless.to_string()));
    assert!(!waiting(&selling).await.contains(&unpaid.to_string()));
    selling.refund(keyless, PRICE_CENTS).await.unwrap();
    assert!(waiting(&selling).await.contains(&keyless.to_string()), "half of it is still owed");
    selling.refund(keyless, 2 * PRICE_CENTS).await.unwrap();
    assert!(!waiting(&selling).await.contains(&keyless.to_string()), "the money went back");
    selling.pay(lost, "ana@example.com").await.unwrap();
    selling.dispute(lost, Lost).await.unwrap();
    assert!(!waiting(&selling).await.contains(&lost.to_string()), "the bank gave the money back");
}

/// Regression: a refund locks the purchase and then its licences; deleting the product or the
/// customer took them the other way round, which ended in a deadlock.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn deleting_a_customer_or_product_waits_for_the_purchase_before_its_licences(pool: PgPool) {
    let selling = Selling::new(pool.clone()).await;
    let purchase = paid_purchase(&selling, 1).await;
    let (product, customer): (Uuid, Uuid) =
        sqlx::query_as("SELECT product_id, customer_id FROM purchases WHERE id = $1")
            .bind(purchase)
            .fetch_one(&pool)
            .await
            .unwrap();
    for path in [format!("/api/admin/customers/{customer}"), format!("/api/admin/products/{product}")] {
        let mut refund = pool.begin().await.unwrap();
        clavren::purchases::repository::find_for_update(&mut refund, purchase).await.unwrap().unwrap();
        let take_the_licences = async {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await; // the deletion waits by now
            sqlx::query("SET LOCAL lock_timeout = '2s'").execute(&mut *refund).await.unwrap();
            let lock = "SELECT 1 FROM licenses WHERE purchase_id = $1 FOR UPDATE";
            sqlx::query(lock).bind(purchase).execute(&mut *refund).await.unwrap();
            refund.commit().await.unwrap();
        };
        let (deleted, ()) =
            tokio::join!(selling.licensing.admin.call(axum::http::Method::DELETE, &path, None), take_the_licences);
        assert!(deleted.status.is_success(), "{path}: {}", deleted.status);
    }
}
