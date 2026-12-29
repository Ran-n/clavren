/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.825217
+ Revised: 	2026/12/29 12:43:04.856563
*/

//! Which endpoints a token opens: every admin route in the source is tried with every method, so
//! one added later can't open to tokens unnoticed.

use std::collections::BTreeSet;
use std::path::Path;

use super::*;

/// Everything a token that reads opens. A change here is a change to what every token out there may do.
const READS: [&str; 13] = [
    "GET /activations",
    "GET /applications",
    "GET /applications/{id}",
    "GET /customers",
    "GET /customers/{id}",
    "GET /licences",
    "GET /licences/{id}",
    "GET /overview",
    "GET /products",
    "GET /products/{id}",
    "GET /products/{id}/usage",
    "GET /purchases",
    "GET /purchases/{id}",
];

/// What a token made to change things opens besides. Never the admin's account, its devices and
/// tokens, the preferences or the server's updates.
const CHANGES: [&str; 25] = [
    "DELETE /applications/{id}",
    "DELETE /customers/{id}",
    "DELETE /licences/{id}",
    "DELETE /products/{id}",
    "DELETE /products/{id}/logo",
    "PATCH /customers/{id}",
    "PATCH /licences/{id}",
    "PATCH /products/{id}",
    "POST /activations/{id}/revoke",
    "POST /applications/bulk/delete",
    "POST /applications/bulk/reject",
    "POST /applications/{id}/approve",
    "POST /applications/{id}/reject",
    "POST /customers",
    "POST /licences",
    "POST /licences/bulk/delete",
    "POST /licences/bulk/edit",
    "POST /licences/bulk/revoke",
    "POST /licences/export",
    "POST /licences/{id}/message",
    "POST /licences/{id}/reset",
    "POST /licences/{id}/reveal",
    "POST /licences/{id}/revoke",
    "POST /products",
    "PUT /products/{id}/logo",
];

/// Every path given to a `.route(` under `folder`.
fn routes_in(folder: &Path, found: &mut BTreeSet<String>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            routes_in(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let text = std::fs::read_to_string(&path).unwrap();
            let calls = text.split(".route(").skip(1);
            found.extend(calls.filter_map(|call| Some(call.trim_start().strip_prefix('"')?.split_once('"')?.0.into())));
        }
    }
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn each_kind_of_token_opens_these_endpoints_and_no_other(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let (_, reads) = made(&fixture, &browser, true).await;
    let changes = made_to_change(&fixture, &browser).await;
    let mut routes = BTreeSet::new();
    routes_in(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut routes);
    assert!(routes.len() > 50 && routes.contains("/licences/{id}/reveal"), "{routes:?}");

    let both: BTreeSet<&str> = READS.into_iter().chain(CHANGES).collect();
    for (token, expected) in [(reads, READS.into_iter().collect()), (changes, both)] {
        let (open, closed) = opened(&fixture, &routes, &token).await;
        assert_eq!(open.iter().map(String::as_str).collect::<BTreeSet<_>>(), expected);
        assert!(closed > 20, "only {closed} closed endpoints were found");
    }
}

/// The admin endpoints among `routes` that `token` opens, and how many it doesn't.
async fn opened(fixture: &Fixture, routes: &BTreeSet<String>, token: &str) -> (BTreeSet<String>, usize) {
    let (mut open, mut closed) = (BTreeSet::new(), 0);
    for route in routes {
        let path = format!("/api/admin{}", route.replace("{id}", "01900000-0000-7000-8000-000000000001"));
        for method in [Method::GET, Method::POST, Method::PUT, Method::PATCH, Method::DELETE] {
            let call = || Call::new(method.clone(), &path).json(json!({}));
            // only what asks for a session is the admin's; the rest is public, or not there
            if call().send(&fixture.app).await.error() != "unauthorized" {
                continue;
            }
            let status = call().bearer(token).send(&fixture.app).await.status;
            if status == StatusCode::UNAUTHORIZED {
                closed += 1;
            } else if status != StatusCode::NOT_FOUND || route.contains("{id}") {
                // a public path (`/applications/form`) reads here as an ID that doesn't exist
                open.insert(format!("{method} {route}"));
            }
        }
    }
    (open, closed)
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_wrong_token_is_refused_even_beside_a_good_session(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    for token in ["", "clavren_read_nonsense", &browser.cookie] {
        let call = Call::new(Method::GET, "/api/admin/overview").signed_in(&browser).bearer(token);
        assert_token_refused(&call.send(&fixture.app).await, token);
    }
    let (_, token) = made(&fixture, &browser, true).await;
    let as_session = Browser { cookie: token.clone(), csrf: String::new() };
    let reply = Call::new(Method::GET, "/api/admin/overview").signed_in(&as_session).send(&fixture.app).await;
    assert_eq!(reply.error(), "unauthorized", "a token is no session");
}
