/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.530149
+ Revised: 	2026/12/29 12:42:59.509129
*/

//! A real Clavren server on a port of its own, with Ana in every place a person can be, and API
//! tokens for it.

use std::process::Command;

use clavren::config::{
    AdminAuthSettings, ApplicationSettings, Config, LicensingSettings, PaymentSettings, ProxySettings, UpdateSettings,
};
use clavren::startup::Server;
use sqlx::PgPool;
use sqlx::postgres::PgConnectOptions;
use uuid::Uuid;

use crate::program::{Serving, program};

pub struct Running {
    pub url: String,
    pub pool: PgPool,
    pub folder: tempfile::TempDir,
}

impl Running {
    /// Serves until the test ends.
    pub async fn start(pool: PgPool) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let options: PgConnectOptions = (*pool.connect_options()).clone();
        let config = Config {
            database: options,
            listen_address: "127.0.0.1:0".parse().unwrap(),
            data_dir: folder.path().join("server"),
            public_url: "http://localhost".into(),
            proxies: ProxySettings::default(),
            admin: AdminAuthSettings { secure_cookies: false, ..AdminAuthSettings::default() },
            licensing: LicensingSettings::default(),
            updates: UpdateSettings { dir: folder.path().join("updates"), ..UpdateSettings::default() },
            applications: ApplicationSettings::default(),
            payments: PaymentSettings::default(),
        };
        std::fs::create_dir_all(&config.data_dir).unwrap();
        let server = Server::prepare(&config).await.unwrap();
        let url = format!("http://{}", server.local_address().unwrap());
        tokio::spawn(server.serve(std::future::pending()));
        Self { url, pool, folder }
    }

    /// An API token, put in the database as the dashboard's would be.
    pub async fn token(&self, reads_personal_data: bool) -> String {
        self.token_that(reads_personal_data, false).await
    }

    async fn token_that(&self, reads_personal_data: bool, makes_changes: bool) -> String {
        let kind = if makes_changes { "change" } else { "read" };
        let token = format!("clavren_{kind}_{}", Uuid::new_v4().simple());
        let admin: Uuid = sqlx::query_scalar(
            "INSERT INTO admin_users (username, password_hash, totp_secret_ciphertext, totp_secret_nonce)
             VALUES ('admin', 'x', $1, $2) RETURNING id",
        )
        .bind([1u8; 32].as_slice())
        .bind([1u8; 24].as_slice())
        .fetch_one(&self.pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO admin_api_tokens (id, admin_user_id, name, token_hash, reads_personal_data, makes_changes, created_at)
             VALUES ($1, $2, 'Claude', $3, $4, $5, now())",
        )
        .bind(Uuid::now_v7())
        .bind(admin)
        .bind(clavren::admin_auth::sessions::token_hash(&token).as_slice())
        .bind(reads_personal_data)
        .bind(makes_changes)
        .execute(&self.pool)
        .await
        .unwrap();
        token
    }

    /// The program, connected with `token` through the environment.
    pub fn program(&self, token: &str) -> Command {
        let mut command = program(&self.folder.path().join("mcp"));
        command.env("CLAVREN_MCP_SERVER", &self.url).env("CLAVREN_MCP_TOKEN", token);
        // a proxy that isn't there: a server on this computer is asked directly
        command.env("ALL_PROXY", "http://127.0.0.1:9").env("HTTP_PROXY", "http://127.0.0.1:9");
        command
    }

    /// Serving with a token that may make changes; keys go to files under [`Self::keys_folder`].
    pub async fn serving_changes(&self) -> Serving {
        let mut command = self.program(&self.token_that(true, true).await);
        command.env("CLAVREN_MCP_KEYS_DIR", self.keys_folder());
        Serving::start(command)
    }

    pub fn keys_folder(&self) -> std::path::PathBuf {
        self.folder.path().join("keys")
    }

    pub async fn serving(&self, reads_personal_data: bool) -> Serving {
        Serving::start(self.program(&self.token(reads_personal_data).await))
    }

    /// Two products; for the first, a licence of Ana's in use on her computer, bought online, and an
    /// application of hers. Returns the licence's and the application's IDs.
    pub async fn with_ana(&self) -> (Uuid, Uuid) {
        let [product, customer, licence, application, purchase] = std::array::from_fn(|_| Uuid::now_v7());
        for statement in [
            "INSERT INTO products (id, code, name, price_amount, price_currency) VALUES ($1, 'my-app', 'My App', 1999, 'EUR')",
            "INSERT INTO products (id, code, name) VALUES (gen_random_uuid(), 'other-app', 'Other App')",
            "INSERT INTO customers (id, name, email, notes) VALUES ($2, 'Ana López', 'ana@example.com', 'Ana pays late')",
            "INSERT INTO purchases (id, product_id, customer_id, quantity, unit_amount, currency, method, provider, secret_hash, payment_ref, created_at, paid_at)
             VALUES ($5, $1, $2, 1, 1999, 'EUR', 'card', 'fake', decode(repeat('01', 32), 'hex'), 'pi_1', now(), now())",
            "INSERT INTO licenses (id, product_id, customer_id, key_lookup, internal_notes, price_amount, price_currency, purchase_id)
             VALUES ($3, $1, $2, decode(repeat('02', 32), 'hex'), 'Ana has two PCs', 1999, 'EUR', $5)",
            "INSERT INTO activations (license_id, device_public_key, device_name, platform, app_version)
             VALUES ($3, decode(repeat('03', 32), 'hex'), 'ANA-LAPTOP', 'windows-x86_64', '1.2.0')",
            "INSERT INTO license_applications (id, product_id, name, email, message, source, secret_hash, created_at)
             VALUES ($4, $1, 'Ana López', 'ana@example.com', 'Hello, it is Ana', 'web', decode(repeat('04', 32), 'hex'), now())",
        ] {
            // every statement gets the same five IDs, so this one names and types them all
            let typed = format!("WITH ids AS (SELECT $1::uuid, $2::uuid, $3::uuid, $4::uuid, $5::uuid) {statement}");
            sqlx::query(sqlx::AssertSqlSafe(typed))
                .bind(product)
                .bind(customer)
                .bind(licence)
                .bind(application)
                .bind(purchase)
                .execute(&self.pool)
                .await
                .unwrap_or_else(|error| panic!("{statement}: {error}"));
        }
        (licence, application)
    }
}
