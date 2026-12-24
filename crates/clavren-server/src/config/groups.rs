// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:49.277765
//+ Revised: 	2026/11/22 00:10:49.277765
// -----------------------------------------------------------------------------

//! The configuration read one setting group at a time, through the lookup [`super::Config`] reads
//! the environment with: each group returns its part of the configuration.

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::parse;
use super::settings::*;
use super::vars::*;
use super::{ConfigError, UPDATES_FOLDER};
use crate::products::{MAX_OFFLINE_DAYS, MIN_OFFLINE_DAYS};

/// Reads one variable: its value, or `None` when it is unset or blank.
pub(super) type Read<'a> = dyn Fn(&'static str) -> Option<String> + 'a;

/// The address the server listens on.
pub(super) fn listening(read: &Read) -> Result<std::net::SocketAddr, ConfigError> {
    parse::socket_address(LISTEN_VAR, read(LISTEN_VAR).as_deref().unwrap_or(DEFAULT_LISTEN))
}

/// The update folder under the data directory, whether checks run, and the two scripts' paths.
pub(super) fn updates(read: &Read, data_dir: &Path) -> Result<UpdateSettings, ConfigError> {
    Ok(UpdateSettings {
        dir: data_dir.join(UPDATES_FOLDER),
        checking: parse::update_source(UPDATE_SOURCE_VAR, read(UPDATE_SOURCE_VAR).as_deref())?,
        installer: PathBuf::from(read(UPDATE_SCRIPT_VAR).unwrap_or_else(|| DEFAULT_UPDATE_SCRIPT.into())),
        status: PathBuf::from(read(UPDATE_STATUS_VAR).unwrap_or_else(|| DEFAULT_UPDATE_STATUS.into())),
    })
}

/// The proxies whose reports of the client's address are believed, and the header they report in.
pub(super) fn proxies(read: &Read) -> Result<ProxySettings, ConfigError> {
    Ok(ProxySettings {
        trusted: parse::ip_list(
            TRUSTED_PROXIES_VAR,
            read(TRUSTED_PROXIES_VAR).as_deref().unwrap_or(DEFAULT_TRUSTED_PROXIES),
        )?,
        client_ip_header: parse::header_name(
            CLIENT_IP_HEADER_VAR,
            read(CLIENT_IP_HEADER_VAR).as_deref().unwrap_or(DEFAULT_CLIENT_IP_HEADER),
        )?,
    })
}

/// The admin sign-in: how long a session lasts when idle and at most, the sign-in limits, and
/// whether cookies are only sent over https.
pub(super) fn admin_auth(read: &Read, public_url: &str) -> Result<AdminAuthSettings, ConfigError> {
    let (session_idle, session_lifetime) = sessions(read)?;
    let (login_max_failures, login_failure_window) = sign_in_limits(read)?;
    Ok(AdminAuthSettings {
        session_idle,
        session_lifetime,
        login_max_failures,
        login_failure_window,
        secure_cookies: public_url.starts_with("https://"),
    })
}

/// How long a session lasts when idle, and at most.
fn sessions(read: &Read) -> Result<(Duration, Duration), ConfigError> {
    let idle = hours(parse::span(
        SESSION_IDLE_HOURS_VAR,
        read(SESSION_IDLE_HOURS_VAR),
        DEFAULT_SESSION_IDLE_HOURS,
        TEN_YEARS_IN_DAYS * 24,
    )?);
    let lifetime = days(parse::span(
        SESSION_MAX_DAYS_VAR,
        read(SESSION_MAX_DAYS_VAR),
        DEFAULT_SESSION_MAX_DAYS,
        TEN_YEARS_IN_DAYS,
    )?);
    Ok((idle, lifetime))
}

/// How many failed sign-ins the window allows, and the window they are counted in.
fn sign_in_limits(read: &Read) -> Result<(u32, Duration), ConfigError> {
    let max_failures =
        parse::positive(LOGIN_MAX_FAILURES_VAR, read(LOGIN_MAX_FAILURES_VAR), DEFAULT_LOGIN_MAX_FAILURES)?;
    let window = minutes(parse::span(
        LOGIN_WINDOW_MINUTES_VAR,
        read(LOGIN_WINDOW_MINUTES_VAR),
        DEFAULT_LOGIN_WINDOW_MINUTES,
        TEN_YEARS_IN_DAYS * 24 * 60,
    )?);
    Ok((max_failures, window))
}

/// The token lifetime, the signing key version and the default currency of the licences.
pub(super) fn licensing(read: &Read) -> Result<LicensingSettings, ConfigError> {
    Ok(LicensingSettings {
        // the range a product's offline_days takes, so a new product never starts outside it
        token_lifetime: days(parse::span_from(
            TOKEN_DAYS_VAR,
            read(TOKEN_DAYS_VAR),
            DEFAULT_TOKEN_DAYS,
            MIN_OFFLINE_DAYS.unsigned_abs().into(),
            MAX_OFFLINE_DAYS.unsigned_abs().into(),
        )?),
        signing_key_version: parse::positive(
            SIGNING_KEY_VERSION_VAR,
            read(SIGNING_KEY_VERSION_VAR),
            DEFAULT_SIGNING_KEY_VERSION,
        )?,
        default_currency: parse::currency(CURRENCY_VAR, read(CURRENCY_VAR))?,
    })
}

/// The web form's human check (Turnstile): both keys or neither, and the address that verifies.
pub(super) fn applications(read: &Read) -> Result<ApplicationSettings, ConfigError> {
    Ok(ApplicationSettings {
        turnstile: parse::turnstile(
            (TURNSTILE_SITE_KEY_VAR, read(TURNSTILE_SITE_KEY_VAR)),
            (TURNSTILE_SECRET_VAR, read(TURNSTILE_SECRET_VAR)),
            (TURNSTILE_VERIFY_URL_VAR, read(TURNSTILE_VERIFY_URL_VAR)),
        )?,
    })
}
