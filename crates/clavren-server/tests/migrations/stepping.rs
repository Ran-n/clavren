// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:51.130604
//+ Revised: 	2026/11/23 01:27:37.799540
// -----------------------------------------------------------------------------

//! Every migration, one at a time, with data in the tables: after each step up a row goes into
//! every table that has none yet (built from the columns that exist at that revision), and after
//! each step up and each step down every earlier row is still there with the same values in the
//! columns that still exist. The list comes from `migrations/`, so a migration added later is
//! walked without touching this test.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value;
use sqlx::migrate::Migrator;
use sqlx::{AssertSqlSafe, PgPool};

/// A column a migration drops on purpose, so its values are expected to go.
struct ExpectedLoss {
    /// The migration's version; a loss going up is this version's up, going down its down.
    version: i64,
    table: &'static str,
    column: &'static str,
    #[allow(dead_code)] // the reason is for the reader
    reason: &'static str,
}

const EXPECTED_LOSSES: &[ExpectedLoss] = &[ExpectedLoss {
    version: 20261121000001,
    table: "audit_logs",
    column: "entity_type",
    reason: "derived from the action instead; the down migration fills it back from the same mapping",
}];

/// Values for columns whose checks a generic value would fail, by table and column.
const SAMPLE_VALUES: &[(&str, &str, &str)] = &[
    ("products", "code", "'sample-app'"),
    ("activations", "platform", "'windows'"),
    ("activations", "app_version", "'1.0.0'"),
    (
        "activations",
        "device_public_key",
        "'\\x0707070707070707070707070707070707070707070707070707070707070707'::bytea",
    ),
    ("admin_users", "username", "'sample'"),
    ("admin_users", "totp_secret_nonce", "'\\x070707070707070707070707070707070707070707070707'::bytea"),
    ("license_key_secrets", "nonce", "'\\x070707070707070707070707070707070707070707070707'::bytea"),
    ("license_applications", "email", "'ana@example.com'"),
    ("license_applications", "source", "'web'"),
    ("check_counts", "hour", "date_trunc('hour', now())"),
    ("audit_logs", "action", "'licence.issued'"),
    ("audit_logs", "entity_type", "'licence'"),
    ("purchases", "currency", "'EUR'"),
];

/// Each migration's up and down files, in version order.
pub fn migration_files(folder: &Path) -> Vec<(i64, Vec<PathBuf>)> {
    let mut by_version: BTreeMap<i64, Vec<PathBuf>> = BTreeMap::new();
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(version) = name.split('_').next().and_then(|digits| digits.parse().ok()) {
            by_version.entry(version).or_default().push(entry.path());
        }
    }
    by_version.into_iter().collect()
}

async fn migrator_of(files: &[(i64, Vec<PathBuf>)], count: usize, folder: &Path) -> Migrator {
    std::fs::create_dir_all(folder).unwrap();
    for (_, paths) in &files[..count] {
        for path in paths {
            std::fs::copy(path, folder.join(path.file_name().unwrap())).unwrap();
        }
    }
    Migrator::new(folder.to_path_buf()).await.unwrap()
}

pub async fn tables_at(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.tables
         WHERE table_schema = 'public' AND table_type = 'BASE TABLE' AND table_name <> '_sqlx_migrations' ORDER BY 1",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

/// `(column, type, referenced table)` for the columns an insert must fill: not null, no default.
async fn required_columns(pool: &PgPool, table: &str) -> Vec<(String, String, Option<String>)> {
    sqlx::query_as(
        "SELECT c.column_name::text, c.data_type::text,
                (SELECT ccu.table_name::text FROM information_schema.key_column_usage k
                   JOIN information_schema.referential_constraints r ON r.constraint_name = k.constraint_name
                   JOIN information_schema.constraint_column_usage ccu ON ccu.constraint_name = r.unique_constraint_name
                  WHERE k.table_name = c.table_name AND k.column_name = c.column_name LIMIT 1)
         FROM information_schema.columns c
         WHERE c.table_schema = 'public' AND c.table_name = $1 AND c.is_nullable = 'NO' AND c.column_default IS NULL
         ORDER BY c.ordinal_position",
    )
    .bind(table)
    .fetch_all(pool)
    .await
    .unwrap()
}

fn generic_value(data_type: &str) -> &'static str {
    match data_type {
        "uuid" => "gen_random_uuid()",
        "bytea" => "'\\x0707070707070707070707070707070707070707070707070707070707070707'::bytea",
        "timestamp with time zone" => "now() + interval '1 day'",
        "bigint" | "integer" | "smallint" => "1",
        "boolean" => "false",
        "jsonb" => "'{}'::jsonb",
        "inet" => "'192.0.2.1'::inet",
        _ => "'sample'",
    }
}

/// Inserts one row into `table`, after one into each table it refers to.
pub async fn insert_sample(pool: &PgPool, table: &str) {
    let mut columns = Vec::new();
    let mut values = Vec::new();
    for (column, data_type, referenced) in required_columns(pool, table).await {
        let value = match (SAMPLE_VALUES.iter().find(|(t, c, _)| *t == table && *c == column), referenced) {
            (Some((_, _, value)), _) => value.to_string(),
            (None, Some(parent)) => {
                Box::pin(ensure_row(pool, &parent)).await;
                format!("(SELECT id FROM {parent} LIMIT 1)")
            }
            (None, None) => generic_value(&data_type).to_string(),
        };
        columns.push(column);
        values.push(value);
    }
    let sql = format!("INSERT INTO {table} ({}) VALUES ({})", columns.join(", "), values.join(", "));
    sqlx::query(AssertSqlSafe(sql.clone())).execute(pool).await.unwrap_or_else(|error| panic!("{sql}: {error}"));
}

async fn ensure_row(pool: &PgPool, table: &str) {
    let rows: i64 =
        sqlx::query_scalar(AssertSqlSafe(format!("SELECT count(*) FROM {table}"))).fetch_one(pool).await.unwrap();
    if rows == 0 {
        insert_sample(pool, table).await;
    }
}

/// Every row of every table, as JSON objects keyed by the row's own JSON (one sample per table).
pub async fn snapshot(pool: &PgPool) -> Snapshot {
    let mut all = BTreeMap::new();
    for table in tables_at(pool).await {
        let rows: Vec<Value> = sqlx::query_scalar(AssertSqlSafe(format!("SELECT to_jsonb(t) FROM {table} t")))
            .fetch_all(pool)
            .await
            .unwrap();
        all.insert(table, rows.into_iter().filter_map(|row| row.as_object().cloned()).collect());
    }
    all
}

type Snapshot = BTreeMap<String, Vec<serde_json::Map<String, Value>>>;

/// Every earlier row is still there with the same values. Going up nothing may vanish but the
/// losses listed for that version; going down the columns and tables the migration added go
/// with it, and everything else must stay as it was.
fn compare(before: &Snapshot, after: &Snapshot, version: i64, up: bool) {
    let step = if up { "up" } else { "down" };
    let expected = |table: &str, column: &str| {
        EXPECTED_LOSSES.iter().any(|loss| loss.version == version && loss.table == table && loss.column == column)
    };
    for (table, rows) in before {
        let Some(now) = after.get(table) else {
            assert!(!up || expected(table, "*"), "up {version} dropped the table {table}");
            continue;
        };
        for row in rows {
            let kept = now.iter().any(|candidate| {
                row.iter().all(|(column, value)| match candidate.get(column) {
                    Some(other) => other == value || expected(table, column),
                    None => !up || expected(table, column),
                })
            });
            assert!(kept, "{step} {version} lost or changed a row of {table}: {row:?}\nnow: {now:?}");
        }
    }
}

/// Walks `folder`'s migrations up one by one, then down one by one, with data.
pub async fn walk(pool: &PgPool, folder: &Path) {
    let files = migration_files(folder);
    let scratch = tempfile::tempdir().unwrap();
    for count in 1..=files.len() {
        let before = snapshot(pool).await;
        migrator_of(&files, count, &scratch.path().join(count.to_string())).await.run(pool).await.unwrap();
        compare(&before, &snapshot(pool).await, files[count - 1].0, true);
        for table in tables_at(pool).await {
            ensure_row(pool, &table).await;
        }
    }
    let all = migrator_of(&files, files.len(), &scratch.path().join("all")).await;
    for count in (0..files.len()).rev() {
        let before = snapshot(pool).await;
        let target = if count == 0 { 0 } else { files[count - 1].0 };
        all.undo(pool, target).await.unwrap();
        compare(&before, &snapshot(pool).await, files[count].0, false);
    }
    assert!(tables_at(pool).await.is_empty(), "every table is gone at zero");
}

fn migrations_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../migrations")
}

#[sqlx::test(migrations = false)]
async fn every_migration_keeps_the_data_of_the_ones_before(pool: PgPool) {
    walk(&pool, &migrations_folder()).await;
}

/// The walk notices a migration that loses data: a planted one that drops a column.
#[sqlx::test(migrations = false)]
async fn the_walk_fails_on_a_migration_that_loses_data(pool: PgPool) {
    let planted = tempfile::tempdir().unwrap();
    for (_, paths) in migration_files(&migrations_folder()) {
        for path in paths {
            std::fs::copy(&path, planted.path().join(path.file_name().unwrap())).unwrap();
        }
    }
    std::fs::write(planted.path().join("29991231000001_lossy.up.sql"), "ALTER TABLE customers DROP COLUMN name;\n")
        .unwrap();
    std::fs::write(
        planted.path().join("29991231000001_lossy.down.sql"),
        "ALTER TABLE customers ADD COLUMN name TEXT;\n",
    )
    .unwrap();
    let walked = tokio::spawn(async move { walk(&pool, planted.path()).await }).await;
    let panic = walked.expect_err("the walk should fail");
    let message = panic.into_panic();
    let text = message.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(text.contains("up 29991231000001 lost or changed a row of customers"), "{text}");
}
