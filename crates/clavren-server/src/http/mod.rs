/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/02 14:53:29.794899
+ Revised: 	2026/12/29 00:30:06.324368
*/

//! The HTTP side: the router, its shared state and the layers every request goes through.

pub mod client_ip;
pub mod error;
pub mod expand;
pub mod extract;
pub mod fields;
pub mod health;
pub mod pagination;
pub mod patch;
pub mod public;
pub mod rate_limit;

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderName, HeaderValue, Request, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use sqlx::PgPool;
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;
use tracing::Span;

use crate::applications::human_check::{HumanCheck, Turnstile};
use crate::clock::Clock;
use crate::config::{
    AdminAuthSettings, ApplicationSettings, Config, LicensingSettings, PaymentSettings, ProxySettings, UpdateSettings,
};
use crate::crypto::key_ring::KeyRing;
use crate::devices;
use crate::payments::Payments;
use crate::{
    activations, admin_auth, admin_preferences, api_tokens, applications, audit, backups, customers, dashboard,
    licences, overview, payments, products, purchases, trials, updates,
};
use error::ApiError;
use rate_limit::{FailureLimiter, PublicLimits};

/// A request that takes longer is answered with 408, so shutdown never waits on it for long.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const REQUEST_ID_HEADER: &str = "x-request-id";

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub keys: Arc<KeyRing>,
    pub clock: Arc<dyn Clock>,
    pub settings: Arc<Settings>,
    /// Failed admin logins, per client address and per username.
    pub login_failures: Arc<FailureLimiter>,
    pub public_limits: Arc<PublicLimits>,
    /// The web application form's human check, when the server has Turnstile keys.
    pub human_check: Option<Arc<dyn HumanCheck>>,
    /// The payment providers that sell keys online; none until one is configured.
    pub payments: Arc<Payments>,
}

/// The parts of the configuration request handlers need.
#[derive(Debug, Clone)]
pub struct Settings {
    pub public_url: String,
    pub proxies: ProxySettings,
    pub admin: AdminAuthSettings,
    pub licensing: LicensingSettings,
    pub updates: UpdateSettings,
    pub applications: ApplicationSettings,
    pub payments: PaymentSettings,
    /// [`REQUEST_TIMEOUT`], except in tests: a busy computer must not make them fail.
    pub request_timeout: Duration,
}

impl AppState {
    pub fn new(pool: PgPool, keys: KeyRing, clock: Arc<dyn Clock>, settings: Settings) -> Self {
        let login_failures =
            FailureLimiter::new(settings.admin.login_max_failures, settings.admin.login_failure_window);
        let human_check = settings
            .applications
            .turnstile
            .clone()
            .map(|turnstile| Arc::new(Turnstile::new(turnstile)) as Arc<dyn HumanCheck>);
        let payments = Payments::from_settings(&settings.payments);
        Self {
            pool,
            keys: Arc::new(keys),
            clock,
            settings: Arc::new(settings),
            login_failures: Arc::new(login_failures),
            public_limits: Arc::new(PublicLimits::default()),
            human_check,
            payments: Arc::new(payments),
        }
    }

    /// This state with `payments` as its payment providers.
    pub fn with_payments(self, payments: Payments) -> Self {
        Self { payments: Arc::new(payments), ..self }
    }
}

impl From<&Config> for Settings {
    fn from(config: &Config) -> Self {
        Self {
            public_url: config.public_url.clone(),
            proxies: config.proxies.clone(),
            admin: config.admin.clone(),
            licensing: config.licensing.clone(),
            updates: config.updates.clone(),
            applications: config.applications.clone(),
            payments: config.payments.clone(),
            request_timeout: REQUEST_TIMEOUT,
        }
    }
}

pub fn router(state: AppState) -> Router {
    let request_id = HeaderName::from_static(REQUEST_ID_HEADER);
    let limit = state.settings.request_timeout;
    Router::new()
        .merge(health::routes())
        .nest("/api/admin", admin_routes())
        .nest("/api/v1", public_routes())
        .fallback(dashboard::serve)
        .with_state(state)
        .layer(middleware::from_fn(move |request, next| time_limited(limit, request, next)))
        .layer(PropagateRequestIdLayer::new(request_id.clone()))
        .layer(TraceLayer::new_for_http().make_span_with(request_span))
        .layer(SetRequestIdLayer::new(request_id, MakeRequestUuid))
}

/// Answers 408 in the API's error shape when the rest of the stack takes longer than `limit`.
async fn time_limited(limit: Duration, request: Request<Body>, next: Next) -> Response {
    let path = request.uri().path().to_string();
    match tokio::time::timeout(limit, next.run(request)).await {
        Ok(response) => response,
        Err(_) => {
            tracing::warn!(%path, "request timed out");
            ApiError::timed_out().into_response()
        }
    }
}

/// A known address asked with a method it doesn't take: 405 in the API's error shape, not axum's
/// empty answer.
async fn method_not_allowed() -> ApiError {
    ApiError::method_not_allowed()
}

/// Everything under `/api/v1`: what applications and the public pages use. Only the logos may be
/// cached.
fn public_routes() -> Router<AppState> {
    activations::public_routes::routes()
        .merge(applications::public_routes())
        .merge(purchases::public_routes())
        .merge(payments::stripe::routes())
        .merge(trials::routes())
        .method_not_allowed_fallback(method_not_allowed)
        .layer(no_store())
        .merge(products::logo::public_routes().method_not_allowed_fallback(method_not_allowed))
}

/// Everything under `/api/admin`. No response may be cached anywhere: they hold CSRF tokens,
/// recovery codes, licence keys and customers' personal data.
fn admin_routes() -> Router<AppState> {
    admin_auth::routes()
        .merge(devices::routes())
        .merge(api_tokens::routes())
        .merge(products::routes())
        .merge(customers::routes())
        .merge(licences::routes())
        .merge(activations::routes())
        .merge(applications::routes())
        .merge(purchases::routes())
        .merge(audit::routes())
        .merge(backups::routes())
        .merge(overview::routes())
        .merge(admin_preferences::routes())
        .merge(updates::routes())
        .method_not_allowed_fallback(method_not_allowed)
        .layer(no_store())
}

/// Nothing may be cached: answers hold tokens, keys, CSRF tokens and personal data.
fn no_store() -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::overriding(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))
}

/// Every line a request logs carries its ID. Only the path is recorded, never the query string:
/// an admin search can put a licence key or a customer's email in it.
fn request_span(request: &Request<Body>) -> Span {
    let request_id = request.headers().get(REQUEST_ID_HEADER).and_then(|value| value.to_str().ok()).unwrap_or("-");
    tracing::info_span!("request", method = %request.method(), path = %request.uri().path(), request_id)
}

#[cfg(test)]
mod tests;
