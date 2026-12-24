// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:49.355296
//+ Revised: 	2026/11/22 00:10:49.355296
// -----------------------------------------------------------------------------

//! The database URL: the PostgreSQL schemes only, and never a password in an error.

use super::*;

/// Regression: sqlx parsed a `mysql://` URL as PostgreSQL options without complaint, so the
/// mistake only surfaced as a confusing connection failure.
#[test]
fn a_database_url_for_another_database_is_rejected_without_showing_the_password() {
    for url in ["mysql://user:hunter2@localhost/db", "sqlite://hunter2.db", "hunter2"] {
        let error = with(&[(DATABASE_URL_VAR, url)]).unwrap_err();
        assert!(matches!(error, ConfigError::Invalid { name: DATABASE_URL_VAR, .. }), "{url} accepted");
        assert!(!error.to_string().contains("hunter2"));
    }
}

#[test]
fn both_postgres_url_schemes_are_accepted() {
    assert!(with(&[(DATABASE_URL_VAR, "postgresql://clavren@localhost/clavren")]).is_ok());
    assert!(with(&[(DATABASE_URL_VAR, " postgres://clavren@localhost:5433/clavren ")]).is_ok());
}
