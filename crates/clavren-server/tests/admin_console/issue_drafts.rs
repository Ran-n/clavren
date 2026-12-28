/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/22 00:10:50.447385
+ Revised: 	2026/12/28 14:23:38.540574
*/

//! The Issue panel's remembered customer and notes: saved with the preferences, and the customer
//! removed from every admin's draft when they are deleted.

use super::*;

fn draft(customer: &str) -> Value {
    json!({
        "version": 1,
        "theme": "system",
        "tables": { "licences": { "filters": { "state": "unused", "customer": customer, "not_customer": "" }, "issue": { "open": true, "customer": customer, "notes": "School order 42" } } },
    })
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn deleting_a_customer_clears_them_from_every_admin_s_draft(pool: PgPool) {
    let licensing = Licensing::new(pool).await;
    let customer = licensing.admin.create("/api/admin/customers", json!({ "name": "Ana López" })).await;
    let id = customer["id"].as_str().unwrap();
    let saved = licensing.admin.call(Method::PUT, "/api/admin/preferences", Some(draft(id))).await;
    assert_eq!(saved.status, StatusCode::OK, "{:?}", saved.body);
    let pool = licensing.admin.fixture.pool();
    let other: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO admin_users (username, password_hash, totp_secret_ciphertext, totp_secret_nonce)
         VALUES ('other', 'x', '\\x07', '\\x070707070707070707070707070707070707070707070707') RETURNING id",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO admin_preferences (admin_user_id, preferences) VALUES ($1, $2)")
        .bind(other)
        .bind(draft(id))
        .execute(pool)
        .await
        .unwrap();

    let deleted = licensing.admin.call(Method::DELETE, &format!("/api/admin/customers/{id}"), None).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);

    let drafts: Vec<Value> = sqlx::query_scalar(
        "SELECT preferences #> '{tables,licences,issue}' FROM admin_preferences ORDER BY admin_user_id = $1",
    )
    .bind(other)
    .fetch_all(pool)
    .await
    .unwrap();
    assert_eq!(drafts.len(), 2);
    for issue in drafts {
        assert_eq!(issue, json!({ "open": true, "notes": "School order 42" }), "the customer goes, the rest stays");
    }
    let filters: Vec<Value> =
        sqlx::query_scalar("SELECT preferences #> '{tables,licences,filters}' FROM admin_preferences")
            .fetch_all(pool)
            .await
            .unwrap();
    let kept = json!({ "state": "unused", "not_customer": "" });
    assert_eq!(filters, [kept.clone(), kept], "a filter by them would show an empty list");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_draft_with_a_key_in_its_notes_is_refused(pool: PgPool) {
    let licensing = Licensing::new(pool).await;
    let mut chosen = draft("019a0000-0000-7000-8000-000000000002");
    chosen["tables"]["licences"]["issue"]["notes"] = json!("key BRN-79YN-44XQ-W025-377Z");
    let reply = licensing.admin.call(Method::PUT, "/api/admin/preferences", Some(chosen)).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
}
