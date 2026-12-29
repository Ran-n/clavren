<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/02 14:18:55.213599
+ Revised: 	2026/12/29 14:27:01.522701
-->

# Development

[README](../README.md) · [Spec](spec.md) · [API](api.md) · [Client integration](client-integration.md) · [Deployment](deployment.md) · [Connecting Claude](mcp.md) · [Backup and recovery](backup-and-recovery.md) · **Development** · [Design decisions](design-decisions.md)

How to build, check and work on Clavren. What it must do is in [spec.md](spec.md); why it is
built this way is in [design-decisions.md](design-decisions.md).

---

## Prerequisites

- [Rust](https://rustup.rs/): `rustup` installs the exact toolchain pinned in
  `rust-toolchain.toml` (1.99.0, with clippy, rustfmt and the Raspberry Pi target) on first use.
- [Node.js](https://nodejs.org/) 22 or newer, for the admin dashboard.
- [PostgreSQL](https://www.postgresql.org/) 17, for running the server and the integration tests.

The same repository is on two forges; clone from either, over HTTPS (no account needed) or
SSH (with your key added to that forge):

```sh
git clone https://github.com/Ran-n/clavren.git    # or git@github.com:Ran-n/clavren.git
git clone https://gitlab.com/Ran-n/clavren.git    # or git@gitlab.com:Ran-n/clavren.git
```

## Layout

| Path | What it holds |
|------|---------------|
| `crates/clavren-protocol/` | Everything server and clients must agree on: wire types, error codes, key format, challenge message, token claims |
| `crates/clavren-server/` | The service: public API, admin API, dashboard serving, background tasks, and the `clavren-admin` CLI |
| `crates/clavren-client/` | The library Breren applications use to activate, check and renew a licence |
| `crates/clavren-mcp/` | The MCP server that lets Claude use a Clavren server ([mcp.md](mcp.md)); installed with `cargo install`, not part of the release bundle |
| `crates/clavren-sign/` | Signs release files in minisign's format and checks them against the release keys |
| `xtask/` | Repository tasks, run as `cargo xtask <task>`: `dev` (`cargo dev`) sets up and runs everything locally; `release` builds the release bundle; `check-links` and `check-changelog` check the Markdown |
| `web/admin/` | The admin dashboard (React, TypeScript, Vite) and the public pages (`src/apply/`), both embedded in the server binary. Their HTML entry pages are in `pages/` (`index.html`, `apply.html`), apart from the project's own files, and build to the top of `dist/`. `npm run dev` serves them where the server does: the dashboard at `/admin`, the public pages at `/`, `/apply` and `/buy` |
| `docs/` | Specification, design decisions and the guides |

Inside each crate, folders are named after the domain (`licences/`, `products/`,
`activations/`…). Dependencies point one way: HTTP → service → repository.

## Build and check

```sh
cargo build
cargo clippy --all-targets -- -D warnings
cargo fmt --check
.\scripts\local-db.ps1   # once per session: the local database (below)
cargo test
.\scripts\coverage.ps1   # the full suite under coverage, with the line gate
```

The gate is 97% of lines (`$MinLines`). Branch coverage would be reported beside it, but
`cargo llvm-cov --branch` is unstable and needs a nightly compiler, while the repository pins
stable 1.99: the script says "branch coverage needs a nightly toolchain" and gates on lines only.
On a nightly toolchain it measures branches too; the first figure, rounded down, becomes
`$MinBranches`.

The maintainer's PC runs `scripts/ci.sh` before every push to `main`. GitHub runs it for pull requests
(`.github/workflows/checks.yml`), not on every push; start it by hand for a change only
Linux can check: `gh workflow run checks.yml --ref <branch>`. GitLab runs nothing. GitHub runs
`scripts/ci-setup.sh` (Node.js 22, the PostgreSQL 17 client and cargo-audit on Debian or Ubuntu) and then
`scripts/ci.sh`: the dashboard's `npm ci`, type check and build, then `cargo fmt --check`, the
Markdown checks, `cargo audit`, clippy and `cargo test --workspace` against a PostgreSQL 17 service. The end-to-end tests and the coverage
gate stay local: run them before a release.

**Before pushing**, run the same checks locally with `bash scripts/ci.sh`. It needs
`DATABASE_URL` pointing at a PostgreSQL 17 server where that user may create databases (the
tests create and drop their own). Git Bash on Windows runs it too, with PostgreSQL 17 installed
from postgresql.org: the script puts `C:\Program Files\PostgreSQL\17\bin` first on `PATH` and
stops when `pg_dump` is not version 17. `scripts/ci-setup.sh` is only for the Debian/Ubuntu CI
runners and is not needed locally. On Windows the update script tests (`tests/update_scripts/`)
pass without running (with `CI` set they fail instead); GitHub runs them for pull requests and releases. It also needs
`cargo install cargo-audit --locked`. Use a scratch database server or
role for this, not the one that holds data you keep.

## Tests

Development and tests use a **local, disposable PostgreSQL cluster** in `target/local-postgres`,
on `127.0.0.1:55432` with passwordless local access. `scripts/local-db.ps1` creates and starts it
(`-Stop` stops it, `-Reset` deletes it with all development data); it never touches another
PostgreSQL server. `.cargo/config.toml` points `DATABASE_URL` at it, and every database test
creates and drops its own database there (`#[sqlx::test]`), so tests never see each other's data
or the development database. An explicit `DATABASE_URL` in the environment wins.

Two settings keep the tests from failing on a busy computer. The server hashes only two passwords
at once, so tests that sign in side by side wait for each other: development and test builds
therefore optimise `argon2` and `blake2` (`Cargo.toml`). And the tests give a request ten minutes
(`request_timeout` in `test_settings`), where the server gives it 30 seconds.

A name ending in `/` is a folder: `main.rs` holds what its tests share, and each group of tests
has a file of its own beside it. It is still one test binary, named after the folder
(`cargo test --test licences`).

| File | What it covers |
|------|----------------|
| `src/**` (`#[cfg(test)]`) | Unit and property tests next to the code: configuration, master key file, key derivation (with golden values cross-checked with `b3sum`), encryption, passwords, TOTP, recovery codes, cookies, CSRF tokens, client addresses, the rate limiter, error shapes |
| `tests/migrations/` | Migrations apply, undo and apply again; re-running keeps data; undoing single migrations keeps what was there; and `stepping.rs` walks every migration in `migrations/` up and back down one at a time with a row in every table, failing when one loses or changes data it doesn't list in `EXPECTED_LOSSES` (a migration added later is walked without touching the test) |
| `tests/schema/` | The rules the database enforces itself, and the pinned column list of every table |
| `tests/startup.rs` | Startup against a real database: master key created or reused or refused, errors, clean shutdown, no secrets in logs |
| `tests/health.rs` | The health endpoints, request IDs, and what request logs contain |
| `tests/entry_point.rs` | The `clavren` and `clavren-admin` binaries: exit codes and messages, and working for real |
| `tests/admin_cli/` | `clavren-admin` commands through a scripted terminal that answers with real authenticator codes |
| `tests/admin_login/` | Sign-in: one answer for every failure, one-time codes, recovery codes, rate limits, addresses behind the tunnel, no secrets in logs or the audit log |
| `tests/admin_session.rs` | Session expiry, sign-out, signing out other sessions, CSRF checks, disabled admins |
| `tests/admin_account/` | Changing password, recovery codes and authenticator app |
| `tests/devices/` | Paired devices: invites and pairing (used, expired and replaced codes, every wrong kind of key), signing in with both kinds of key, every refusal, limits, session lifetimes, what ends with a device, managing them, and the alerts with their token. The keys in `tests/device_keys/` were made for these tests |
| `tests/api_tokens/` | API tokens: making them (shown once, only the hash kept), revoking, what ends them, the exact endpoints each kind opens among every route in `src/`, no personal data without the permission, and changes audited with the token's name |
| `tests/maintenance.rs` | The hourly clean-up and its shutdown |
| `tests/products/` | Products: create (codes made from names), list, edit, delete with their licences; the code lock; audit; session and CSRF |
| `tests/customers.rs` | Customers: create, search, order, edit, delete without leaving personal data |
| `tests/licences/` | Issuing (keys only as hash and ciphertext), customers typed in place, the message, search by key, name or ID, filters and exclusions, orders, `expand` |
| `tests/licence_lifecycle/` | Edit every field but the product (customer, expiry, notes, reason), revoke, reset, delete, bulk all-or-nothing, reveal, message, CSV export and its formula guard |
| `tests/activation/` | Activating a key: one computer per licence, the same computer again, refusals, rate limits, two computers racing for one key (and for one test key, all getting in) |
| `tests/test_licences/` | Test licences: one with every new product, issued, listed and exported as such, on several computers, the `test` token claim, ending one computer or all, revoking, left out of the Overview |
| `tests/checks/` | Challenges and checks: signed tokens, the device signature, replayed and expired challenges, reset, revoked and deleted licences and products, per-activation limits |
| `tests/applications/` | Licence applications from both sides: what the form offers, sending one, asking how it went with the secret, approving (which issues the licence whose key the applicant collects) and rejecting with a reason |
| `tests/trials/` | Trials: the whole trial given at once, only the first installation's count believed, changed lengths, products without one, the code lock, the rate limits, two first requests at once |
| `tests/purchases/` | Keys sold online, with a stand-in payment provider: a paid purchase issues its keys to the buyer as a customer (the same one for the same email), once however often it is reported, for a product made inactive meanwhile, and none for one deleted; ending, the audit without an admin, which products may sell, and checkouts ended after 48 hours |
| `tests/stripe/` | Stripe against a stand-in for its API: the exact request that opens a checkout, a page without Managed Payments refused, errors that leak nothing; its signed reports (paid now or days later, expired, refunded in full or in part, disputed), the ones that aren't Clavren's, and the unsigned ones |
| `tests/application_rules/` | The rules around applications: the rate limits, the web form's human check (passing, failing, unable to run), bulk decisions, the list's filters, history, what deleting a customer or a product takes with it |
| `tests/admin_console/` | Activations list and revoke, the overview and its backup warning, the audit log, backups, preferences |
| `tests/dashboard.rs` | The embedded pages: their files, the public ones and the dashboard under `/admin`, its old addresses, cache and security headers, API paths that stay JSON errors |
| `tests/updates/` | Updates: what the scripts' files say (newer only, failed checks, unreadable files), Check now, the install request and its refusals, audit and rollback, session and CSRF |
| `tests/backup_restore.rs` | A `pg_dump` archive restores into an empty database and everything still works with the same master key; the deploy scripts parse |
| `tests/golden/` | Formats that outlive a version, against checked-in files: the licences CSV byte for byte, and every kept `backup-vN.dump` restoring over the current schema with the restore script's own function and migrating to today's schema (a fresh dump must list the same objects as the newest one). After a deliberate change: `CLAVREN_UPDATE_GOLDEN=1 cargo test --test golden`, keeping the old dump as the next `backup-vN.dump` |
| `tests/update_scripts/` | The real `deploy/clavren-update-check.sh` and `clavren-update.sh` against a fake forge on 127.0.0.1, with releases signed by `clavren-sign`: signed, unsigned and tampered releases, GitHub or GitLab down, redirects, size and time limits, and the saved answers of both forges in `tests/golden/releases/`. They need bash, curl, jq, OpenSSL 3, b3sum and flock, so on Windows they say so and pass without running; with `CI` set they fail instead |
| `tests/live_turnstile.rs` | Only with `cargo test -p clavren-server --features live`: the human check against Cloudflare's real Turnstile service, with its published always-pass and always-fail test keys. Offline it says "skipped: offline". Never run by `scripts/ci.sh` or the coverage gate |
| `crates/clavren-client/tests/offline_and_online/` | The client against a fake server: offline days, refusals, clock rollback, the background checker |
| `crates/clavren-client/tests/applying/` | Applying from the application against a fake server: sending, waiting across restarts, the approved key activated by itself, a rejection with its reason, every refusal |
| `crates/clavren-client/tests/buying/` | Buying from the application against a fake server: waiting across restarts, how often it is asked about, the first key activated by itself, a purchase ended or refunded, every refusal |
| `crates/clavren-client/tests/trying/` | The trial against a fake server: counting, offline to the end, restarts, deleted data, a lost first answer, a killed program, two copies, a full disk, clock changes, applying and buying meanwhile, a licence before it, the background checker's warning and end |
| `crates/clavren-client/tests/against_server/` | The client against the real server over HTTP: activate, check, reset, a second computer, revoke, a deleted licence or product, a trial |
| `crates/clavren-mcp/tests/it/` | `clavren-mcp` as Claude runs it, over its standard input and output, against the real server: every tool, both protocol generations, every tool that changes something asking the user, no key in an answer or a log, no personal data outside the `personal_` tools, logging in and every failure |
| `xtask/tests/tasks.rs` | The `xtask` binary as `cargo xtask` runs it: only known tasks run |

Tests that check logs use `common::capture_logs`. It installs one global subscriber that sends each
line to the capture buffer of the thread that logged it. A scoped subscriber per test
(`set_default`) loses lines now and then when tests run in parallel.

The coverage gate (`scripts/coverage.ps1`) lists the lines left uncovered on purpose and why;
everything else it reports needs a test.

## Running the server locally

```powershell
cargo dev
```

`cargo dev` (the `xtask` crate, aliased in `.cargo/config.toml`) does everything in order:

1. Starts the local database with `scripts/local-db.ps1`, unless it is running already or
   `CLAVREN_DATABASE_URL` points at another database.
2. Runs `npm ci` in `web/admin` when `package-lock.json` changed, and `npm run build` when any
   dashboard source is newer than `web/admin/dist` or a source was added, removed or renamed
   since the last build (the list it was built from is kept in
   `web/admin/node_modules/.clavren-built-from`).
3. Builds the server.
4. When the database has no admin, asks for a username (your account name by default) and runs
   `clavren-admin create-admin` (below).
5. Runs the server on `http://localhost:8080` (the dashboard at `/admin`) until Ctrl+C, then stops the database if step 1
   started it.

Ctrl+C at the username prompt, or a second Ctrl+C when the server doesn't stop, ends `cargo dev`
at once (still stopping a database it started). On Windows every process it starts ends with it,
even when the window is closed.

While `cargo dev` or `cargo run` is running, Windows keeps `target/debug/clavren.exe` open, so
`cargo test` can't rebuild it ("failed to remove file … Access is denied"). Stop the server
first, or test in another build folder: `$env:CARGO_TARGET_DIR = "target/tests"; cargo test`.

`cargo run` runs only the server, for when the database, the dashboard build and an admin are
already there. Either way, `http://localhost:8080/health/ready` answers `{"status":"ok"}`.

`cargo dev` and `cargo run` use the development defaults in `.cargo/config.toml`: the
`clavren_dev` database in the local cluster, `http://localhost:8080`, and `target/dev-data` for
the master key. Cargo only applies them when a variable isn't already set, and an installed binary
never sees them.

### Configuration

The server reads its configuration from environment variables:

| Variable | Required | Default | Meaning |
|----------|----------|---------|---------|
| `CLAVREN_DATABASE_URL` | yes | | `postgres://user:password@host:port/database` |
| `CLAVREN_PUBLIC_URL` | yes | | The address apps and the dashboard use, e.g. `https://licences.example.com` (`http://` only for localhost) |
| `CLAVREN_LISTEN` | no | `127.0.0.1:8080` | Address and port to listen on |
| `CLAVREN_DATA_DIR` | no | `/var/lib/clavren` | Where `master.key` lives (created on first start) |
| `CLAVREN_LOG` | no | `info` (PostgreSQL notices from `warn`); `warn` for `clavren-admin` | Log filter, e.g. `debug` or `info,clavren=debug` |
| `CLAVREN_TRUSTED_PROXIES` | no | `127.0.0.1,::1` | Comma-separated proxy addresses whose client-address header is believed (`cloudflared`), or `none` |
| `CLAVREN_CLIENT_IP_HEADER` | no | `cf-connecting-ip` | The header that holds the client's address |
| `CLAVREN_SESSION_IDLE_HOURS` | no | `12` | An admin session ends after this long unused |
| `CLAVREN_SESSION_MAX_DAYS` | no | `7` | An admin session ends this long after sign-in, used or not |
| `CLAVREN_LOGIN_MAX_FAILURES` | no | `5` | Failed sign-ins allowed per address and per username within the window |
| `CLAVREN_LOGIN_WINDOW_MINUTES` | no | `15` | The window for counting failed sign-ins |
| `CLAVREN_TOKEN_DAYS` | no | `30` | The offline limit new products start with (2 to 3,650 days); each product's own limit is how long an application works offline after its last successful check (capped at the licence's expiry) |
| `CLAVREN_CURRENCY` | no | `EUR` | The currency the dashboard preselects for prices (three letters, ISO 4217); stored prices keep their own |
| `CLAVREN_SIGNING_KEY_VERSION` | no | `1` | Which token-signing key is in use; see `clavren-admin show-public-key` before changing it |
| `CLAVREN_TURNSTILE_SITE_KEY`, `CLAVREN_TURNSTILE_SECRET` | no | none | The application form's Cloudflare Turnstile keys, both or neither. Cloudflare's test keys (`1x00000000000000000000AA` with `1x0000000000000000000000000000000AA`) always pass |
| `CLAVREN_TURNSTILE_VERIFY_URL` | no | Cloudflare's `siteverify` | Where Turnstile answers are verified; for tests (`https://`, or `http://` to localhost) |
| `CLAVREN_STRIPE_SECRET_KEY`, `CLAVREN_STRIPE_WEBHOOK_SECRET` | no | none | Stripe, which sells keys online: both or neither ([setup](deployment.md#selling-keys-with-stripe)) |
| `CLAVREN_STRIPE_API_URL` | no | `https://api.stripe.com` | Where Stripe's API is; for tests (`https://`, or `http://` to localhost) |

With an `http://` public URL (localhost only), the session cookie is sent without `Secure`, so the
dashboard works on `http://localhost`.

### An admin account

`cargo dev` creates the first one. For more, or by hand:

```powershell
cargo run --bin clavren-admin -- create-admin alice
```

It asks for a password, shows a QR code for the authenticator app, and asks for a code from the
app before saving anything. The commands are listed in [api.md](api.md#clavren-admin).

### Dashboard

```sh
cd web/admin
npm ci
npm run build      # type-checks, then builds into web/admin/dist (needs cargo, see below)
npm run dev        # dev server; forwards /api and /health to a local Clavren on port 8080
npm run typecheck  # the dashboard and its tests
npm run e2e        # end-to-end and screenshot tests (below)
```

The build also writes `dist/third-party-licences.txt` (`web/admin/build/`), so it needs `cargo` and
an up-to-date `Cargo.lock`. It lists the crates of the release target, `aarch64-unknown-linux-gnu`.

`cargo build` embeds `web/admin/dist` in the server (`crates/clavren-server/build.rs`), so build
the dashboard first. Without it the server still builds, and its pages say how to build the
dashboard.

**A failure after the page is gone.** Someone can leave a page while its save is still on its way. Show
the failure of anything sent to the server through `useFailure` (`src/shared/lateFailures.ts`): in its place
while that is there, and in the header afterwards. A plain `setError` loses it.

**End-to-end tests** (`web/admin/e2e`, Playwright, headless Chromium; nothing touches the real
mouse or keyboard). `CLAVREN_SHOW_TEST_WINDOW=1 npm run e2e` shows the browser, to watch a
failing test; any other value, or none, keeps it hidden. `npm run e2e` builds the dashboard, then starts two servers from
`crates/clavren-server/examples/e2e_server.rs` on ports 8091 and 8092, each with its own fresh
database in the local cluster (`.\scripts\local-db.ps1` must be running) and a clock frozen at
2027-03-01 09:30 UTC; the `flows` one also has a second admin (`--other-admin`), for the tests
where another admin signs in in another tab, and sells keys through a stand-in payment provider
(`--fake-payments`) whose checkout page is the purchase's own return page, so no network is
needed; the `rendered` one has no provider, so its screenshots show selling as not set up.
`CLAVREN_E2E_PORT` moves the two ports (the second is the next one), and `DATABASE_URL` names another
cluster, so two checkouts can run them at once. Don't build Rust in the same checkout meanwhile: they
rebuild `web/admin/dist`, which the server embeds, and the compiler finds its files gone. The `flows` project signs in, issues, copies, reveals, exports, edits in
place, resets, revokes, deletes, works in bulk, and checks every result through the API. The `rendered`
project compares every page, light and dark, at desktop and phone width, with the reviewed
baselines in `web/admin/e2e/baselines`, and checks that no page scrolls sideways and that disabled
actions are dimmed. Captures use Consolas for monospace text
(`e2e/rendered-helpers.ts`), whatever other fonts the computer has. Before every capture a guard (`e2e/personalGuard.ts`) fails the test when the
page's text shows the machine's account name or home folder, read at run time and never written
in the repository (names shorter than 3 letters and `runner`, `root` and `user` are not checked:
they are CI defaults or ordinary words). After a deliberate visual change, run
`npm run e2e -- --project=rendered --update-snapshots`, look at every changed image, and commit
the ones that are right.

**A server for the admin app's tests.** The same example runs by itself, on any free port, with a
database it makes anew:

```sh
cargo run --example e2e_server -- 8095 target/app-e2e-data clavren_app_e2e --device-invite
```

It prints one JSON line when it is ready: the address, the admin's credentials and, with
`--device-invite`, an `invite` with the `code`, the `address` and the `qr_text` a scanned QR code
gives. An invite works once; each line `invite` written to its stdin prints another, as
`{"invite": {…}}`. It stops when stdin closes. Its clock stands still, so nothing expires. The
signed host is `127.0.0.1:8095`: from an Android emulator or phone, use `adb reverse tcp:8095 tcp:8095`
and that same address. None of this is in the release: it is an example, not part of a binary.

**Trying `clavren-mcp`.** Run a server (`cargo dev`), make a token on its Account page, and keep the
connection apart from your real one: `$env:CLAVREN_MCP_DIR = "target/mcp"`, then
`cargo run -p clavren-mcp -- login http://localhost:8080`. `claude mcp add --scope project` with
`--env CLAVREN_MCP_DIR=…` offers that build to Claude in one folder only.

## Building a release

The release is one bundle for the Raspberry Pi, `clavren-X.Y.Z-aarch64-linux.tar.gz`, cross-compiled
from Windows with [cargo-zigbuild](https://github.com/rust-cross/cargo-zigbuild) (no Docker).
Before building it, run the end-to-end tests, the coverage gate and `npm audit` in
`web/admin`; `scripts/ci.sh` already ran `cargo audit` (advisories that can't affect Clavren are listed with the reason in
`.cargo/audit.toml`). The version in `web/admin/package.json`
follows the workspace version; `tests/dashboard.rs` fails when they differ.

1. Once: `cargo install cargo-zigbuild --locked` and `python -m pip install --user ziglang`.
   cargo-zigbuild doesn't find that zig by itself: set `CARGO_ZIGBUILD_ZIG_PATH` to
   `<site-packages>/ziglang/zig.exe`.
2. Commit the release (version bumped, changelog section written) and tag it `vX.Y.Z`.
   Pushing the tag runs only the tests Windows skips (the update scripts, the master key file's
   permissions) on GitHub, then drafts the release there (`release.yml`),
   with the tag's changelog section (`cargo xtask release-notes X.Y.Z`) as the notes. GitLab
   runs no pipeline: its release is made by hand in step 4.
3. Run `cargo xtask release`. It refuses to start, naming every reason, when the work tree has
   uncommitted changes, when the workspace, `web/admin/package.json` and the top `CHANGELOG.md`
   versions differ, when the tag `vX.Y.Z` isn't on `HEAD`, or when cargo-zigbuild or zig is
   missing. Then it:
   - builds the dashboard from a clean `npm ci` (the binary embeds `web/admin/dist`);
   - cross-builds `clavren` and `clavren-admin` for `aarch64-unknown-linux-gnu.2.31` (glibc
     2.31, so they run on Raspberry Pi OS Bookworm and newer), with the home `.cargo` and
     `.rustup` folders and the repository remapped out of the binaries (panic messages name the
     source file of every dependency, which would publish the home folder, and with it the
     account name);
   - fails if either binary still names the home folder or has the account name as a path
     component;
   - packs `target/dist/clavren-X.Y.Z-aarch64-linux.tar.gz`: one folder
     `clavren-X.Y.Z-aarch64-linux/` with `bin/`, `deploy/`, `docs/`, `LICENSE`, `README.md` and
     `CHANGELOG.md` taken from the commit (never the work tree), binaries and `deploy/*.sh` mode
     755 and the rest 644, owner and group 0, LF endings in the scripts, units and examples, and
     the commit's date on every member;
   - writes the `.b3` next to it naming the bare file (the dashboard's updater refuses any other
     form), and signs it when `CLAVREN_RELEASE_KEY` names the key (step 4).
4. Sign the bundle, from Git Bash (PowerShell 5.1 re-encodes a pipe), with the release key
   decrypted straight into the pipe, never to disk. Either in the same run, which also checks
   the signature against the built-in keys:

   ```sh
   gpg --batch -q --pinentry-mode error -d ~/.release-keys/clavren-release-signing.key.gpg | CLAVREN_RELEASE_KEY=- cargo xtask release
   ```

   or afterwards, from the tag's checkout (`clavren-sign` refuses a file of another version):

   ```sh
   gpg --batch -q --pinentry-mode error -d ~/.release-keys/clavren-release-signing.key.gpg | cargo run -q -p clavren-sign -- sign - target/dist/clavren-X.Y.Z-aarch64-linux.tar.gz
   cargo run -q -p clavren-sign -- verify target/dist/clavren-X.Y.Z-aarch64-linux.tar.gz
   ```

   A maintainer with the key in KeePassXC pipes it the same way:
   `keepassxc-cli show -s -a Password <database> "Clavren release signing key" | cargo run -q -p clavren-sign -- sign - …`.
   Attach the bundle, its `.b3` and its `.minisig` to the draft on GitHub and publish it, then
   make GitLab's with the same notes and files
   (`glab release create vX.Y.Z --name "Clavren X.Y.Z" --notes-file <notes> <files>`): servers
   only offer a release whose three files are there and whose signature verifies.

A release carries three files, the same on every forge:

| File | What it is | How to check it |
|------|------------|-----------------|
| `clavren-X.Y.Z-aarch64-linux.tar.gz` | The bundle: both binaries, `deploy/` (the installer and its units), `docs/`, `LICENSE`, `README.md`, `CHANGELOG.md` | The two files below |
| `clavren-X.Y.Z-aarch64-linux.tar.gz.b3` | Its BLAKE3 checksum, naming the bare file | `b3sum --check clavren-X.Y.Z-aarch64-linux.tar.gz.b3` |
| `clavren-X.Y.Z-aarch64-linux.tar.gz.minisig` | Its minisign signature by a release key, whose trusted comment names the version, the file and its BLAKE3 hash | `minisign -Vm clavren-X.Y.Z-aarch64-linux.tar.gz -P <key>`, with each key of [Release keys](#release-keys) |

How it is installed from there is in [deployment.md](deployment.md).

### Release keys

`clavren-sign keys` prints the two public keys every installed Clavren trusts (they are in
`crates/clavren-sign/src/keys.rs`, `deploy/clavren-release-verify.sh` and the README, and a test
keeps the three equal). The first signs every release; its secret is kept encrypted to the
maintainer's GPG key in `~/.release-keys/clavren-release-signing.key.gpg`, with a copy in their
password manager. The second is a backup whose secret is only in the password manager. Neither
secret ever goes in the repository, CI or a forge.

If the signing key is lost or stolen, sign the next release with the backup (pipe it in the same
way), and in that same release replace the two keys with the backup and a newly made one
(`clavren-sign keygen <file>`, then encrypt it as above). Ship it at once: until servers install
it, a stolen key can still sign for them. Losing both keys means every server has to be upgraded
by hand.

## Backlog

Planned work lives in [TODO.md](../TODO.md) at the repository root, one self-contained item per
change, in priority order. Ideas not planned yet are parked in [BACKLOG.md](../BACKLOG.md) next to
it, as light items written up in full only when promoted.

## Conventions

- Every `.rs` and `.md` file starts with the author header, maintained with the `metadata` tool
  (`metadata -c` on a new file, `metadata -m` after each edit).
- Dashboard components (`web/admin/src`) are measured against about 60 lines of JSX and logic together, hooks and helpers against the usual 20, because splitting markup below that hurts reading.
- No source file over about 200 lines and no function over about 20 lines without a strong
  reason. A file that grows past it is split by what changes together: a module's unit tests go
  to `tests.rs` beside it (`foo/tests.rs` for `foo.rs`), an integration test file becomes a
  folder (above), a stylesheet a file per component under `web/admin/src/shared/styles/`. The
  strong reason exists for `deploy/install.sh` and `deploy/clavren-update.sh`: each must work as
  the one file that is copied and run (see `design-decisions.md`).
- Logging goes through `tracing`, one target per module, in the server, `clavren-admin` (to standard
  error, as its standard output is the conversation) and the client library; secrets are never logged.
- Every change comes with tests of every applicable kind (see the spec, section 15).
