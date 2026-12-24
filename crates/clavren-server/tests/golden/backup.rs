// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:50.734997
//+ Revised: 	2026/11/22 00:10:50.734997
// -----------------------------------------------------------------------------

//! The database dump inside a backup. `backup-v1.dump` was made by `pg_dump` with the flags
//! `deploy/clavren-backup.sh` uses, from the fixed rows; every kept `backup-v*.dump` must restore
//! with the flags `deploy/clavren-restore.sh` uses, migrate to the current schema and give the
//! fixed rows back. A fresh dump must list the same objects as the newest golden one, so a schema
//! or format change can't slip by: it needs a new golden file, with the old one kept.

use std::path::{Path, PathBuf};

use clavren::crypto::key_ring::KeyRing;
use clavren::crypto::master_key::MasterKey;
use clavren::database::MIGRATOR;
use clavren::licences::secrets;
use sqlx::{AssertSqlSafe, Connection, PgConnection, PgPool};
use uuid::Uuid;

use crate::common::TEST_MASTER_KEY;
use crate::common::postgres::{database_url, pg_tool, run};
use crate::{fixed_rows, golden_dir, insert, updating};

/// The flags the backup and restore scripts pass, read from the scripts themselves.
fn script_flags(script: &str, program: &str) -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../deploy").join(script);
    let text = std::fs::read_to_string(path).unwrap();
    let line = text
        .lines()
        .find(|line| line.trim_start().starts_with(program) || line.contains(&format!("! {program} ")))
        .unwrap();
    line.split_whitespace()
        .filter(|word| (word.starts_with("--") && !word.contains('=')) || word.starts_with("--format="))
        .map(str::to_string)
        .collect()
}

fn kept_dumps() -> Vec<PathBuf> {
    let mut dumps: Vec<PathBuf> = std::fs::read_dir(golden_dir())
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("backup-v") && name.ends_with(".dump"))
        })
        .collect();
    dumps.sort();
    dumps
}

/// The dump's objects, without what differs between machines (OIDs, owners).
fn objects(dump: &Path) -> Vec<String> {
    run(&pg_tool("pg_restore"), &["--list", dump.to_str().unwrap()])
        .lines()
        .filter(|line| !line.starts_with(';') && !line.trim().is_empty())
        .map(|line| {
            let words: Vec<&str> = line.split_whitespace().skip(3).collect();
            words[..words.len().saturating_sub(1)].join(" ")
        })
        .collect()
}

async fn current_database(pool: &PgPool) -> String {
    sqlx::query_scalar("SELECT current_database()").fetch_one(pool).await.unwrap()
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_fresh_dump_has_the_same_objects_as_the_newest_golden_one(pool: PgPool) {
    assert_eq!(script_flags("clavren-backup.sh", "pg_dump"), ["--format=custom"], "the backup's dump flags changed");
    let keys = KeyRing::new(MasterKey::from_bytes(TEST_MASTER_KEY));
    insert(&pool, &keys, &fixed_rows()).await;
    let folder = tempfile::tempdir().unwrap();
    let fresh = folder.path().join("fresh.dump");
    let url = database_url(&current_database(&pool).await);
    run(&pg_tool("pg_dump"), &["--format=custom", "--dbname", &url, "--file", fresh.to_str().unwrap()]);
    let newest = kept_dumps().pop().unwrap_or_else(|| golden_dir().join("backup-v1.dump"));
    if updating() {
        std::fs::copy(&fresh, &newest).unwrap();
        return;
    }
    assert_eq!(
        objects(&fresh),
        objects(&newest),
        "the dump changed: keep {} and write the next backup-vN.dump with CLAVREN_UPDATE_GOLDEN=1",
        newest.display()
    );
}

#[tokio::test]
async fn every_kept_backup_restores_and_migrates() {
    let restore_flags = script_flags("clavren-restore.sh", "pg_restore");
    assert!(restore_flags.contains(&"--single-transaction".to_string()), "{restore_flags:?}");
    let dumps = kept_dumps();
    assert!(!dumps.is_empty(), "no golden backup in {}", golden_dir().display());
    for dump in dumps {
        restore_and_check(&dump, &restore_flags).await;
    }
}

async fn restore_and_check(dump: &Path, flags: &[String]) {
    let name = format!("clavren_golden_{}", Uuid::new_v4().simple());
    let mut server = PgConnection::connect(&database_url("postgres")).await.unwrap();
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE \"{name}\""))).execute(&mut server).await.unwrap();
    let url = database_url(&name);
    let mut args: Vec<&str> = flags.iter().map(String::as_str).collect();
    args.extend(["--dbname", &url, dump.to_str().unwrap()]);
    run(&pg_tool("pg_restore"), &args);
    let pool = PgPool::connect(&url).await.unwrap();
    MIGRATOR.run(&pool).await.unwrap();
    check_rows(&pool, dump).await;
    pool.close().await;
    sqlx::query(AssertSqlSafe(format!("DROP DATABASE \"{name}\" WITH (FORCE)"))).execute(&mut server).await.unwrap();
}

async fn check_rows(pool: &PgPool, dump: &Path) {
    let rows = fixed_rows();
    let shown = dump.display();
    let product: (String, i64) = sqlx::query_as("SELECT code, price_amount FROM products WHERE id = $1")
        .bind(rows.product)
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(product, ("golden-app".to_string(), 1999), "{shown}");
    let customer: String = sqlx::query_scalar("SELECT name FROM customers WHERE id = $1")
        .bind(rows.customer)
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(customer, "Ana López", "{shown}");
    let keys = KeyRing::new(MasterKey::from_bytes(TEST_MASTER_KEY));
    for licence in &rows.licences {
        let (ciphertext, nonce): (Vec<u8>, Vec<u8>) =
            sqlx::query_as("SELECT ciphertext, nonce FROM license_key_secrets WHERE license_id = $1")
                .bind(licence.id)
                .fetch_one(pool)
                .await
                .unwrap();
        let key = secrets::open(&keys, &ciphertext, &nonce, licence.id, rows.product).unwrap();
        assert_eq!(key.formatted(), licence.key, "{shown}: the key still opens with the same master key");
    }
    let activations: i64 = sqlx::query_scalar("SELECT count(*) FROM activations WHERE id = $1")
        .bind(rows.activation)
        .fetch_one(pool)
        .await
        .unwrap();
    let audit: String = sqlx::query_scalar("SELECT action FROM audit_logs WHERE id = $1")
        .bind(rows.audit)
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!((activations, audit.as_str()), (1, "licence.issued"), "{shown}");
}
