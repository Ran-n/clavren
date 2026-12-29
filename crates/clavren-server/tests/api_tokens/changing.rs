/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 11:14:57.640322
+ Revised: 	2026/12/29 12:43:04.454853
*/

//! What a token made to change things does: the admin's work, recorded as theirs through it.

use super::*;

async fn send(fixture: &Fixture, token: &str, method: Method, path: &str, body: Value) -> Reply {
    Call::new(method, path).bearer(token).json(body).send(&fixture.app).await
}

/// The actions done by way of a token, with the name kept in the log.
async fn done_through_a_token(pool: &PgPool) -> Vec<(String, String)> {
    sqlx::query_as(
        "SELECT action, metadata->>'api_token' FROM audit_logs
         WHERE metadata ? 'api_token' AND admin_user_id IS NOT NULL ORDER BY id",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn it_works_as_the_admin_and_the_log_names_it(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let token = made_to_change(&fixture, &browser).await;
    assert!(token.starts_with("clavren_change_"), "a leak scanner tells it from one that reads");

    let asked = json!({ "name": "My App", "code": "my-app", "trial_minutes": 60, "test_licence": false });
    let product = send(&fixture, &token, Method::POST, "/api/admin/products", asked).await;
    assert_eq!((product.status, &product.body["trial_minutes"]), (StatusCode::CREATED, &json!(60)));
    let asked = json!({ "product": product.body["id"], "quantity": 2, "customer": { "name": "Ana" } });
    let issued = send(&fixture, &token, Method::POST, "/api/admin/licences", asked).await;
    assert_eq!(issued.status, StatusCode::CREATED, "{:?}", issued.body);
    let ids: Vec<&Value> = issued.body["licences"].as_array().unwrap().iter().map(|licence| &licence["id"]).collect();
    let revoked = send(&fixture, &token, Method::POST, "/api/admin/licences/bulk/revoke", json!({ "ids": ids })).await;
    assert_eq!(revoked.body, json!({ "revoked": 2 }));

    let expected = [
        "product.created",
        "customer.created",
        "licence.issued",
        "licence.issued",
        "licence.revoked",
        "licence.revoked",
    ];
    let mut found = done_through_a_token(fixture.pool()).await;
    let mut expected: Vec<_> = expected.map(|action| (action.to_string(), "Claude".to_string())).into();
    found.sort();
    expected.sort();
    assert_eq!(found, expected, "one entry at a time, and several at once");

    // the name outlives the token
    let id =
        Call::new(Method::GET, "/api/admin/tokens").signed_in(&browser).send(&fixture.app).await.body["data"][0]["id"]
            .clone();
    let path = format!("/api/admin/tokens/{}", id.as_str().unwrap());
    Call::new(Method::DELETE, &path).signed_in(&browser).send(&fixture.app).await;
    assert_eq!(done_through_a_token(fixture.pool()).await.len(), 6);
    let refused = send(&fixture, &token, Method::POST, "/api/admin/customers", json!({ "name": "Bo" })).await;
    assert_token_refused(&refused, "revoked");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn one_that_only_reads_changes_nothing_even_beside_a_good_session(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let (_, token) = made(&fixture, &browser, true).await;
    let call = || Call::new(Method::POST, "/api/admin/customers").json(json!({ "name": "Ana" }));
    assert_token_refused(&call().bearer(&token).send(&fixture.app).await, "alone");
    assert_token_refused(&call().signed_in(&browser).bearer(&token).send(&fixture.app).await, "with a session");
    assert_eq!(call().signed_in(&browser).send(&fixture.app).await.status, StatusCode::CREATED);
    let through: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE metadata ? 'api_token'")
        .fetch_one(fixture.pool())
        .await
        .unwrap();
    assert_eq!(through, 0, "the dashboard's own work names no token");
}
