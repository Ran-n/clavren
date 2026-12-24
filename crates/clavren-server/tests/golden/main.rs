// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:50.918711
//+ Revised: 	2026/11/22 00:10:50.918711
// -----------------------------------------------------------------------------

//! Formats that outlive a version, pinned by checked-in files: the licences CSV export and the
//! database dump inside a backup (`deploy/clavren-backup.sh`). A round trip passes even when both
//! ends change together; these fail when the format changes by accident, and an old backup must
//! keep restoring.
//!
//! When a format changes on purpose: `CLAVREN_UPDATE_GOLDEN=1 cargo test --test golden` writes the
//! new files, and the old dump is kept beside them as the next `backup-vN.dump`, still restored by
//! `every_kept_backup_restores_and_migrates`.

#![allow(clippy::unwrap_used, clippy::expect_used)] // a test that fails should panic

mod backup;
#[path = "../common/mod.rs"]
mod common;
mod csv;

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use clavren::crypto::key_ring::KeyRing;
use clavren::licences::secrets;
use clavren_protocol::licence_key::LicenceKey;
use sqlx::PgPool;
use uuid::Uuid;

pub fn golden_dir() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

/// `CLAVREN_UPDATE_GOLDEN=1`: write the golden files instead of comparing with them.
pub fn updating() -> bool {
    std::env::var("CLAVREN_UPDATE_GOLDEN").is_ok_and(|value| value == "1")
}

pub struct FixedLicence {
    pub id: Uuid,
    pub key: &'static str,
    pub created_at: &'static str,
    pub expires_at: Option<&'static str>,
    pub notes: Option<&'static str>,
    pub is_test: bool,
    pub price: Option<(i64, &'static str)>,
    pub customer: bool,
}

/// One product, one customer, two licences, one activation and one audit entry, with fixed IDs,
/// keys and times: the same every run.
pub struct FixedRows {
    pub product: Uuid,
    pub customer: Uuid,
    pub licences: [FixedLicence; 2],
    pub activation: Uuid,
    pub audit: Uuid,
}

fn id(last: u8) -> Uuid {
    Uuid::from_bytes([0x01, 0x9a, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, last])
}

pub fn fixed_rows() -> FixedRows {
    FixedRows {
        product: id(1),
        customer: id(2),
        licences: [
            FixedLicence {
                id: id(3),
                key: "BRN-7KPX-4M9D-QW2R-8NFC",
                created_at: "2027-01-15T10:00:00Z",
                expires_at: Some("2099-01-15T00:00:00Z"),
                notes: Some("School order 42, \"room B\""),
                is_test: false,
                price: Some((1999, "EUR")),
                customer: true,
            },
            FixedLicence {
                id: id(4),
                key: "BRN-3HTV-9C2M-XK4P-6WQD",
                created_at: "2027-01-16T11:30:00Z",
                expires_at: None,
                notes: None,
                is_test: true,
                price: None,
                customer: false,
            },
        ],
        activation: id(5),
        audit: id(6),
    }
}

fn at(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}

/// Writes the fixed rows into `pool`, sealing the keys with `keys` (the test master key).
pub async fn insert(pool: &PgPool, keys: &KeyRing, rows: &FixedRows) {
    sqlx::query(
        "INSERT INTO products (id, code, name, message_template, created_at, updated_at, price_amount, price_currency)
         VALUES ($1, 'golden-app', 'Golden App', 'Hello {customer_name}: {key}', $2, $2, 1999, 'EUR')",
    )
    .bind(rows.product)
    .bind(at("2027-01-01T09:00:00Z"))
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO customers (id, name, email, created_at, updated_at) VALUES ($1, 'Ana López', 'ana@example.com', $2, $2)")
        .bind(rows.customer)
        .bind(at("2027-01-02T09:00:00Z"))
        .execute(pool)
        .await
        .unwrap();
    for licence in &rows.licences {
        insert_licence(pool, keys, rows, licence).await;
    }
    sqlx::query(
        "INSERT INTO activations (id, license_id, device_public_key, device_name, platform, app_version, activated_at, last_checked_at)
         VALUES ($1, $2, $3, 'Classroom PC', 'windows', '1.4.0', $4, $4)",
    )
    .bind(rows.activation)
    .bind(rows.licences[0].id)
    .bind([7u8; 32].as_slice())
    .bind(at("2027-01-20T08:00:00Z"))
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO audit_logs (id, action, entity_id, metadata, created_at) VALUES ($1, 'licence.issued', $2, '{\"count\": 2}', $3)")
        .bind(rows.audit)
        .bind(rows.licences[0].id)
        .bind(at("2027-01-15T10:00:00Z"))
        .execute(pool)
        .await
        .unwrap();
}

async fn insert_licence(pool: &PgPool, keys: &KeyRing, rows: &FixedRows, licence: &FixedLicence) {
    let key = LicenceKey::parse(licence.key).unwrap();
    sqlx::query(
        "INSERT INTO licenses (id, product_id, customer_id, key_lookup, created_at, expires_at, internal_notes, is_test,
                               price_amount, price_currency)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(licence.id)
    .bind(rows.product)
    .bind(licence.customer.then_some(rows.customer))
    .bind(secrets::lookup_hash(keys, &key).as_slice())
    .bind(at(licence.created_at))
    .bind(licence.expires_at.map(at))
    .bind(licence.notes)
    .bind(licence.is_test)
    .bind(licence.price.map(|(amount, _)| amount))
    .bind(licence.price.map(|(_, currency)| currency))
    .execute(pool)
    .await
    .unwrap();
    let sealed = secrets::seal(keys, &key, licence.id, rows.product).unwrap();
    sqlx::query(
        "INSERT INTO license_key_secrets (license_id, ciphertext, nonce, encryption_version) VALUES ($1, $2, $3, $4)",
    )
    .bind(licence.id)
    .bind(sealed.ciphertext)
    .bind(sealed.nonce.as_slice())
    .bind(secrets::ENCRYPTION_VERSION)
    .execute(pool)
    .await
    .unwrap();
}

#[test]
fn the_fixed_rows_are_the_same_every_time() {
    let describe = |rows: FixedRows| {
        let licences: Vec<String> = rows
            .licences
            .iter()
            .map(|l| {
                format!(
                    "{} {} {} {:?} {:?} {} {:?} {}",
                    l.id, l.key, l.created_at, l.expires_at, l.notes, l.is_test, l.price, l.customer
                )
            })
            .collect();
        format!("{} {} {licences:?} {} {}", rows.product, rows.customer, rows.activation, rows.audit)
    };
    assert_eq!(describe(fixed_rows()), describe(fixed_rows()));
}
