// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:51.227947
//+ Revised: 	2026/11/22 00:10:51.227947
// -----------------------------------------------------------------------------

//! The audit log stores only the action; the record type is worked out from it in code
//! (`clavren::audit::AuditAction`). The down migration that puts the column back spells the same
//! mapping out in SQL, so the two must list exactly the same actions with the same types.

use std::collections::BTreeMap;

use clavren::audit::AuditAction;

fn down_migration_mapping() -> BTreeMap<String, String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../migrations/20261121000001_audit_entity_type.down.sql");
    let sql = std::fs::read_to_string(path).unwrap();
    sql.lines()
        .filter_map(|line| line.trim().strip_prefix("WHEN '"))
        .map(|rest| {
            let (action, rest) = rest.split_once("' THEN '").unwrap();
            (action.to_string(), rest.trim_end_matches('\'').to_string())
        })
        .collect()
}

#[test]
fn every_action_has_a_record_type_and_the_down_migration_lists_the_same() {
    let in_code: BTreeMap<String, String> =
        AuditAction::ALL.iter().map(|action| (action.as_str().to_string(), action.entity_type().to_string())).collect();
    assert_eq!(in_code.len(), AuditAction::ALL.len(), "every action once");
    assert!(in_code.values().all(|entity| !entity.is_empty()));
    assert_eq!(down_migration_mapping(), in_code);
}
