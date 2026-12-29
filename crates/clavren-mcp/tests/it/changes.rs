/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 11:14:57.738529
+ Revised: 	2026/12/29 12:42:58.994803
*/

//! The tools that change something: each asks the user first, does what it says on a real server, and
//! gives no key to Claude but the one the user asked to see.

use std::path::PathBuf;

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::program::Serving;
use crate::server::Running;

const WHY: &str = "A test";

/// `arguments` with the explanation every change needs.
fn why(mut arguments: Value) -> Value {
    arguments["explanation"] = json!(WHY);
    arguments
}

/// Whether `text` has something shaped as a licence key: a prefix and four groups of four.
fn holds_a_key(text: &str) -> bool {
    text.split(|letter: char| !letter.is_ascii_alphanumeric() && letter != '-').any(|word| {
        let groups: Vec<&str> = word.split('-').collect();
        groups.len() == 5 && groups[1..].iter().all(|group| group.len() == 4) && word == word.to_uppercase()
    })
}

/// The one file whose path `keys` gives, read and removed.
fn taken(keys: &Value) -> String {
    let path = PathBuf::from(keys["in_the_file"].as_str().unwrap_or_else(|| panic!("no file: {keys}")));
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    text
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn every_tool_that_changes_something_asks_the_user(pool: PgPool) {
    let running = Running::start(pool).await;
    let mut serving = running.serving(true).await;
    let blocking = tokio::task::spawn_blocking(move || {
        let offered = serving.tools();
        let mut acting = 0;
        for tool in &offered {
            let name = tool["name"].as_str().unwrap();
            let asks = tool["_meta"]["anthropic/requiresUserInteraction"] == true;
            let acts = name.starts_with("change_") || name.starts_with("keys_");
            assert_eq!((asks, tool["annotations"]["readOnlyHint"] == false), (acts, acts), "{name}");
            if !acts {
                continue;
            }
            acting += 1;
            let required = tool["inputSchema"]["required"].as_array().unwrap();
            assert!(required.contains(&json!("explanation")), "{name}");
            assert_eq!(tool["outputSchema"]["type"], "object", "{name}");
        }
        assert_eq!(acting, 18);

        // whatever the program that asks does, this token changes nothing
        let customer = why(json!({ "name": "Bo" }));
        let told = serving.failure("change_create_customer", customer);
        assert!(told.contains("only reads") && told.contains("May make changes"), "{told}");
        serving.stop();
    });
    blocking.await.unwrap();
    let customers: i64 = sqlx::query_scalar("SELECT count(*) FROM customers").fetch_one(&running.pool).await.unwrap();
    assert_eq!(customers, 0);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn what_the_user_read_and_what_happens_are_the_same(pool: PgPool) {
    let running = Running::start(pool).await;
    let (licence, application) = running.with_ana().await;
    let mut serving = running.serving_changes().await;
    let blocking = tokio::task::spawn_blocking(move || {
        // a misspelled argument is refused by every tool, not dropped
        for tool in serving.tools() {
            let name = tool["name"].as_str().unwrap();
            let told = serving.failure(name, why(json!({ "expires": "2027-07-01T00:00:00Z" })));
            assert!(told.contains("has no argument") && told.contains("nothing was done"), "{name}: {told}");
        }
        let customer = serving.call("read_licence", json!({ "id": licence }))["customer"].clone();
        let product = serving.call("read_product", json!({ "product": "my-app" }))["id"].clone();
        let of = |people: &str, name: &str, product: &str| json!({ "ids": [if people == "customers" { licence } else { application }], "product": product, people: [name] });
        for (tool, arguments, part) in [
            ("change_revoke_licences", of("customers", "Bo", "my-app"), "wasn't named"),
            ("change_delete_licences", of("customers", "Ana López", "other-app"), "of the product `my-app`"),
            ("change_reject_applications", of("applicants", "Bo", "my-app"), "wasn't named"),
            ("change_delete_applications", of("applicants", "Bo", "my-app"), "wasn't named"),
            ("change_delete_customer", json!({ "id": customer, "name": "Bo" }), "wasn't named"),
            (
                "change_approve_application",
                json!({ "id": application, "product": "my-app", "applicant": "Bo", "customer": customer, "customer_name": "Ana López" }),
                "wasn't named",
            ),
            ("change_product_logo", json!({ "product": "my-app" }), "either svg_file or remove"),
            (
                "change_approve_application",
                json!({ "id": application, "product": "my-app", "applicant": "Ana López", "customer": customer, "customer_name": "Bo" }),
                "wasn't named",
            ),
            (
                "change_issue_licences",
                json!({ "product": "my-app", "customer": customer, "customer_name": "Bo" }),
                "wasn't named",
            ),
            ("change_issue_licences", json!({ "product": "my-app", "customer": customer }), "go together"),
            ("change_edit_licences", json!({ "licences": [licence], "customer": customer }), "go together"),
            (
                "change_edit_licences",
                json!({ "licences": [licence], "expires_at": null, "internal_notes": "School" }),
                "`expires_at` is null",
            ),
            ("change_delete_product", json!({ "product": product, "licences_lost": 1 }), "by its code"),
        ] {
            let told = serving.failure(tool, why(arguments));
            assert!(told.contains(part) && !told.contains("Ana"), "{tool}: {told}");
        }
        assert_eq!(serving.call("read_licence", json!({ "id": licence }))["state"], "redeemed");
        serving.stop();
    });
    blocking.await.unwrap();
    let changes: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE metadata->>'api_token' = 'Claude'")
        .fetch_one(&running.pool)
        .await
        .unwrap();
    assert_eq!(changes, 0);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_product_is_made_sold_and_deleted_and_no_key_is_told(pool: PgPool) {
    let running = Running::start(pool).await;
    let mut serving = running.serving_changes().await;
    let blocking = tokio::task::spawn_blocking(move || {
        let mut told = Vec::new();
        let mut call = |serving: &mut Serving, tool: &str, arguments: Value| {
            let answer = serving.call(tool, why(arguments));
            told.push(answer.to_string());
            answer
        };
        let price = json!({ "amount_in_minor_units": 1999, "currency": "EUR" });
        let new = json!({ "name": "My App", "code": "my-app", "trial_minutes": 120, "price": price, "message_template": "Hi {customer_name}, your key of {product_name}: {key}" });
        let product = call(&mut serving, "change_create_product", new);
        assert_eq!((&product["trial_minutes"], &product["price"]), (&json!(120), &price));
        let test_licence = product["test_licence"]["id"].clone();
        let test_key = call(&mut serving, "keys_hand_over", json!({ "licences": [test_licence], "keys_to": "file" }));
        assert!(holds_a_key(&taken(&test_key["keys"])));

        let edit = json!({ "product": "my-app", "name": "Mine", "clear": ["trial_minutes"] });
        let edited = call(&mut serving, "change_edit_product", edit);
        assert_eq!(
            (&edited["name"], &edited["trial_minutes"], &edited["price"]),
            (&json!("Mine"), &Value::Null, &price)
        );

        let person = json!({ "name": "Ana López", "email": "ana@example.com" });
        let issue = json!({ "product": "my-app", "quantity": 2, "new_customer": person });
        let issued = call(&mut serving, "change_issue_licences", issue);
        let licences = issued["licences"].clone();
        let keys = taken(&issued["keys"]);
        assert_eq!(keys.lines().filter(|line| holds_a_key(line)).count(), 2);
        let again = json!({ "licences": licences });
        let csv = taken(&call(&mut serving, "keys_hand_over", again)["keys"]);
        assert!(keys.lines().all(|key| csv.contains(key)) && csv.contains("ana@example.com"), "the same keys");
        let one = json!({ "licences": [licences[0]], "keys_to": "file", "as_message": true });
        let message = taken(&call(&mut serving, "keys_hand_over", one)["keys"]);
        assert!(message.starts_with("Hi Ana López, your key of Mine: ") && holds_a_key(&message), "{message}");

        let edit = json!({ "licences": licences, "expires_at": "2099-01-01T00:00:00Z", "internal_notes": "School" });
        assert_eq!(call(&mut serving, "change_edit_licences", edit)["updated"], 2);
        let gone =
            json!({ "ids": [licences[0]], "product": "my-app", "customers": ["Ana López"], "reason": "Paid back" });
        assert_eq!(call(&mut serving, "change_revoke_licences", gone)["revoked"], 1);
        let named = json!({ "ids": [licences[0]], "product": "my-app", "customers": ["Ana López"] });
        let twice = serving.failure("change_revoke_licences", why(named.clone()));
        assert!(twice.contains("licence_revoked"), "{twice}");
        let left = call(&mut serving, "keys_hand_over", json!({ "licences": licences }));
        assert_eq!(left["without_key"], json!([licences[0]]));
        taken(&left["keys"]);
        let deleted = call(&mut serving, "change_delete_licences", named);
        assert_eq!(deleted, json!({ "deleted": 1, "in_use": 0 }));

        for answer in &told {
            assert!(!holds_a_key(answer) && !answer.to_lowercase().contains("ana"), "{answer}");
        }
        // the one tool that shows a key, for a user who asked to see it
        let shown = serving.call("keys_show_in_chat", why(json!({ "licence": licences[1] })));
        assert!(keys.contains(shown["text"].as_str().unwrap()));

        let wrong = serving.failure("change_delete_product", why(json!({ "product": "my-app", "licences_lost": 1 })));
        assert!(wrong.contains("it has 2 licences"), "{wrong}");
        let all = why(json!({ "product": "my-app", "licences_lost": 2 }));
        assert_eq!(serving.call("change_delete_product", all), json!({ "done": true }));
        assert_eq!(serving.call("list_products", json!({}))["items"], json!([]));
        let log = serving.stop();
        assert!(!holds_a_key(&log) && !log.to_lowercase().contains("ana") && !log.contains("clavren_change_"), "{log}");
    });
    blocking.await.unwrap();
    let through: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE metadata->>'api_token' = 'Claude'")
        .fetch_one(&running.pool)
        .await
        .unwrap();
    assert!(through > 10, "{through}");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn customers_computers_and_applications_are_changed_too(pool: PgPool) {
    let running = Running::start(pool).await;
    let (licence, application) = running.with_ana().await;
    let logo = running.folder.path().join("logo.svg");
    std::fs::write(&logo, r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"/>"#).unwrap();
    let mut serving = running.serving_changes().await;
    let blocking = tokio::task::spawn_blocking(move || {
        let computers = serving.call("list_activations", json!({}));
        let computer = computers["items"][0]["id"].clone();
        let customer = serving.call("read_licence", json!({ "id": licence }))["customer"].clone();
        for (tool, arguments) in [
            ("change_product_logo", json!({ "product": "my-app", "svg_file": logo })),
            ("change_product_logo", json!({ "product": "my-app", "remove": true })),
            ("change_end_activation", json!({ "id": computer })),
            ("change_edit_customer", json!({ "id": customer, "name": "Ana L.", "clear": ["notes"] })),
            (
                "change_approve_application",
                json!({ "id": application, "product": "my-app", "applicant": "Ana López", "customer": customer, "customer_name": "Ana L." }),
            ),
            (
                "change_delete_applications",
                json!({ "ids": [application], "product": "my-app", "applicants": ["Ana López"] }),
            ),
            ("change_delete_customer", json!({ "id": customer, "name": "Ana L." })),
        ] {
            let answer = serving.call(tool, why(arguments));
            assert!(!answer.to_string().contains("Ana"), "{tool}: {answer}");
        }
        let after = serving.call("read_licence", json!({ "id": licence }));
        assert_eq!((&after["state"], &after["customer"]), (&json!("unused"), &Value::Null));
        for (tool, arguments, part) in [
            ("change_free_licence", json!({ "id": licence }), "licence_not_in_use"),
            (
                "change_reject_applications",
                json!({ "ids": [application], "product": "my-app", "applicants": ["Ana López"] }),
                "nothing with that ID",
            ),
            ("change_edit_customer", json!({ "id": customer }), "nothing to change"),
            ("change_create_customer", json!({ "name": "" }), "name"),
            ("keys_hand_over", json!({ "licences": [] }), "no IDs"),
        ] {
            let told = serving.failure(tool, why(arguments));
            assert!(told.contains(part), "{tool}: {told}");
        }
        let others = json!({ "ids": [licence], "product": "my-app", "customers": ["Bo"] });
        assert!(serving.failure("change_delete_licences", why(others)).contains("nobody's"));
        let silent = serving.failure("change_create_customer", json!({ "name": "Bo", "explanation": " " }));
        assert!(silent.contains("explanation is empty"), "{silent}");
        serving.stop();
    });
    blocking.await.unwrap();
}
