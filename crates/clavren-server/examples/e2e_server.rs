/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/03 04:54:12.529843
+ Revised: 	2026/12/28 15:17:11.868331
*/

//! The server the dashboard's end-to-end tests drive (`web/admin/e2e`): a fresh
//! database in the local test cluster, a fresh data directory, and one admin created through the
//! real `create-admin` command (two with `--other-admin`, for the tests where another admin signs
//! in). Prints one JSON line with the address, the admin's TOTP secret and recovery codes (and the
//! other admin's recovery codes), then serves until stdin closes or Ctrl+C. With `--fake-payments`
//! it sells keys through a stand-in payment provider that reports every purchase paid at once (by
//! E2E Buyer, `buyer@example.com`) and whose checkout page is the purchase's own return page, so
//! the flows buy without any network. With `--device-invite` the line also carries an invite to pair
//! a device as the admin (`invite`: its code, address and the QR code's text), and each line
//! `invite` written to stdin prints another one, as a JSON line of its own: an invite works once.
//! This server is an example, so nothing of it is in the release.
//!
//! The server's clock stands still at [`FROZEN_AT`], so every date on screen is the same in every
//! run and the screenshots never change. The admin is created an hour earlier, also on a frozen
//! clock, so the authenticator codes for the server's time and the steps either side of it all
//! still work once.
//!
//! `cargo run --example e2e_server -- <port> <data dir> <database> [--other-admin] [--fake-payments] [--device-invite]`;
//! `DATABASE_URL` names the test cluster. The database (lowercase letters, digits and `_`) is dropped and made again.

use std::io::{self, BufRead};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::TimeDelta;
use chrono::{DateTime, Utc};
use clavren::admin_auth::totp;
use clavren::admin_cli::terminal::Terminal;
use clavren::admin_cli::{self, CliContext, Command};
use clavren::clock::ManualClock;
use clavren::config::Config;
use clavren::customers::Buyer;
use clavren::devices::invites;
use clavren::http::{AppState, Settings};
use clavren::payments::{Checkout, CheckoutPage, Opening, PaymentProvider, Payments};
use clavren::purchases::{self, Paid};
use clavren::startup::{self, Server};
use sqlx::{AssertSqlSafe, Connection, PgConnection, PgPool};

const USERNAME: &str = "e2e";
/// A second admin, for the tests where another admin signs in in another tab.
const OTHER_USERNAME: &str = "e2e-other";
const PASSWORD: &str = "e2e password, long enough";
const SECRET_MARKER: &str = "enter this key by hand: ";
/// On a 30-second TOTP step boundary.
const FROZEN_AT: &str = "2027-03-01T09:30:00Z";

/// Answers `create-admin` like a person with an authenticator app would.
struct Enrolment {
    username: &'static str,
    output: String,
    at: DateTime<Utc>,
}

impl Terminal for Enrolment {
    fn say(&mut self, text: &str) {
        self.output.push_str(text);
        self.output.push('\n');
    }

    fn ask(&mut self, _prompt: &str) -> io::Result<String> {
        let secret = self.secret().ok_or_else(|| io::Error::other("create-admin printed no secret"))?;
        let bytes = totp::secret_from_text(&secret).ok_or_else(|| io::Error::other("unreadable secret"))?;
        totp::code_at(&bytes, self.username, self.at).map_err(io::Error::other)
    }

    fn ask_secret(&mut self, _prompt: &str) -> io::Result<String> {
        Ok(PASSWORD.to_string())
    }
}

impl Enrolment {
    /// Creates `username` through the real `create-admin` command.
    async fn create(
        context: &CliContext,
        username: &'static str,
        at: DateTime<Utc>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mut enrolment = Self { username, output: String::new(), at };
        admin_cli::run(&Command::CreateAdmin { username: username.into() }, context, &mut enrolment).await?;
        Ok(enrolment)
    }

    fn secret(&self) -> Option<String> {
        let start = self.output.rfind(SECRET_MARKER)? + SECRET_MARKER.len();
        self.output[start..].lines().next().map(str::to_string)
    }

    fn recovery_codes(&self) -> Vec<&str> {
        self.output.lines().map(str::trim).filter(|line| line.len() == 31 && line.matches('-').count() == 5).collect()
    }
}

/// Takes card payments without taking any: each purchase is reported paid as its checkout opens,
/// and the checkout page is the purchase's return page.
struct FakePayments {
    /// The server's state as the provider's reports reach it (its own pool, the same database).
    state: AppState,
}

impl PaymentProvider for FakePayments {
    fn name(&self) -> &'static str {
        "stand_in"
    }

    fn method(&self) -> &'static str {
        "card"
    }

    fn open<'a>(&'a self, checkout: &'a Checkout) -> Opening<'a> {
        let page = CheckoutPage {
            url: checkout.return_url.clone(),
            reference: format!("fake_{}", checkout.purchase.simple()),
        };
        let paid = Paid {
            purchase: checkout.purchase,
            provider: self.name(),
            payment_ref: format!("pay_{}", checkout.purchase.simple()),
            buyer: Buyer { name: "E2E Buyer".into(), email: "buyer@example.com".into() },
            paid_at: self.state.clock.now(),
        };
        Box::pin(async move {
            purchases::fulfil(&self.state, paid).await.map_err(|error| format!("{error:?}"))?;
            Ok(page)
        })
    }
}

/// The command line: the port, the data directory, the database to make, whether a second admin
/// is wanted too, whether keys sell through [`FakePayments`], and whether to invite a device.
struct Args {
    port: u16,
    data_dir: PathBuf,
    database: String,
    other_admin: bool,
    fake_payments: bool,
    device_invite: bool,
}

impl Args {
    fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, Box<dyn std::error::Error>> {
        const USAGE: &str =
            "usage: e2e_server <port> <data dir> <database> [--other-admin] [--fake-payments] [--device-invite]";
        let port: u16 = args.next().ok_or(USAGE)?.parse()?;
        let data_dir = PathBuf::from(args.next().ok_or(USAGE)?);
        let database = args.next().ok_or(USAGE)?;
        let (mut other_admin, mut fake_payments, mut device_invite) = (false, false, false);
        for flag in args {
            match flag.as_str() {
                "--other-admin" => other_admin = true,
                "--fake-payments" => fake_payments = true,
                "--device-invite" => device_invite = true,
                _ => return Err(USAGE.into()),
            }
        }
        if database.is_empty()
            || !database.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        {
            return Err(USAGE.into());
        }
        Ok(Self { port, data_dir, database, other_admin, fake_payments, device_invite })
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // to standard error: standard output carries the ready line the test runner reads
    clavren::logging::init_to_stderr(&clavren::logging::filter_from_env())?;
    let args = Args::parse(std::env::args().skip(1))?;
    let cluster = std::env::var("DATABASE_URL")?;
    let (server_url, _) = cluster.rsplit_once('/').ok_or("DATABASE_URL has no database name")?;
    recreate_database(&cluster, &args.database, &args.data_dir).await?;

    let address = format!("127.0.0.1:{}", args.port);
    let config = config_for(&address, &args.data_dir, server_url, &args.database)?;
    let (pool, keys) = startup::open(&config).await?;
    let frozen_at: DateTime<Utc> = FROZEN_AT.parse()?;
    let enrolled_at = frozen_at - TimeDelta::hours(1);
    let clock = Arc::new(ManualClock::new(enrolled_at));
    let context = CliContext { pool: pool.clone(), keys, clock, signing_key_version: 1 };
    let enrolment = Enrolment::create(&context, USERNAME, enrolled_at).await?;
    let other = match args.other_admin {
        true => Some(Enrolment::create(&context, OTHER_USERNAME, enrolled_at).await?),
        false => None,
    };
    pool.close().await;

    let mut server = Server::prepare_with_clock(&config, Arc::new(ManualClock::new(frozen_at))).await?;
    if args.fake_payments {
        let (pool, keys) = startup::open(&config).await?;
        let state = AppState::new(pool, keys, Arc::new(ManualClock::new(frozen_at)), Settings::from(&config));
        server = server.with_payments(Payments::new(vec![Arc::new(FakePayments { state })]));
    }
    let inviter = Inviter { pool: startup::open(&config).await?.0, server: config.public_url.clone(), at: frozen_at };
    let mut ready = ready_line(&address, &enrolment, other.as_ref());
    if args.device_invite {
        ready["invite"] = inviter.invite().await?;
    }
    println!("{ready}");
    server.serve(stdin_closed(inviter)).await?;
    Ok(())
}

/// Drops the database if it exists, makes it again, and removes the data directory: every run
/// starts from nothing.
async fn recreate_database(cluster: &str, database: &str, data_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut admin_connection = PgConnection::connect(cluster).await?;
    // The name was checked by `Args::parse`: lowercase letters, digits and underscores only.
    sqlx::query(AssertSqlSafe(format!("DROP DATABASE IF EXISTS {database} WITH (FORCE)")))
        .execute(&mut admin_connection)
        .await?;
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {database}"))).execute(&mut admin_connection).await?;
    if data_dir.exists() {
        std::fs::remove_dir_all(data_dir)?;
    }
    Ok(())
}

/// The configuration of the run: its own database and data directory, listening on `address`.
fn config_for(
    address: &str,
    data_dir: &Path,
    server_url: &str,
    database: &str,
) -> Result<Config, Box<dyn std::error::Error>> {
    let settings = [
        ("CLAVREN_DATABASE_URL", format!("{server_url}/{database}")),
        ("CLAVREN_PUBLIC_URL", format!("http://{address}")),
        ("CLAVREN_LISTEN", address.to_string()),
        ("CLAVREN_DATA_DIR", data_dir.display().to_string()),
        // Every E2E sign-in comes from one address; the limit has its own integration tests.
        ("CLAVREN_LOGIN_MAX_FAILURES", "1000".to_string()),
        // Inside the data dir, so the specs can stand in for the update scripts: write the
        // updater to make the Update button appear, and the status the root updater would write.
        ("CLAVREN_UPDATE_SCRIPT", data_dir.join("clavren-update.sh").display().to_string()),
        ("CLAVREN_UPDATE_STATUS", data_dir.join("clavren-update").join("status.json").display().to_string()),
    ];
    Ok(Config::from_lookup(|name| settings.iter().find(|(key, _)| *key == name).map(|(_, value)| value.clone()))?)
}

/// The one line the test runner reads first: the address, the admins' sign-in details and their
/// recovery codes.
fn ready_line(address: &str, enrolment: &Enrolment, other: Option<&Enrolment>) -> serde_json::Value {
    serde_json::json!({
        "url": format!("http://{address}"),
        "username": USERNAME,
        "password": PASSWORD,
        "secret": enrolment.secret(),
        "recovery_codes": enrolment.recovery_codes(),
        "frozen_at": FROZEN_AT,
        "other": other.map(|other| serde_json::json!({
            "username": OTHER_USERNAME,
            "password": PASSWORD,
            "recovery_codes": other.recovery_codes(),
        })),
    })
}

/// Makes invites for [`USERNAME`] straight in the database, as the dashboard does once it has the
/// password and a code.
struct Inviter {
    pool: PgPool,
    /// The public address the QR code names.
    server: String,
    at: DateTime<Utc>,
}

impl Inviter {
    async fn invite(&self) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        let admin = sqlx::query_scalar("SELECT id FROM admin_users WHERE username = $1")
            .bind(USERNAME)
            .fetch_one(&self.pool)
            .await?;
        let invite = invites::issue(&self.pool, admin, self.at).await.map_err(|error| error.message().to_string())?;
        let qr_text = invite.qr_text(&self.server)?;
        Ok(serde_json::json!({ "code": invite.code, "address": self.server, "qr_text": qr_text }))
    }
}

// Completes when the test runner closes stdin (or exits), or on Ctrl+C; until then each line
// `invite` prints an invite. Stdin is read on a thread of its own, not one of the runtime's: the
// runtime waits for its blocking tasks when it shuts down, so after Ctrl+C the process would stay
// until stdin closed.
async fn stdin_closed(inviter: Inviter) {
    let (tell, mut lines) = tokio::sync::mpsc::unbounded_channel();
    std::thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            // nobody listens after Ctrl+C
            let _ = tell.send(line);
        }
    });
    let answer_lines = async {
        while let Some(line) = lines.recv().await {
            if line.trim() != "invite" {
                continue;
            }
            match inviter.invite().await {
                Ok(invite) => println!("{}", serde_json::json!({ "invite": invite })),
                Err(error) => eprintln!("no invite: {error}"),
            }
        }
    };
    tokio::select! {
        () = answer_lines => {}
        () = startup::shutdown_signal() => {}
    }
}
