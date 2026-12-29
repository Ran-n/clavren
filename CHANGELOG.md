<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/02 14:18:54.981076
+ Revised: 	2026/12/29 17:38:20.085239
-->

# Changelog

All notable changes to this project will be documented in this file.

This project adheres to [Keep a Changelog](https://keepachangelog.com/en/1.0.0/) and [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- A product's **How to get a key** text could be written in Galician and in Spanish besides the default, English one, and its key page showed the visitor's language only, falling back to the English text. API: `key_instructions_gl` and `key_instructions_es`, on the admin and public product answers; `clavren-mcp`'s product tools took them too

### Changed

- The code that applies an edit to a product was moved to a file of its own

## [0.12.0] — 2026-12-29

### Added

- API tokens may be made to make changes, with **May make changes** on the Account page: products, licences, customers, activations and applications, licence keys included. None opens the account, devices, tokens or updates. `POST /api/admin/tokens` takes `makes_changes`, and the token starts with `clavren_change_`
- `clavren-mcp` has 18 more tools, which create, change and delete products, licences, customers and applications, free computers and hand over licence keys. Claude Code asks the user before every call. What can't be undone is refused unless the product and people named match the server's records
- `clavren-mcp` refuses an argument its tool doesn't have, and a `null` in an edit, instead of ignoring them
- `clavren-mcp` puts licence keys on the clipboard or in a file, so Claude doesn't see them; `keys_show_in_chat` shows one when the user asks for it
- The audit log names the API token a change was made through

### Changed

- A licence's page shows the computers it was used on 50 at a time
- Deleting a product or a customer no longer reads every purchase or application
- `clavren.env.example` shows `CLAVREN_UPDATE_SOURCE_GITLAB`
- The tests call their admin `ada`
- `release.yml` says what to do before old tags are pushed again
- A test of the background checker no longer fails when the check ends before the activation returns
- The commit hashes changed on 2026-12-29, from 0.1.0 on: the sample admin name was replaced throughout. A clone made before needs a fresh one. An application that pins a tag needs `cargo update -p clavren-client`; one that pins a commit needs the new hash in its `Cargo.toml` too

### Fixed

- An edit in the dashboard that was saved by leaving the page and then refused was lost in silence. The page says it now, as it does for other actions
- The Issue panel's customer from last time could replace the one just chosen, when it loaded slowly. If it can't be loaded, the panel says so
- The dashboard stopped following an update after 5 minutes. It now follows it until it ends

## [0.11.0] — 2026-12-29

### Added

- `clavren-mcp`, a program that lets Claude read a Clavren server over MCP: licences, products, sales, applications and computers, with 12 tools that only read. `docs/mcp.md` says how to install, connect and register it
- API tokens for programs that only read: `POST`, `GET` and `DELETE /api/admin/tokens`, and `GET /api/admin/tokens/current`, with the error codes `token_refused` and `personal_data_refused`. Besides that last address, a token opens 13, changes nothing and never sees a licence key; without `reads_personal_data` it gets no names, emails, messages, notes nor computers' names, and can't search by them
- An **API tokens** section on the Account page: the admin's tokens with when each was last used, making one (its text is shown once) and revoking it
- The audit log records `api_token.created` and `api_token.revoked`
- `clavren-admin reset-password` and `disable-admin` also revoke the admin's API tokens

### Fixed

- Deleting the selected licences, or deleting or rejecting the selected applications, acted on the ones ticked when the question opened, even after others were ticked instead. The question now closes when the selection changes
- An action on one row that finished after another row's question or form was opened closed that one, losing what was typed there; the same for a bulk action when other rows were ticked meanwhile, and on a licence's page
- The failure of an action whose question or page was already gone was shown nowhere; the top of the page now says it
- An application approved, rejected or deleted on its own stayed in the selection, so the next bulk action took it along
- Cancelling the move to a new authenticator app kept the password typed there, and showed it filled in the next time
- A product's **Delete** could stay busy after asking something else about another product meanwhile
- The message about a product's code that can't change only spoke of licences, also when the reason was a trial
- Screen readers didn't read out a new device's pairing code
- `clavren-restore.sh` left Clavren stopped without saying so when it was interrupted, or when the disk refused `master.key` at the last step; the key is now copied before anything stops
- `clavren-client`: a plain `http://` address with a user name that looks like this computer (`http://localhost:1@…`) is refused, as any other server without HTTPS
- `clavren-client`: requests to a server on the same computer over plain HTTP went through the proxy of the environment (`HTTP_PROXY`); they go straight to it
- Several checks for a new version within seconds could stop **Check now** from working until the Raspberry Pi restarted

## [0.10.0] — 2026-12-28

### Added

- Admins can pair a phone or a computer with the admin app, which then signs in with a key held in the device's secure hardware instead of a password. Admin API under `/api/admin/devices`: `invites`, `pair`, `challenges`, `session`, listing, renaming and removing, with the error codes `invite_invalid`, `device_refused` and `password_session_required`. A device's session can't invite another device nor change the password, the recovery codes or the authenticator app
- A **Devices** section on the Account page: the paired devices, renaming and removing them, and **Pair a device**, which shows a QR code and a code to type for ten minutes
- `GET /api/admin/devices/alerts` gives a paired device the counts of waiting applications, sales of the last day and open disputes, whether the backup is overdue, and the newer version, for a token that opens nothing else
- `GET /api/admin/purchases?waiting=true` lists only the purchases that wait for the seller: open disputes, and payments still owed back, whole or in part, because their product was gone
- The audit log records `device.invited`, `device.paired`, `device.renamed`, `device.removed` and `device.refused`, and a device's sign-in names the device
- `clavren-admin reset-password` and `disable-admin` also remove the admin's paired devices
- The end-to-end tests' server gives invites for the admin app's tests (`--device-invite`), and `CLAVREN_E2E_PORT` moves the ports of the end-to-end tests

### Fixed

- A sign-in, a password change, new recovery codes or a new authenticator no longer goes through for an admin whom `clavren-admin` disabled or reset at the same moment

## [0.9.0] — 2026-12-28

### Added

- Trials measured in running time: a product's **Trial** on the Products page (1 minute to 1,000 hours, none by default) is how long each computer may use it without a key. Only the time the application is open counts, it needs the internet only to start, and deleting the application's data or, on most computers, installing Windows again doesn't start another. Virtual machines get none. The key page says how long it is, in English, Galician and Spanish
- `clavren-client`: `Config::with_trial` gives an application its product's trial, with the outcomes `Trial`, `TrialNotStarted` and `TrialEnded`, `Outcome::may_run`, `Client::waiting`, `TRIAL_WARNING` and `is_virtual_machine`. An application that doesn't call it behaves as before and sends nothing without a key
- A **Third-party licences** link in About, which opens a text file with the licences of the dashboard's packages and the server's crates
- Public API: `POST /api/v1/trials`, the error `trial_unavailable`, and `trial_minutes` on a product's key page. Admin API: the products' `trial_minutes`

### Changed

- The license is now PBL v2.1; earlier releases stay under v2.0
- `clavren-client`: `Outcome` has three more variants, so an application that matches every one needs a branch for them when it updates
- A product's code can no longer change once computers tried it, as when it has licences

### Fixed

- `clavren-client`: a licence revoked right after a new key replaced a revoked one wasn't reported while the application stayed open
- `clavren-client`: a purchase started with the background checker running could wait up to an hour before it was first asked about, instead of being asked about at once
- `clavren-client`: an expired licence forgot when it expired at its second refused check
- `clavren-client`: after a clock that was far ahead was put right, the next check could be due months later
- Prices in Malagasy ariary (MGA) would have been charged at a hundred times their value through Stripe; they are refused, as ISK and UGX
- A product's code is found whatever its case in the public addresses and by the applications
- Behind a proxy that adds its own `X-Forwarded-For` line, a client could choose the address its rate limits counted
- Other spellings of a username that the database folds into it got sign-in attempts of their own
- Deleting a customer while approving their application could fail with a server error
- The audit log named `clavren-admin` for failed sign-ins, applications, purchases and the licences and customers they made; it now names who acted
- A buyer who chose a language with `?lang=` came back from paying to a page in the browser's language
- The Purchases page's **Columns** menu was empty
- `clavren-client`: starting two purchases at once kept only the second one's secret, so paying in the first checkout gave no keys
- The Licences page kept filtering by a customer deleted since, and opened empty
- Deleting a licence, a customer or a product at the same moment as a refund, or as each other, could fail with a server error
- A dispute already won showed as open again when Stripe resent an older report
- Exporting licences failed when one of them was revoked at the same moment
- A failure at Cloudflare's human check told the applicant they had failed it
- An application's status link with a slash before the `#` showed an empty application form
- Listening on `[::]`, an IPv4 proxy wasn't recognised as trusted, so every visitor shared its rate limits and the audit log recorded its address
- A date typed halfway in a licence's expiry, or in the bulk **Edit expiry**, made the licence permanent; it is refused
- The application status page kept showing the previous application's result, key included, after changing to another link in the same tab
- The public pages wrote dates in English to Galician readers in browsers without Galician data
- **Pay with card** could stay busy after going back from the payment provider
- An error from a refused **Reject** stayed in the **Delete** question of the same application
- After a refused inline edit or confirmation the keyboard lost its place, so Escape didn't cancel
- Approving an application said nothing when the applicant's existing customer couldn't be looked up; it now warns
- Purchases ended by the housekeeping after 48 hours weren't in the audit log
- A null character in a text was a server error instead of a refused request
- Restoring a backup from an older version over a newer database stopped at the newer tables, so going back to a previous release failed
- On a full disk an update could leave an empty status file, after which the dashboard's **Update** stopped working
- `install.sh` run again after a failed upgrade replaced the `.previous` programs with the broken ones, and a first installation that stopped halfway couldn't be finished without a backup drive
- An interrupted backup left its work folder, with `master.key` in it, on the backup drive; the next backup now deletes it, and only one runs at a time
- `install.sh` stopped halfway when the backup share refused a change of owner
- The advice for going back to a previous version now says to stop Clavren first and when the database needs its backup restored too
- Docs: what the daily check sends, how often updates are looked for, and what Cloudflare can see behind a tunnel
- `clavren-client` couldn't activate or check a licence on networks that inspect HTTPS (many schools and companies), because it trusted only its built-in certificates; it now trusts the ones the computer trusts
- On Windows, the test that parses the deploy scripts uses Git's bash; it took WSL's, which fails while WSL is starting

## [0.8.0] — 2026-12-24

### Added

- A public front page at `/` lists the apps that need a key, each with its logo, name, description and price, leading to its key page, in English, Galician and Spanish
- Products gained a logo (an SVG up to 64 KB) and a website address, edited on the Products page; the key page shows both. Public API: `GET /api/v1/applications/products` and `…/products/{code}/logo`, and `logo_url` and `website_url` on a product's key page. Admin API: `website_url`, `has_logo` and `/api/admin/products/{id}/logo`
- Selling keys online through a payment provider, behind one `PaymentProvider` interface. Products gained `sells_online`, a paid purchase issues its keys to the buyer as a customer, and unpaid ones end after 48 hours
- Stripe as the payment provider, through Stripe Managed Payments, where Stripe is the seller and handles the VAT: `CLAVREN_STRIPE_SECRET_KEY`, `CLAVREN_STRIPE_WEBHOOK_SECRET` and the endpoint `POST /api/v1/payments/stripe`, where Stripe reports payments, refunds and disputes, in whatever order they come. Without both secrets no product sells online
- The public buy page (`/buy`) and purchase page (`/buy/status`), and the endpoints `POST /api/v1/purchases` and `POST /api/v1/purchases/status`, with the error codes `purchase_unknown` and `payments_unavailable`
- A Purchases page in the dashboard, showing refunds and disputes; a full refund or a lost dispute revokes the purchase's keys and comes off the Overview's amounts. Admin API: `/api/admin/purchases`, `purchase` on licences and `payment_methods` on the Overview
- `clavren-client`: `Client::buy`, `purchased_keys` and `dismiss_purchase`, and the outcomes `PurchasePending` and `PurchaseEnded`
- The key, application, buy and purchase pages in Galician and Spanish as well as English, chosen from the browser's languages or `?lang=`
- Signed releases: the `clavren-sign` crate makes and checks minisign signatures, and the updater refuses a release whose signature doesn't verify against Clavren's release keys
- `cargo xtask release` builds, scans, packs and signs the release bundle; `cargo xtask check-links` and `check-changelog` check the Markdown
- An About section on the Account page, with the version, author, licence and links; `clavren --version` and `clavren-admin --version` print `Clavren X.Y.Z`
- The Issue licences panel keeps its draft until the keys are issued, and a settings change that couldn't be saved because the session ended is retried at the next sign-in

### Changed

- The dashboard moved from `/` to `/admin`. Its old addresses (`/licences`, `/products`…) redirect there; an address with no page now answers 404
- The update check asks GitHub and GitLab at once and takes the newer release, so one of them failing no longer stops it; `CLAVREN_UPDATE_SOURCE_GITLAB` sets the second address, and the dashboard says why a release can't be installed
- `clavren-client` emits `tracing` events, which an application with only a `log` logger still receives
- `clavren-client` and `clavren-protocol` use `jiff` instead of the unmaintained `chrono` (RUSTSEC-2026-0543), which changes the client's public API: every `chrono::DateTime<Utc>` (in `Outcome::Licensed`, `Outcome::Expired`, `Clock` and `ManualClock`) became `jiff::Timestamp`, and `ROLLBACK_TOLERANCE` and `PURCHASE_FAST_CHECKS` became `jiff::SignedDuration`. State files and server answers written by earlier versions still read. A licence end past the last time `jiff` holds (9999-12-30T22:00Z) is given as that time
- Successful answers of `/api/v1` write the fraction of a second without trailing zeros (`.12Z` where it was `.120Z`)
- The audit log no longer stores each entry's `entity_type`: it follows from the action, and the API still answers it
- `scripts/ci.sh` runs `cargo audit`, and a version tag runs only the tests Windows skips before drafting the GitHub release
- The checks run on the PC before each push; GitHub runs them only for pull requests and by hand, and GitLab no longer runs a pipeline: its releases are made by hand
- `scripts/ci.sh` runs on Windows Git Bash as well: it finds the PostgreSQL 17 client in its installer folder and stops when `pg_dump` is not version 17. `docs/development.md` says to run it before pushing

### Fixed

- `cargo xtask release` finds cargo-zigbuild 0.24, which it reported as not installed
- A fresh checkout on Windows keeps LF line ends, so the test that compares the Breren logo byte for byte passes there too
- Tests that sign in no longer run into the request timeout on a busy computer: development and test builds optimise the password hashing
- The tests give a request ten minutes instead of 30 seconds, so a busy computer no longer makes them fail; the server keeps the 30 seconds
- The test of a database that doesn't answer checks which limit ended the wait instead of timing it, which failed on a busy computer

### Security

- Updated `serde_json`, `curve25519-dalek` and `url` to versions without their known vulnerabilities
- Removed home-network example addresses from the repository history; `docs/deployment.md` now uses other private addresses. Every commit from 0.2.0 on and the tags `v0.2.0` to `v0.7.0` have new hashes
- The release binaries no longer carry the build machine's folder names: the release recipe remaps them, and the bundles of 0.1.0 to 0.7.0 were rebuilt and replaced, so their `.b3` checksums changed

## [0.7.0] — 2026-11-14

### Added

- `clavren-client`: `SecretStore::save_if_unchanged` (with a default, so a store written outside the crate keeps working) and `StoreError::ChangedElsewhere`
- API errors `method_not_allowed` (405) and `request_timeout` (408), in the same shape as every other error
- `BACKLOG.md`, where the payment items wait until it is decided how to take payments

### Changed

- Deleting a customer now also deletes every licence application sent from their email address (waiting, rejected, or approved for a licence deleted since), so no name or email of theirs is left
- Confirmation strips open with the keyboard on Cancel, not on Confirm: pressing Enter twice on Delete or Revoke no longer goes through with it
- Issued, Added and "ended" days are shown in the browser's time zone, like every other time; expiry dates stay whole days in UTC
- `clavren-client`: `apply()` answers `AlreadyPending`, sending nothing, while an application from this computer still waits
- `clavren-admin` shows the recovery codes before it saves the account: when they can't be written (stdout closed), nothing is changed
- Every source, test and style file over about 200 lines is split by what changes together, with no change in behaviour: unit tests moved to `tests.rs` beside their module, long integration tests turned into folders (same test binary names), the dashboard's stylesheet into one file per component. The two deploy scripts that must run as one file stay whole (`docs/design-decisions.md`)
- The end-to-end tests wait for what they depend on (the saved settings, the dashboard's own timers) instead of a fixed time

### Fixed

- `clavren-client`: a copy of the application left at the key prompt saved its empty state over the licence another copy had just activated; a copy now takes what the other saved
- `clavren-client`: a device key that couldn't be saved stayed in memory and was sent with the next activation, binding the licence to a key forgotten at the next start
- `clavren-client`: a huge `Retry-After` ended the background checker's thread; waits are now at most a day
- `clavren-client`: an empty or over-long device name made every activation fail as "unreachable"; it is trimmed, cut to 200 characters and never empty
- A cursor from one list (or one order) given to another returned a wrong page instead of `invalid_request`, on products, activations, applications and the audit log
- A check arriving in the same moment as its licence's revoke could be refused with `activation_revoked` instead of `licence_revoked`
- A 405 or a 408 from the API had an empty body
- A wrong password while changing account settings stayed counted towards the sign-in limit when the check itself failed
- The CSV export wrote an empty key for a licence that isn't revoked but has no stored key; it now fails and logs it
- The issue answer's message could name the key of a licence another admin deleted in the same moment
- The root updater could delete `request.json` through a link before checking the updates folder, when started by hand during a running update
- Dashboard: an update that stopped being reported showed "restarting" for five minutes instead of the server's error; closing an inline editor or a confirmation strip with the keyboard lost the place in the page; a late answer could replace a newer one (per-field saves, the application status page, the approve form's customer lookup); Export, bulk Delete and Reject, product Delete, Check now and Download CSV showed nothing while working; a mangled status link broke the page; the bold part of a customer name could land on the wrong letters

## [0.6.0] — 2026-11-13

### Added

- Licence applications: people apply for a licence with their name, email and a message, from inside the application (`Client::apply` in `clavren-client`) or on the public web form at `/apply`, for the products whose applications are opened on the Products page
- An Applications page in the dashboard: approve an application inline (issuing its licence, with the customer filled in from it), reject it with a reason the applicant is shown, delete it, or reject and delete in bulk. The Overview says when applications are waiting
- An approved application's key reaches the applicant by itself: the client asks every 15 minutes and activates it, and the web form's private status page (`/apply/status#<secret>`) shows it with Copy
- `clavren-client`: `Applicant`, `Applied`, `Client::check_application`, `Client::dismiss_application`, `Config::application_check_interval`, and the outcomes `ApplicationPending` and `ApplicationRejected { reason }`
- Public API: `GET /api/v1/applications/form`, `POST /api/v1/applications` and `POST /api/v1/applications/status`, with the error codes `application_pending`, `application_unknown` and `human_check_failed`. Admin API: `/api/admin/applications` (list, read, approve, reject, delete, bulk reject and delete), the products' `accepts_applications`, and the Overview's `pending_applications`
- Cloudflare Turnstile on the web form, with `CLAVREN_TURNSTILE_SITE_KEY` and `CLAVREN_TURNSTILE_SECRET` (without them, the form has no human check)
- Rate limits: five applications an hour per client address, and one waiting application per address and product. Decided applications are kept as history; deleting a customer deletes the applications their licence came from

- `client-integration.md` explains how an application in another language uses Clavren without the crate: encoding rules, what to keep and how to load it, activating, checking in, taking a token, verifying it offline, and testing the port. Bounty Board's Python port is the worked example
- Write how to get a key per product (the Products page's **How to get a key** column), shown on its page at `/apply?product=<code>` with the form when it takes applications; **Copy key page link** copies that page's address whether applications are open or closed. Public API: `GET /api/v1/applications/products/{code}`; admin API: the products' `key_instructions`
- Set how many days each product's licences work offline, from 2 to 3,650, in the Products page's Offline column (fewer days asks first); the revoke, reset, delete and deactivate confirmations say when an offline computer locks at the latest. Admin API: the products' `offline_days`
- Prices: give each product a price per key, record what each issued key was charged (filled in from the product, editable), see it in the Licences table and CSV, and the amounts charged on the Overview. `CLAVREN_CURRENCY` sets the currency the dashboard preselects. Admin API: `price` on products and licences (issue, change, bulk, approve), the Overview's `charged`, `unpriced` and `default_currency`, and the bulk edit's `kept_test`; the CSV gains `price` and `currency` at the end
- Copy new licence keys to the clipboard as soon as they're issued, with Copy key(s) and per-key Copy buttons in the issue panel
- `clavren-client`: `Client::get_key_url()`, the product's key page for the key prompt's **How to get a key** link. `Transport` gains `page_url`, so a `Transport` written outside the crate must add it
- `client-integration.md` covers testing against the real server with a test licence, and what the application does around the licence: locking background work too, showing the licence in its settings, stopping the checker at shutdown, and telling users what is sent

### Changed

- `CLAVREN_TOKEN_DAYS` is now the offline limit new products start with, from 2 to 3,650 (1 is refused at startup); products made before this release get 30

## [0.5.0] — 2026-11-10

### Added

- Test licences, for trying an application against the real server: they work on any number of computers at once, their tokens carry `"test": true` (`Outcome::Licensed { test, .. }` in the client), and the Overview leaves them, their computers and their checks out. Every new product comes with one, its key shown with **Copy key** (`"test_licence": false` in the API for none); more are issued with the Issue panel's **Test licences** tick (`"test": true`)
- `is_test` and `active_computers` on licences; `test`/`not_test` filters on the licence list and export, and `test` on the activations list; a **Kind** filter and a **Test** badge in the dashboard

### Changed

- Revoking an activation on the Activations page ends only that computer's activation (audited as `licence.reset` with the `activation`); for an ordinary licence this is the same as before
- The licence CSV export has a `test` column at the end
- `Outcome::Licensed` has a new `test` field; code that names every field of it needs `test` or `..`
- One active computer per licence is kept by a trigger instead of the `activations_one_active_per_license` index (test licences are exempt). Undoing the migration keeps test licences as ordinary ones on their latest computer
- The Overview's licence numbers link to the list without test licences

## [0.4.1] — 2026-11-10

### Changed

- The dashboard's theme is switched with an icon button in the header (System, Light, Dark) instead of a dropdown
- `POST /api/admin/licences/bulk/edit` answers with the number of licences that actually changed, not the number of IDs sent
- `HttpTransport` refuses a plain `http://` server address unless it is this computer (`localhost`, `127.0.0.1`, `::1`), since the key travels in the activation
- The audit log's action filter uses a new index (`audit_logs_action`), so filtering by a rare action no longer scans the whole log

### Fixed

- Client: the clock difference was measured from the answer's unsigned `server_time`, which a proxy could change to shift the clock by years; it is now taken from the signed token's `iat`
- Client: setting the clock back by less than an hour again and again kept it inside the one-hour allowance for ever; steps back now add up since the last check, across restarts too, and a clock set back while the licence is locked counts as well
- Client: the background checker woke every 10 minutes and checked again, so the 15 and 60 minute backoff steps and a server's `Retry-After` were never kept; no check goes out before the backoff ends
- Client: two copies of an application saving at once wrote into the same temporary file; every save now uses its own temporary file under a lock (`licence.lock`) and leaves none behind when it fails
- Client: a refusal that couldn't be saved still changed the licence in memory; it now changes nothing, like any other failure
- Client: a damaged clock offset in the state file could make every check fail; it now counts as none
- A retried activation from the same computer got a new token without being recorded as a check; it now updates the activation's last check and app version
- The per-activation check limit counted made-up activation IDs, keeping one counter in memory for each; only checks with a valid challenge for an existing activation count now
- The server and `clavren-admin` starting together could each create and keep a different master key; the key is now written to a temporary file of its own and hard-linked into place, so both use the one that landed
- A password check that couldn't run was taken for a wrong password; it now fails with an error
- Two update requests at once could share the temporary request file and refuse each other; they are written one at a time, and a request only reaches the updater once its audit entry is saved
- A customer deleted while licences were being given to it left them pointing at nothing; the customer is now locked until the edit is saved
- Dashboard: a page that failed to render blanked the whole dashboard; each page now has its own error boundary, so the header keeps working and another page starts afresh
- Dashboard: a tab left open since yesterday put back settings another tab had changed; a save now sends only what that page changed, on top of the saved settings
- Dashboard: the page flashed the system theme before the saved settings arrived; the browser's last theme is applied at once
- Dashboard: a failed update check showed only the error, with no way to retry; it now has **Try again** and keeps the last answer
- Dashboard: pressing **Next** twice while a page loaded skipped a page; the button waits for the page
- Dashboard: the Issue panel said "No active product" while products were loading or had failed to load; it now says which
- Dashboard: a remembered product filter showed the first product while products loaded; it shows "Loading…"
- Dashboard: Enter in the new product and new customer rows could save twice or save an empty name
- Dashboard: a search with `U` in it could be taken for a licence key and not remembered; `U` isn't in the key alphabet
- `web/admin/package.json` still said 0.3.0; it now follows the workspace version, and a test fails when they differ
- `cargo dev` kept an old dashboard build after a source was deleted or renamed; it now rebuilds when the list of sources changes
- `cargo dev`: Ctrl+C at the username prompt, or a second Ctrl+C when the server doesn't stop, now ends it at once (still stopping a database it started), and on Windows every process it starts ends with it, even when the window is closed

### Security

- `cargo audit` and `npm audit` run before every release; `.cargo/audit.toml` lists the one ignored advisory (RUSTSEC-2026-0459, SQLite, which Clavren never compiles) and why

## [0.4.0] — 2026-11-09

### Added

- The dashboard shows the server's version and tells you when a newer Clavren release is out: a notice on every page with what's new, and on the Overview the last check and **Check now**. A timer checks GitHub every 6 hours (`CLAVREN_UPDATE_SOURCE`: another https:// address, or `off` to stop)
- Update the server from the dashboard: an **Update** button installs a new release, backing up first (or, with no backup drive mounted, only after you tick "Update without a backup"), checks the download's BLAKE3 checksum, and the dashboard reloads itself on the new version. Requests are audited as `server.update_requested`
- The Licences page remembers whether the Issue panel is open, and the product, quantity and expiry chosen in it (never the customer or notes), on any browser; after issuing it is remembered closed
- Formatting, lints, tests and the dashboard's type check run on every push, on GitHub, GitLab and Codeberg (`scripts/ci.sh`)

### Fixed

- Dashboard: after signing in again in another tab, every change (**Check now**, issuing, editing, deleting) failed with "This page is out of date"; it now picks up the new session and goes through, or, when another admin signed in, switches to that account and says so
- `clavren-restore.sh` left Clavren stopped when `pg_restore` failed; it now starts it again on the unchanged database and says so
- Client: setting the clock back before an online check made the 30-day token last as long as the clock was set back; tokens are now judged by the server's time, so a wrong clock still works and a clock set back gains nothing. A clock set ahead no longer locks a computer out
- Client: a `200` answer that isn't Clavren's (a proxy's or captive portal's page) wiped the saved licence; it now changes nothing
- Client: a token it can't verify (an untrusted signing key, another activation) was stored, and the background checker then asked again in a tight loop; such tokens are refused and the check backs off
- Client: `status()` wrote the state file on almost every call, on the UI thread; it no longer touches the disk, and the background checker saves the time seen every ten minutes and when it stops (`save_time_seen()` for applications without one)
- Client: a saved licence that couldn't be read at start (the file in use) was overwritten by the next activation; it is now left alone until the application starts again
- Client: the state file is flushed to disk before it replaces the old one, the buffers that carry the state (DPAPI's output, the serialized state, a new device key's seed) are wiped after use, a check answer for an activation replaced meanwhile is ignored, a panicking `on_change` callback no longer ends background checks, and a check interval too long for the calendar means "never" instead of panicking
- Sign-in attempts sent in parallel all got past the limit before any was counted, each running Argon2 (19 MiB) at once; attempts are now counted first and at most two password checks run at a time
- The per-username sign-in limit counted `alice` and `alice ` separately; every spelling of a username now shares one limit
- Rate limits counted each IPv6 address on its own, so one /64 network had endless attempts; they now count per /64. With `X-Forwarded-For`, the last entry (the one the proxy added) is used instead of the first, which the client chooses
- Ending a computer's activation could end another computer that took over the licence meanwhile; it now refuses with `activation_revoked`
- A licence edit that changed nothing was still written and audited; only the licences and fields that change are, as the API documentation says
- Lengths of time in the configuration (session, sign-in window, token) are limited to ten years; a larger value made sign-ins or checks fail
- A stored password hash or authenticator secret that can't be read, a failed stand-in password check, and recovery codes that don't read back are now logged or refused instead of passing silently
- `cargo dev` rebuilt nothing when it couldn't read the dashboard sources, and now says why; it also stops a local database it started when starting it failed half-way, and recognises the local database when its password contains `@`
- Dashboard: when the saved settings couldn't be loaded, the first change (or just opening a page) saved the defaults over them; nothing is saved until the page is reloaded, and the notice says so
- Dashboard: a setting changed just before signing out was lost; it is saved first (and a failed save keeps you signed in, with the error). Settings are saved one after another, so an older save can't undo a newer one
- Dashboard: signing out of a session that had already ended left the dashboard on screen; it goes back to signing in
- Dashboard: pressing Enter in the customer field of the Issue panel issued the licences at once; it no longer submits the form
- Dashboard: a list that failed to load also said it was empty ("No licences yet"); only the error shows now
- Dashboard: unticking a row while "all that match" was selected unticked the other rows; it now leaves out only that row, on every page, and the bar says how many are left out
- Dashboard: a deleted product left in the Activations product filter hid every computer; it is dropped, as on Licences
- Dashboard: a wrong password on the account forms said "The username, password or code is wrong"; each form now names what is wrong, and a password over 1,024 characters is caught before sending
- Dashboard: a computer's history showed at most 100 activations, a slow answer about one product could replace the question about another on the Products page, an unreadable remembered date in the audit filters could blank the page, and Copy on plain HTTP said "Something unexpected happened"; all fixed
- Dashboard: numbers are written the same way everywhere (`en-GB`, like the dates); inline edit buttons describe their value to screen readers, a disabled button's reason reaches them too, and the table pager is named "Table pages" apart from the main navigation

### Changed

- `docs/spec.md` describes the client's clock handling as built (the server's time, measured at each answer) and the device check as the token's `dev` claim
- Activations have an index by licence (migration `20261108000001`), so deleting licences no longer scans every activation ever made
- Dependencies: patch updates of ten Rust crates, Vite 8.3.6 and Playwright 1.65.0

## [0.3.0] — 2026-11-08

### Added

- Licences can be filtered out as well as in: Except options for state, product and expiry, a hide box for key, customer or licence ID, and the same `not_*` filters in the API and CSV export
- Every licence field but the product can be edited after issuing: the customer (added, changed or removed) and the revocation reason join expiry and notes, inline and in bulk
- Licences can be deleted in any state, one at a time or in bulk; a computer using one locks at its next check
- A new product's code is optional: left empty, it is made from the name (`Ñandú Pro` → `nandu-pro`, then `-2`, `-3`, … when taken), in the dashboard and the API

### Changed

- The customer field lists every customer A to Z and narrows by name as you type, instead of showing five suggestions after two letters
- Deleting a product now deletes its licences too, after typing its code to confirm; its computers lock at their next check

## [0.2.0] — 2026-11-03

### Added

- `cargo dev` (the `xtask` crate): starts the local database, builds the dashboard when it changed, creates the first admin when there is none, and runs the server; it stops the database it started on the way out
- `deploy/install.sh`: installs Clavren on a Raspberry Pi (PostgreSQL, a random database password, the user, folders, configuration, services, the first backup and the first admin) or upgrades it (backup first, old binaries kept as `*.previous`). Tested on a Raspberry Pi 3 B+ with Debian 13
- `clavren-new-admin`, installed with the server: creates an admin on the terminal's alternate screen, so the username, QR code and recovery codes never stay in the scrollback

### Fixed

- `docs/deployment.md` described cross-compiling instead of the release bundle, and its `create-admin` command broke on configuration values with spaces or quotes. It is now a step-by-step guide, with the script or entirely by hand, a check after every step, HTTPS with Cloudflare Tunnel or Caddy, day-to-day commands, a `clavren-admin` shell shortcut and troubleshooting
- `docs/deployment.md` also covers what the first real installation needed: a fixed address for the Pi, Cloudflare Tunnel set up entirely over SSH (the approval link opens on any device), changing the public address, and the Pi 3 B+ and Debian 12+ as supported
- `docs/backup-and-recovery.md`: restoring onto a new Pi works after either kind of installation, and warns not to restore the empty backup the installation makes; a one-off backup to another computer while there is no backup drive
- `clavren-backup.sh` warned `find: Failed to restore initial working directory` when run by hand from a home folder
- A bare `cargo run` failed with "could not determine which binary to run"; it now runs the server

## [0.1.0] — 2026-11-03

### Added

- Server foundation: configuration from `CLAVREN_*` variables, structured logging, PostgreSQL migrations for every table, the master key and its derived subkeys, health endpoints, graceful shutdown
- Admin access: `clavren-admin` (`create-admin`, `reset-password`, `disable-admin`, `enable-admin`, `list-admins`, `show-public-key`), sign-in with password and TOTP or a recovery code, sessions, CSRF protection, rate limits, account changes, hourly clean-up
- Products and customers, with Stripe-style `?expand=` (also inside an expanded record, e.g. `licence.customer`) and cursor pagination
- Licences: issuing up to 1,000 at once with a customer typed in place, keys stored only as a keyed hash and ciphertext, reveal, the filled-in message, CSV export with a formula guard, search by key, name, email or ID, filters, editing, reset, revoke, and all-or-nothing bulk actions
- The application API: activation (one computer per licence, safe to retry), signed challenges and checks, EdDSA tokens valid offline for 30 days
- `clavren-client`: activation, DPAPI-protected state, offline validation, clock-rollback detection, a background checker with backoff, and typed outcomes
- The admin dashboard, embedded in the server: Overview, Licences (issue panel, bulk actions, detail page), Customers, Products, Activations, Audit log and Account, with inline editing, inline confirmations, light and dark themes, and preferences remembered on the server
- Successful checks counted by the hour (`check_counts`, kept 30 days), shown on the Overview as the checks of the last 24 hours
- Raspberry Pi deployment: systemd units, a nightly backup of the database and master key to a drive off the SD card, and a restore script
- Documentation: `api.md` with test vectors, `client-integration.md`, `deployment.md`, `backup-and-recovery.md`
