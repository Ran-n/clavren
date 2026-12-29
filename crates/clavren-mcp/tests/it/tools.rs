/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.558018
+ Revised: 	2026/12/29 12:42:59.654599
*/

//! What each tool answers, and that only the `personal_` ones hold personal data.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::program::Serving;
use crate::server::Running;

/// Every way Ana is written in [`Running::with_ana`].
fn names_ana(text: &str) -> bool {
    text.to_lowercase().contains("ana")
}

/// The fields of `answer` that its tool's output schema doesn't have, at the top.
fn undeclared(tool: &Value, answer: &Value) -> Vec<String> {
    let declared = &tool["outputSchema"]["properties"];
    answer.as_object().unwrap().keys().filter(|field| declared[field.as_str()].is_null()).cloned().collect()
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn the_everyday_tools_name_nobody_even_with_a_token_that_could(pool: PgPool) {
    let running = Running::start(pool).await;
    let (licence, application) = running.with_ana().await;
    let mut serving = running.serving(true).await;
    let blocking = tokio::task::spawn_blocking(move || {
        let offered = serving.tools();
        let reads = |tool: &&Value| tool["annotations"]["readOnlyHint"] == true;
        let everyday = |tool: &&Value| reads(tool) && !tool["name"].as_str().unwrap().starts_with("personal_");
        assert_eq!(offered.iter().filter(everyday).count(), 8);
        for tool in &offered {
            assert!(tool["outputSchema"]["type"] == "object", "{tool}");
        }
        for tool in offered.iter().filter(everyday) {
            let name = tool["name"].as_str().unwrap();
            let arguments = match name {
                "read_product" => json!({ "product": "MY-APP" }),
                "read_licence" => json!({ "id": licence }),
                "overview" | "list_products" => json!({}),
                _ => json!({ "product": "my-app" }),
            };
            let answer = serving.call(name, arguments);
            assert!(!names_ana(&answer.to_string()), "{name}: {answer}");
            assert_eq!(undeclared(tool, &answer), Vec::<String>::new(), "{name}");
            assert!(answer["items"].as_array().is_none_or(|items| !items.is_empty()), "{name} found nothing");
        }
        check_answers(&mut serving);

        let customers = serving.call("personal_find_customers", json!({ "search": "ana@" }));
        assert_eq!(customers["items"][0]["name"], "Ana López");
        let customer = serving.call("list_licences", json!({}))["items"][0]["customer"].clone();
        assert_eq!(serving.call("personal_read_customer", json!({ "id": customer })), customers["items"][0]);
        for search in ["", " ", " a "] {
            let everyone = serving.failure("personal_find_customers", json!({ "search": search }));
            assert!(everyone.contains("at least 2 characters"), "{everyone}");
        }
        let applicant = serving.call("personal_read_application", json!({ "id": application }));
        assert_eq!((&applicant["name"], &applicant["message"]), (&json!("Ana López"), &json!("Hello, it is Ana")));
        let notes = serving.call("personal_read_licence_notes", json!({ "id": licence }));
        assert_eq!(notes["internal_notes"], "Ana has two PCs");
        assert_eq!(notes["latest_computer"]["device_name"], "ANA-LAPTOP");
        let log = serving.stop();
        assert!(log.contains("asked the server") && !names_ana(&log) && !log.contains("clavren_read_"), "{log}");
    });
    blocking.await.unwrap();
}

/// The figures of [`Running::with_ana`], as the tools give them.
fn check_answers(serving: &mut Serving) {
    let price = json!({ "amount_in_minor_units": 1999, "currency": "EUR" });
    let overview = serving.call("overview", json!({}));
    assert_eq!((&overview["redeemed"], &overview["pending_applications"]), (&json!(1), &json!(1)));
    assert_eq!(overview["charged"][0]["total_in_minor_units"], 1999);
    let product = serving.call("read_product", json!({ "product": "my-app" }));
    assert_eq!((&product["price"], &product["usage"]), (&price, &json!({ "licences": 1, "in_use": 1 })));
    let licence = &serving.call("list_licences", json!({ "state": "redeemed", "order": "expiry" }))["items"][0];
    assert_eq!((&licence["product"]["code"], &licence["price"]), (&json!("my-app"), &price));
    assert_eq!(licence["latest_computer"]["app_version"], "1.2.0");
    let sale = &serving.call("list_purchases", json!({ "state": "paid" }))["items"][0];
    assert_eq!((&sale["total"], &sale["licences"]), (&price, &json!([licence["id"]])));
    for (tool, filter) in [
        ("list_licences", json!({ "state": "revoked" })),
        ("list_activations", json!({ "state": "revoked", "licence": licence["id"] })),
        ("list_applications", json!({ "state": "rejected" })),
        ("list_purchases", json!({ "waiting": true })),
        ("list_licences", json!({ "product": "other-app" })),
        ("list_products", json!({ "active": false })),
    ] {
        assert_eq!(serving.call(tool, filter.clone())["items"], json!([]), "{tool} {filter}");
    }
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_plain_token_gets_no_personal_data_and_bad_requests_say_why(pool: PgPool) {
    let running = Running::start(pool).await;
    let (licence, application) = running.with_ana().await;
    let mut serving = running.serving(false).await;
    let blocking = tokio::task::spawn_blocking(move || {
        let found = serving.failure("personal_find_customers", json!({ "search": "ana" }));
        assert!(found.contains("may not see personal data"), "{found}");
        for (tool, id) in [("personal_read_application", application), ("personal_read_licence_notes", licence)] {
            let answer = serving.ask("tools/call", json!({ "name": tool, "arguments": { "id": id } }));
            assert_eq!(answer["result"]["isError"], true, "{tool}");
            assert!(answer.to_string().contains("may not see personal data") && !answer.to_string().contains("Ana"));
        }
        assert_eq!(serving.call("read_licence", json!({ "id": licence }))["state"], "redeemed");
        for (tool, arguments, part) in [
            ("read_licence", json!({ "id": "../session" }), "isn't an ID"),
            ("read_licence", json!({ "id": application }), "nothing with that ID"),
            ("read_product", json!({ "product": "no-such-app" }), "no product has the code"),
            ("list_licences", json!({ "limit": 101 }), "limit must be between 1 and 100"),
            ("list_licences", json!({ "customer": "ana@example.com" }), "isn't an ID"),
            ("read_product", json!({ "product": "Ana López" }), "no product has the code"),
        ] {
            let told = serving.failure(tool, arguments);
            assert!(told.contains(part), "{tool}: {told}");
        }
        serving.ask("tools/call", json!({ "name": "list_licences", "arguments": { "state": "Ana López" } }));
        serving.ask("tools/call", json!({ "name": "Ana López", "arguments": {} }));
        let log = serving.stop();
        assert!(log.contains("bad input") && !names_ana(&log), "what was asked is not logged: {log}");
    });
    blocking.await.unwrap();
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_list_goes_on_where_its_cursor_says(pool: PgPool) {
    let running = Running::start(pool).await;
    // more than a page of the lookup by code too
    sqlx::query("INSERT INTO products (code, name) SELECT 'app-' || n, 'App ' || lpad(n::text, 3, '0') FROM generate_series(1, 120) n")
        .execute(&running.pool)
        .await
        .unwrap();
    let mut serving = running.serving(false).await;
    let blocking = tokio::task::spawn_blocking(move || {
        let first = serving.call("list_products", json!({}));
        assert_eq!((first["items"].as_array().unwrap().len(), &first["items"][0]["code"]), (25, &json!("app-1")));
        let next = serving.call("list_products", json!({ "limit": 2, "cursor": first["next_cursor"] }));
        assert_eq!(next["items"][0]["code"], "app-26");
        assert_eq!(serving.call("read_product", json!({ "product": "app-119" }))["name"], "App 119");
        serving.stop();
    });
    blocking.await.unwrap();
}
