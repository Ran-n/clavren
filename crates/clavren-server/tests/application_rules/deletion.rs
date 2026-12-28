/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/14 12:05:24.975966
+ Revised: 	2026/12/28 14:23:38.581214
*/

//! What deleting applications, customers and products leaves behind.

use super::*;

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn deleting_applications_keeps_their_licences(pool: PgPool) {
    let applying = Applying::new(pool).await;
    let (approved, secret) = applying.applied(json!({})).await;
    let licence = applying.approve(&approved, json!({})).await.body["licence"]["id"].as_str().unwrap().to_string();
    let (pending, _) = applying.applied(json!({ "email": "bo@example.com" })).await;
    let missing = uuid::Uuid::now_v7().to_string();
    let reply = applying
        .licensing
        .admin_post("/api/admin/applications/bulk/delete", json!({ "ids": [approved, missing] }))
        .await;
    assert_eq!((reply.status, &reply.body["ids"]), (StatusCode::NOT_FOUND, &json!([missing])));
    let reply =
        applying.licensing.admin_post("/api/admin/applications/bulk/delete", json!({ "ids": [approved] })).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    let deleted = applying.admin().call(Method::DELETE, &format!("/api/admin/applications/{pending}"), None).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    assert_eq!(applying.admin().get(&format!("/api/admin/applications/{pending}")).await.status, StatusCode::NOT_FOUND);
    assert_eq!(applying.status(&secret).await.error(), "application_unknown");
    assert_eq!(applying.licensing.licence(&licence).await["state"], "unused", "the licence stays");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn deleting_a_customer_erases_what_they_applied_with(pool: PgPool) {
    let applying = Applying::new(pool).await;
    let (id, _) = applying.applied(json!({})).await;
    let approved =
        applying.approve(&id, json!({ "customer": { "name": "Ana López", "email": "ana@example.com" } })).await;
    let customer = approved.body["licence"]["customer"]["id"].as_str().unwrap().to_string();
    let (other, _) = applying.applied(json!({ "email": "bo@example.com" })).await;
    let deleted = applying.admin().call(Method::DELETE, &format!("/api/admin/customers/{customer}"), None).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    assert_eq!(applying.admin().get(&format!("/api/admin/applications/{id}")).await.status, StatusCode::NOT_FOUND);
    assert_eq!(applying.application(&other).await["state"], "pending", "someone else's stays");
    let found: i64 = sqlx::query_scalar("SELECT count(*) FROM license_applications WHERE email ILIKE 'ana%'")
        .fetch_one(applying.admin().pool())
        .await
        .unwrap();
    assert_eq!(found, 0);
}

/// Regression: a waiting or rejected application, and an approved one whose licence was deleted
/// since, have no licence to find them by, so deleting the customer left the name and email they
/// applied with.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn deleting_a_customer_erases_their_applications_without_a_licence(pool: PgPool) {
    let applying = Applying::new(pool).await;
    let (rejected, _) = applying.applied(json!({ "email": "ANA@example.com" })).await;
    assert_eq!(applying.reject(&rejected, json!({})).await.status, StatusCode::OK);
    let (approved, _) = applying.applied(json!({})).await;
    let reply =
        applying.approve(&approved, json!({ "customer": { "name": "Ana López", "email": "ana@example.com" } })).await;
    let (licence, customer) = (id_of(&reply.body["licence"]), id_of(&reply.body["licence"]["customer"]));
    let gone = applying.admin().call(Method::DELETE, &format!("/api/admin/licences/{licence}"), None).await;
    assert_eq!(gone.status, StatusCode::NO_CONTENT);
    let (waiting, _) = applying.applied(json!({})).await;
    let (other, _) = applying.applied(json!({ "email": "bo@example.com" })).await;
    assert_eq!(applying.reject(&other, json!({})).await.status, StatusCode::OK);

    let deleted = applying.admin().call(Method::DELETE, &format!("/api/admin/customers/{customer}"), None).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    for erased in [&rejected, &approved, &waiting] {
        let path = format!("/api/admin/applications/{erased}");
        assert_eq!(applying.admin().get(&path).await.status, StatusCode::NOT_FOUND);
    }
    assert_eq!(applying.application(&other).await["state"], "rejected", "someone else's stays");
    let left: Vec<String> =
        sqlx::query_scalar("SELECT email FROM license_applications").fetch_all(applying.admin().pool()).await.unwrap();
    assert_eq!(left, ["bo@example.com"]);
}

/// A customer without an email address has none to find applications by.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn deleting_a_customer_without_an_email_keeps_other_applications(pool: PgPool) {
    let applying = Applying::new(pool).await;
    let (rejected, _) = applying.applied(json!({})).await;
    assert_eq!(applying.reject(&rejected, json!({})).await.status, StatusCode::OK);
    let customer = applying.admin().create("/api/admin/customers", json!({ "name": "Ana López" })).await;
    let path = format!("/api/admin/customers/{}", id_of(&customer));
    assert_eq!(applying.admin().call(Method::DELETE, &path, None).await.status, StatusCode::NO_CONTENT);
    assert_eq!(applying.application(&rejected).await["state"], "rejected");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn deleting_a_product_deletes_its_applications(pool: PgPool) {
    let applying = Applying::new(pool).await;
    let (approved, _) = applying.applied(json!({})).await;
    applying.approve(&approved, json!({})).await;
    applying.applied(json!({ "email": "bo@example.com" })).await;
    let path = format!("/api/admin/products/{}", applying.licensing.product_id);
    assert_eq!(applying.admin().call(Method::DELETE, &path, None).await.status, StatusCode::NO_CONTENT);
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM license_applications")
        .fetch_one(applying.admin().pool())
        .await
        .unwrap();
    assert_eq!(left, 0);
}

/// Regression: approving locks the application and then its customer; deleting the customer took
/// them the other way round, so doing both at once ended in a deadlock and a server error.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn deleting_a_customer_waits_for_their_application_before_locking_them(pool: PgPool) {
    let applying = Applying::new(pool.clone()).await;
    let (application, _) = applying.applied(json!({})).await;
    let application: uuid::Uuid = application.parse().unwrap();
    let body = json!({ "name": "Ana", "email": "ana@example.com" });
    let customer = applying.admin().create("/api/admin/customers", body).await["id"].as_str().unwrap().to_string();
    let mut approving = pool.begin().await.unwrap();
    clavren::applications::repository::lock(&mut approving, &[application]).await.unwrap();

    let path = format!("/api/admin/customers/{customer}");
    let approve = async {
        tokio::time::sleep(std::time::Duration::from_millis(300)).await; // the deletion waits by now
        sqlx::query("SET LOCAL lock_timeout = '2s'").execute(&mut *approving).await.unwrap();
        let id = customer.parse().unwrap();
        clavren::customers::repository::find_for_share(&mut approving, id).await.unwrap();
        approving.commit().await.unwrap();
    };
    let (deleted, ()) = tokio::join!(applying.admin().call(Method::DELETE, &path, None), approve);
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
}

/// Regression: deleting a licence, or its product, locked the licence and then its application;
/// deleting its customer took them the other way round, which ended in a deadlock.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn deleting_a_licence_or_its_product_waits_for_its_application_first(pool: PgPool) {
    let applying = Applying::new(pool.clone()).await;
    let (application, _) = applying.applied(json!({})).await;
    applying.approve(&application, json!({})).await;
    let licence: uuid::Uuid =
        sqlx::query_scalar("SELECT id FROM licenses WHERE NOT is_test").fetch_one(&pool).await.unwrap();
    let bulk = json!({ "ids": [licence], "dry_run": true });
    let product = format!("/api/admin/products/{}", applying.licensing.product_id);
    for (method, path, body) in
        [(Method::POST, "/api/admin/licences/bulk/delete", Some(bulk)), (Method::DELETE, product.as_str(), None)]
    {
        let mut other = pool.begin().await.unwrap();
        clavren::applications::repository::lock(&mut other, &[application.parse().unwrap()]).await.unwrap();
        let take_the_licence = async {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await; // the deletion waits by now
            sqlx::query("SET LOCAL lock_timeout = '2s'").execute(&mut *other).await.unwrap();
            let lock = "SELECT 1 FROM licenses WHERE id = $1 FOR UPDATE";
            sqlx::query(lock).bind(licence).execute(&mut *other).await.unwrap();
            other.commit().await.unwrap();
        };
        let (deleted, ()) = tokio::join!(applying.admin().call(method, path, body), take_the_licence);
        assert!(deleted.status.is_success(), "{path}: {}", deleted.status);
    }
}
