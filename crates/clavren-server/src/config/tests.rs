// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/02 19:43:35.918280
//+ Revised: 	2026/11/22 00:10:42.658181
// -----------------------------------------------------------------------------

use std::collections::HashMap;
use std::net::IpAddr;
use std::time::Duration;

use super::*;

mod database;
mod features;
mod limits;
mod listening;
mod proxies;

fn lookup_from(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let values: HashMap<String, String> = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    move |name| values.get(name).cloned()
}

fn minimal() -> Vec<(&'static str, &'static str)> {
    vec![
        (DATABASE_URL_VAR, "postgres://clavren:secret@localhost:5432/clavren"),
        (PUBLIC_URL_VAR, "https://licences.example.com"),
    ]
}

fn with(overrides: &[(&'static str, &'static str)]) -> Result<Config, ConfigError> {
    let mut pairs = minimal();
    pairs.retain(|(name, _)| !overrides.iter().any(|(other, _)| other == name));
    pairs.extend_from_slice(overrides);
    Config::from_lookup(lookup_from(&pairs))
}

fn assert_invalid(result: Result<Config, ConfigError>, variable: &str) {
    match result {
        Err(ConfigError::Invalid { name, .. }) => assert_eq!(name, variable),
        other => panic!("expected {variable} to be rejected, got {other:?}"),
    }
}

#[test]
fn minimal_configuration_uses_the_defaults() {
    let config = with(&[]).unwrap();
    assert_eq!(config.listen_address, "127.0.0.1:8080".parse().unwrap());
    assert_eq!(config.data_dir, PathBuf::from("/var/lib/clavren"));
    assert_eq!(config.public_url, "https://licences.example.com");
    assert_eq!(config.proxies.trusted, ["127.0.0.1".parse::<IpAddr>().unwrap(), "::1".parse().unwrap()]);
    assert_eq!(config.proxies.client_ip_header, "cf-connecting-ip");
    assert_eq!(config.admin.session_idle, Duration::from_secs(12 * 3600));
    assert_eq!(config.admin.session_lifetime, Duration::from_secs(7 * 24 * 3600));
    assert_eq!((config.admin.login_max_failures, config.admin.login_failure_window), (5, Duration::from_secs(900)));
    assert!(config.admin.secure_cookies);
    assert_eq!(config.licensing.token_lifetime, Duration::from_secs(30 * 24 * 3600));
    assert_eq!(config.licensing.signing_key_version, 1);
}

#[test]
fn the_defaults_match_the_default_settings() {
    let config = with(&[]).unwrap();
    let (proxies, admin) = (ProxySettings::default(), AdminAuthSettings::default());
    assert_eq!(config.proxies.trusted, proxies.trusted);
    assert_eq!(config.proxies.client_ip_header, proxies.client_ip_header);
    assert_eq!(config.admin.session_idle, admin.session_idle);
    assert_eq!(config.admin.session_lifetime, admin.session_lifetime);
    assert_eq!(config.admin.login_max_failures, admin.login_max_failures);
    assert_eq!(config.admin.login_failure_window, admin.login_failure_window);
    let licensing = LicensingSettings::default();
    assert_eq!(config.licensing.token_lifetime, licensing.token_lifetime);
    assert_eq!(config.licensing.signing_key_version, licensing.signing_key_version);
}

#[test]
fn every_value_can_be_set() {
    let config = with(&[
        (LISTEN_VAR, "0.0.0.0:9000"),
        (DATA_DIR_VAR, "/srv/clavren"),
        (TRUSTED_PROXIES_VAR, "10.0.0.1, 10.0.0.2"),
        (CLIENT_IP_HEADER_VAR, "X-Forwarded-For"),
        (SESSION_IDLE_HOURS_VAR, "2"),
        (SESSION_MAX_DAYS_VAR, "1"),
        (LOGIN_MAX_FAILURES_VAR, "3"),
        (LOGIN_WINDOW_MINUTES_VAR, "60"),
        (TOKEN_DAYS_VAR, "7"),
        (SIGNING_KEY_VERSION_VAR, "2"),
    ])
    .unwrap();
    assert_eq!(config.listen_address, "0.0.0.0:9000".parse().unwrap());
    assert_eq!(config.data_dir, PathBuf::from("/srv/clavren"));
    assert_eq!(config.proxies.trusted.len(), 2);
    assert_eq!(config.proxies.client_ip_header, "x-forwarded-for");
    assert_eq!(config.admin.session_idle, Duration::from_secs(2 * 3600));
    assert_eq!(config.admin.session_lifetime, Duration::from_secs(24 * 3600));
    assert_eq!((config.admin.login_max_failures, config.admin.login_failure_window), (3, Duration::from_secs(3600)));
    assert_eq!(
        (config.licensing.token_lifetime, config.licensing.signing_key_version),
        (Duration::from_secs(7 * 24 * 3600), 2)
    );
}

#[test]
fn missing_required_values_are_named() {
    assert_eq!(Config::from_lookup(lookup_from(&[])).unwrap_err(), ConfigError::Missing(DATABASE_URL_VAR));
    let only_database = lookup_from(&[(DATABASE_URL_VAR, "postgres://localhost/clavren")]);
    assert_eq!(Config::from_lookup(only_database).unwrap_err(), ConfigError::Missing(PUBLIC_URL_VAR));
}

#[test]
fn blank_values_count_as_missing() {
    assert_eq!(with(&[(PUBLIC_URL_VAR, "   ")]).unwrap_err(), ConfigError::Missing(PUBLIC_URL_VAR));
    assert_eq!(with(&[(LISTEN_VAR, "")]).unwrap().listen_address, "127.0.0.1:8080".parse().unwrap());
}

#[test]
fn debug_output_hides_the_database_password() {
    let printed = format!("{:?}", with(&[]).unwrap());
    assert!(!printed.contains("secret"), "{printed}");
    assert!(printed.contains("<redacted>"));
}
