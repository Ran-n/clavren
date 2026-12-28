/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/22 00:10:50.734997
+ Revised: 	2026/12/28 14:23:38.860543
*/

//! The database dump inside a backup. `backup-v1.dump` was made by `pg_dump` with the flags
//! `deploy/clavren-backup.sh` uses, from the fixed rows; every kept `backup-v*.dump` must restore
//! over the current schema with `deploy/clavren-restore.sh`'s own function, migrate and give the
//! fixed rows back. A fresh dump must list the same objects as the newest golden one, so a schema
//! or format change can't slip by: it needs a new golden file, with the old one kept.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use clavren::crypto::key_ring::KeyRing;
use clavren::crypto::master_key::MasterKey;
use clavren::database::MIGRATOR;
use clavren::licences::secrets;
use sqlx::PgPool;

use crate::common::TEST_MASTER_KEY;
use crate::common::postgres::{bash, database_url, pg_tool, run};
use crate::{fixed_rows, golden_dir, insert, updating};

fn script(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../deploy").join(name);
    std::fs::read_to_string(path).unwrap()
}

/// The flags the backup script passes to `pg_dump`, read from the script itself.
fn dump_flags() -> Vec<String> {
    let text = script("clavren-backup.sh");
    let line = text.lines().find(|line| line.starts_with("pg_dump ")).unwrap();
    line.split_whitespace()
        .filter(|word| (word.starts_with("--") && !word.contains('=')) || word.starts_with("--format="))
        .map(str::to_string)
        .collect()
}

/// Restores `dump` over the database at `url` with the restore script's own `restore_database`.
fn restore_with_the_script(dump: &Path, url: &str) -> Output {
    let text = script("clavren-restore.sh");
    let start = text.find("restore_database() {").unwrap();
    let end = start + text[start..].find("\n}\n").unwrap() + 3;
    let folder = tempfile::tempdir().unwrap();
    let runner = folder.path().join("restore.sh");
    std::fs::write(&runner, format!("set -euo pipefail\n{}restore_database \"$1\" \"$2\"\n", &text[start..end]))
        .unwrap();
    // psql and pg_restore may be found outside PATH (pg_tool)
    let programs = pg_tool("psql").parent().filter(|folder| folder.is_absolute()).map(Path::to_path_buf).into_iter();
    let path = std::env::var_os("PATH").unwrap_or_default();
    let path = std::env::join_paths(programs.chain(std::env::split_paths(&path))).unwrap();
    Command::new(bash()).arg(&runner).arg(dump).arg(url).env("PATH", path).output().unwrap()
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
    assert_eq!(dump_flags(), ["--format=custom"], "the backup's dump flags changed");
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

/// Regression: `pg_restore --clean` only drops what the dump knows, so a table added since (its
/// foreign keys need the older ones) stopped every restore of an older backup.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn every_kept_backup_restores_and_migrates(pool: PgPool) {
    let url = database_url(&current_database(&pool).await);
    let dumps = kept_dumps();
    assert!(!dumps.is_empty(), "no golden backup in {}", golden_dir().display());
    for dump in dumps {
        // the round before left the current schema, with the fixed rows
        let restored = restore_with_the_script(&dump, &url);
        assert!(restored.status.success(), "{}: {}", dump.display(), String::from_utf8_lossy(&restored.stderr));
        let migrated = PgPool::connect(&url).await.unwrap();
        MIGRATOR.run(&migrated).await.unwrap();
        check_rows(&migrated, &dump).await;
        migrated.close().await;
    }
}

/// psql commits what it got when a `--single-transaction` input ends early; the script must not.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_damaged_backup_changes_nothing(pool: PgPool) {
    let keys = KeyRing::new(MasterKey::from_bytes(TEST_MASTER_KEY));
    insert(&pool, &keys, &fixed_rows()).await;
    let url = database_url(&current_database(&pool).await);
    let whole = std::fs::read(kept_dumps().pop().unwrap()).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let cut = folder.path().join("cut.dump");
    // enough for pg_restore to write part of the tables before it notices
    std::fs::write(&cut, &whole[..whole.len() * 9 / 10]).unwrap();
    let restored = restore_with_the_script(&cut, &url);
    assert!(!restored.status.success(), "a damaged backup must not count as restored");
    check_rows(&pool, &cut).await;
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
