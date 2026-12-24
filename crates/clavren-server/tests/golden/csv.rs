// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:50.826159
//+ Revised: 	2026/11/22 00:10:50.826159
// -----------------------------------------------------------------------------

//! The licences CSV export of the fixed rows, byte for byte against `licences-v1.csv`.

use axum::http::{Method, StatusCode};
use serde_json::json;
use sqlx::PgPool;

use crate::common::api::Admin;
use crate::{fixed_rows, golden_dir, insert, updating};

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn the_csv_export_matches_its_golden_file(pool: PgPool) {
    let admin = Admin::new(pool.clone()).await;
    let rows = fixed_rows();
    insert(&pool, &admin.fixture.state.keys, &rows).await;
    let ids: Vec<String> = rows.licences.iter().map(|licence| licence.id.to_string()).collect();
    let reply = admin.call(Method::POST, "/api/admin/licences/export", Some(json!({ "ids": ids }))).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
    let golden = golden_dir().join("licences-v1.csv");
    if updating() {
        std::fs::write(&golden, &reply.text).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&golden).unwrap();
    assert_eq!(reply.text, expected, "the CSV format changed: if on purpose, regenerate with CLAVREN_UPDATE_GOLDEN=1");
}
