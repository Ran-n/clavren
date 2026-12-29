<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/02 14:18:55.155237
+ Revised: 	2026/12/29 17:38:21.578839
-->

# Design decisions

[README](../README.md) · [Spec](spec.md) · [API](api.md) · [Client integration](client-integration.md) · [Deployment](deployment.md) · [Connecting Claude](mcp.md) · [Backup and recovery](backup-and-recovery.md) · [Development](development.md) · **Design decisions**

Why Clavren is built the way it is, where it departs from the usual defaults, and the checks
behind its database design. The full specification is [spec.md](spec.md).

---

## Stack: Rust and React instead of Python and Flet

The default stack for new projects is Python (FastAPI, SQLAlchemy, Alembic) with a Flet frontend
in separate repositories. Clavren departs from it:

- **One binary on a Raspberry Pi.** The server, the admin CLI and the compiled dashboard ship as
  a single file run by systemd. No Python environment to install or keep up to date on the Pi.
- **A Rust client crate.** avalio-lite is a Rust application. The protocol crate is shared by the
  server and the client, so the two can't disagree on a format.
- **React for the dashboard**, embedded in the binary, keeps the admin UI same-origin with the
  API (simpler cookies and CSRF), with no second service to deploy.
- **One repository**, because server, client and dashboard change together whenever the protocol
  does.

## PostgreSQL on the same Raspberry Pi

At a few thousand licences SQLite would also do, but PostgreSQL was chosen and runs on the same
Pi, installed from the OS packages and listening on localhost only. Backups use `pg_dump`.

## Checking in: once a day, offline limit per product

Applications check with Clavren once a day: when their last successful check is more than 24
hours old, at start or while running. A revocation or expiry change therefore reaches an online
computer within about a day. This replaced an earlier "every start and every 4 hours" design: a
day's delay is acceptable for this use and it keeps traffic to the Pi minimal.

A live push connection (Server-Sent Events) was considered so running apps would lock within
seconds, and set aside in favour of the daily check. No design can reach a computer that is off
or offline; those find out at their next check.

Tokens last as many days as their product's offline limit (30 by default), so a computer on a
blocked school network keeps working that long without a check. Requiring internet at every start
would lock out teachers whenever the school network or the Pi is down.

- **Per product**, edited on the Products page: a workshop PC or a closed school network needs a
  long time offline, while another product wants a revoked licence to stop within days on a
  computer kept offline. `CLAVREN_TOKEN_DAYS` stays, as the limit new products start with.
- **At least 2 days**: applications check once a day, so 1 would lock a computer after a single
  missed check (a laptop shut over a weekend); 2 leaves a day's margin.
- **At most 3,650 days (ten years)**, so the limit is always a real one.
- **No unlimited option, on purpose.** An application that is offline can't learn its licence was
  revoked or reset; the limit is the only thing that stops one on a computer that never goes
  online. Don't add "forever".
- **A change applies at each computer's next check**: a token already handed out keeps the
  lifetime it was signed with, so the dashboard asks before lowering a limit and says so.

Checks use a server challenge rather than a device timestamp, because school PCs often have the
wrong time and a timestamp-based check would fail on them.

## IPv6 clients are limited by their /64

Rate limits key an IPv6 client by its /64 network, not its full address: a connection usually gets
a whole /64 and can pick a new address for every request, which would make a per-address limit
meaningless. Computers on one IPv6 network (a school) then share one allowance, as they already do
over IPv4 behind one NAT address. The limits (10 activations, 120 checks per hour) are sized for
that: a school activates a handful of computers at a time, and each checks once a day.

## Tokens are judged by the server's clock

The client keeps how far the computer's clock was from the server's at its last answer, and judges
the cached token by the computer's clock plus that difference. The alternative, the computer's
clock alone with the latest time seen as a rollback guard, either locks out a computer whose clock
is simply wrong (one set ahead never runs) or, when the guard is reset after every check, lets a
clock set back before a check stretch the 30 days by as much as it was set back. With the
difference, a wrong clock works normally, a clock set back after a check is noticed against the
latest time seen (system-clock time) and asks for a check, and one set back before a check gains
nothing. The difference is measured from the token's signed issue time (`iat`), not from the
answer's `server_time`: that field isn't signed, so a proxy that changed it could otherwise shift
the clock by years. Steps back also add up since the last check, so setting the clock back 59
minutes every hour can't hold it inside the one-hour allowance for ever.

## Customers are recorded

The administrator hands out keys by hand and has to find a customer's licence when they ask for a
reset, so each licence can point to a customer (name, optional email, notes). Customers are a
table of their own: one customer can hold several licences, and copying name and email onto each
licence would break BCNF. Deleting a customer erases their personal data and leaves their
licences working; the audit log refers to customers by ID only, so nothing is left behind.

## No Docker

Clavren runs natively: PostgreSQL from the OS packages, Clavren as a systemd service, backups as
a systemd timer. Docker adds a layer to update and debug on a small machine without solving a
problem this single-instance service has.

## Hashing: BLAKE3 by default

Every hash, keyed hash and key derivation uses BLAKE3: keyed BLAKE3 for licence-key lookup,
`blake3::derive_key` for subkeys, plain BLAKE3 for fingerprints, token, nonce and recovery-code
hashes, and backup checksums. The only exceptions:

| Where | Function | Why not BLAKE3 |
|-------|----------|----------------|
| Admin passwords | Argon2id | Human passwords need a deliberately slow, memory-hard function |
| TOTP codes | HMAC-SHA-1 | Fixed by RFC 6238; authenticator apps only support it |
| Ed25519 signatures | SHA-512 (internal) | Part of the signature algorithm |
| Signatures of paired devices | SHA-256 (internal) | What the secure hardware of phones and Windows Hello signs with |

## A missing master key is only replaced on an empty database

Clavren creates `master.key` on first start, but refuses to start when the file is missing and
the database holds licences or admin accounts: stored keys, lookup hashes and TOTP secrets all
depend on it, and a new key would silently make them unreadable. The spec first named only
licences; admin accounts were added because their TOTP secrets are encrypted with it too.

The key is written whole to a temporary file of its own, then hard-linked to `master.key`, which
fails rather than replace a file already there: a crash can't leave half a key, an existing key is
never overwritten, and when the server and `clavren-admin` start together both use the one key that
landed. A file system without hard links gets the key created in place, still exclusively; a crash
there can leave a short key, which is refused on read.

## Licence state is derived, not stored

A licence has no `status` and no `redeemed_at` column. Both would copy facts the database already
holds, which is what BCNF rules out:

- **revoked** when `licenses.revoked_at` is set;
- **redeemed** when it has an activation with `revoked_at IS NULL`;
- **unused** otherwise.

The redemption time is that activation's `activated_at`. The `license_states` view computes the
state for listings and filters.

Concurrent activations, resets and revocations of the same licence are serialized by locking the
licence row (`SELECT … FOR UPDATE`). A trigger on `activations` is the second line of defence: it
refuses a second active activation of a licence that isn't a test licence. It locks the licence row
itself, so it holds even for a write that skipped the application's lock.

## Test licences

A test licence is an ordinary licence with `is_test` set: the same key format, storage, reveal,
revoke and delete. What differs is small and stays in the server: it may be active on any number
of computers, its tokens say `"test": true`, and the Overview leaves it, its computers and its
checks out (a test check isn't added to `check_counts`). Applications decide what a test licence
means for them (a banner, fewer features) from the token; Clavren doesn't.

- **No limit on computers.** A test licence is the administrator's own, handed to developers and
  testers; a cap would be one more setting to manage. A leaked test key is revoked like any other.
- **A trigger instead of the unique index.** One-active-computer used to be a partial unique index
  on `activations (license_id) WHERE revoked_at IS NULL`. An index can't look at the licence, so a
  trigger keeps the rule for licences that aren't test licences. Copying `is_test` onto each
  activation would let the index stay, but would store a fact of the licence twice.
- **`is_test` never changes** (a trigger refuses it). Turning a test licence into a sold one while it
  is on three computers would break the one-computer rule; issuing a new licence is clearer.
- **One comes with every new product**, issued in the transaction that creates it, so a new
  application can be tried at once. The API takes `"test_licence": false` for none.
- **Ending one computer ends only that one.** Revoking an activation from the Activations page used
  to reset the whole licence; for a licence with one computer that is the same, and for a test
  licence it leaves the others working. Reset still ends every computer.
- Undoing the migration keeps test licences as ordinary ones, each on its latest computer only.

## Trials are measured in running time

An application without a key sent nothing to Clavren before trials, so a trial is a new
connection, and only applications built for it make it. It starts by itself, the maintainer's
choice over a button: one step less for the person trying it.

- **Running time, not days**: someone who opens a program once a week gets as much as someone who
  opens it daily. It also takes the calendar out of it, so there is no clock to set back.
- **The computer counts, the server keeps.** Only the program knows when it is open. The server
  keeps the total, or deleting the program's data would start a new trial.
- **The whole trial at once, charged in advance.** The maintainer wanted a trial that needs the
  internet only to start. Then the server can't tell a computer that is offline from one whose data
  was deleted after running offline, so it counts everything it gave as used unless the
  installation that got it says otherwise. The price is that deleting the data ends an honest
  person's trial. Giving 30 minutes at a time was built first and dropped: it cost that person less,
  and everyone the internet every half hour.
- **An installation code, saved before the first request.** The server first recognised the holder
  by its last grant; when the answer that carried the first one got lost, the trial was over before
  it began. With the code known on both sides beforehand, asking again is safe. A second Windows
  account can't use up the first one's trial with it either.
- **A hash of the computer's ID, one per product.** Windows' system ID comes from the security chip
  or the firmware on most computers, so installing Windows again doesn't change it; `MachineGuid`
  does change, and is used where there is nothing better. The hash says nothing about the person,
  and the product in it stops anyone from following one computer across products. It is kept until
  the product is deleted, because forgetting it would restart the trial.
- **None in a virtual machine**: making a new one takes a minute, and each is a new computer. Someone
  who works in one needs a key.
- **A strong counter, not an uncrackable one.** What stops everyone is a separate trial build
  without the paid parts, or running the product on a server. The maintainer chose the counter:
  Breren's sources are public, so whoever can build them can remove it anyway.
- **No device key or challenge.** Someone else can't guess a computer's hash, and lying about one's
  own is no different from changing the computer's ID, which isn't defended against.
- **A signed grant** all the same, because the client trusts the computer's certificates: whoever
  controls the computer could otherwise answer in the server's place.
- **A token of its own kind.** Grants and licence tokens are signed with the same key, so `typ`
  tells them apart; clients from before trials already refuse any `typ` but `JWT`.

## Licence applications

The spec first had keys handed out by hand only, and no page for customers. Applications add a way
in without accounts:

- **A secret, not an account.** Applying returns a random 256-bit secret; it alone asks how the
  application went, and an approved one answers with the key. Only its BLAKE3 hash is stored (like
  session tokens). On the web it sits in the status page's URL fragment (`#…`), which browsers
  never send, so it stays out of the server's, Cloudflare's and any proxy's logs, and
  `Referrer-Policy: no-referrer` keeps it on the page. Asking is a `POST` for the same reason.
- **The key reaches the applicant by itself.** Clavren still sends no email: the application asks
  every 15 minutes and activates the key (the applicant never types it), and the status page shows
  it. The key can be collected again for as long as the licence has one, as an emailed key could be
  read again.
- **Opt-in per product**, closed by default, so a product never takes applications by accident.
- **Turnstile only on the web form.** An application's own request can't prove it comes from the
  real application (anything could send it), so a human check there would only be decoration. Both
  paths are held by a rate limit (five an hour per address, refused attempts included) and one
  waiting application per address and product (a partial unique index). The web form's check is
  Cloudflare Turnstile, verified by the server; it stops bots that drive the page, not a script
  that posts to the API as an application would, which meets the same two limits.
- **Approving issues the licence in the same transaction**, through the issuing code the Issue
  panel uses (same checks, same audit entries), so an approval never exists without its licence.
  The product is locked before the application, the order deleting a product takes, so the two
  never deadlock.
- **History stays, until you delete it.** Decided applications are kept, so every approval and
  rejection can be looked back on; nothing deletes them by itself. Deleting a customer also
  deletes the applications whose licence is theirs, and the ones sent from their email address:
  a waiting or rejected one, or an approved one whose licence was deleted since, has no licence
  to find it by, and would keep the name and email the deletion is meant to erase. The audit log refers to applications by ID
  only.
- **Withdrawn** is what the applicant sees when the approved licence was revoked or deleted since:
  there is no key to give, and "approved" would be misleading. The dashboard keeps the decision as
  it was (approved), with the licence gone.

## One "how to get a key" page per product, on the server

Each application used to write its own "how do I get a key?" text into its key prompt, baked into
every build: opening or closing applications, a new contact address or a shop link meant a new
release of every application. Instead each product has one page on Clavren,
`/apply?product=<code>`, with the administrator's text (edited on the Products page) and the form
when applications are open; applications only link to it (`Client::get_key_url()`). The text then
changes for every installed copy at once.

- **`/apply?product=<code>`, not a new address.** It is already the link the Products page copied
  and the docs gave, and an installed application may carry it; one page avoids two to keep in
  sync.
- **Plain text, not Markdown.** Line breaks are kept and `https://` addresses become links, built
  as React elements (never `innerHTML`), so the text can't add markup to a public page.
- **Unknown and inactive read the same** (`product_unavailable`, 404), as `invalid_key` never tells
  products apart.
- **One text per language of the page**, so a visitor reads their own only. `key_instructions` kept
  its name and became the default (English), so existing texts, the API and older `clavren-mcp`
  copies went on working. A language without a text shows the default; with no default, whichever
  was written rather than "ask the seller". The page is sent all three and chooses, as it chooses
  its own language.

## The public front page is at `/`, the dashboard under `/admin`

The address people would type used to open the administrator's sign-in. It is now a list of the products
someone can get a key for, and the dashboard moved to `/admin` (decided 2026-12-24).

- **The list only leads to key pages.** Screenshots and long texts stay on the website, so nothing is
  written twice; an application and its page on the website link straight to the key page.
- **Listed means obtainable.** A product is on it when it is active and takes applications or can be
  paid for now, so no entry leads to "ask the seller".
- **`/admin` is known in one place on each side:** `dashboard.rs` on the server and
  `shared/router.tsx` in the dashboard. Pages keep their short names inside (`/licences`), so the last
  page saved in an administrator's settings before the move still opens.
- **Old addresses redirect for good**, from a fixed list of the pages that existed then: a bookmark or
  an open tab from an earlier version still arrives, with its filters. Only the Overview's old address,
  `/`, can't: it is the front page now. An update that ends there still opens the dashboard, because
  the reload leaves its mark in the tab (`updateStorage.ts`).
- **A logo is served from its own address and shown only through `<img>`.** An SVG can carry
  scripts. An `<img>` never runs them, and the answer's `Content-Security-Policy` stops them when
  someone opens the address itself. Cleaning the SVG instead would mean keeping up with every way to
  hide a script in one.

## Prices are recorded per key

Taking money stays with a payment provider (see below), but what keys cost is recorded so the dashboard shows which
were sold, given away or tested, and the later payment work builds on it.

- **Minor units and a code, never floats.** `1999` + `EUR` is €19.99; cents never drift, and every
  currency's digits (0 for JPY, 3 for KWD) fit the same integer.
- **A licence keeps its own price.** It is what that key was charged, a fact of the sale, not a
  copy of the product's price, which may change later; so it is not a dependency on the product
  and the tables stay BCNF.
- **Free is not unrecorded.** `0` is a key given for free and counts as a sale for 0; `null` means
  nobody wrote a price down, and the Overview counts those separately.
- **No currency conversion.** Sums are per currency; `CLAVREN_CURRENCY` only preselects the
  dashboard's currency, so changing it never relabels stored amounts.
- **Test licences have no price**, held by a check constraint: they are never a sale.

## Payment providers behind one interface

Keys are sold online through Stripe Managed Payments (decided 2026-12-24). Everything that doesn't
depend on the provider is built once, behind `payments::PaymentProvider` (Strategy, like the human
check): the purchases, issuing their keys, the public endpoints. A provider only opens a checkout
page and reports a purchase paid or ended; adding one, or swapping Stripe for Paddle, touches
nothing else, which matters because Stripe reviews each seller and may refuse one.

- **Why Stripe Managed Payments.** The administrator sells as a hobby and wants no VAT registration
  or returns, so the provider has to be the seller. Paddle reviews sellers more strictly, Polar
  costs more on cards from outside the US, Lemon Squeezy is being folded into Stripe, and Gumroad
  takes 10%. The administrator still declares the income.
- **Never without Managed Payments.** The same request without it makes the administrator the
  seller, unknowingly. A checkout page whose answer doesn't say it is on is not used.
- **A refund is counted by its share.** Stripe shows buyers prices in their own currency, and its
  docs don't say in which one a charge reports refunds. The refunded share of the charge, applied
  to the purchase's total, is right in both cases.
- **What isn't Clavren's is accepted.** The Stripe account may sell other things. A refused report
  is sent again for three days and can get the address turned off, so only a report that may still
  apply is refused. A dispute carries only its payment, so one whose payment is unknown
  is refused during its first hour, as the payment may still come, and then logged.
- **Hosted checkout and plain HTTPS.** One request and one report endpoint need no Stripe library,
  and card numbers never reach the server.
- **The provider sells.** A Merchant of Record handles VAT, refunds and disputes; Clavren never
  sees card data. Until a provider is configured, no product can sell online.
- **The keys follow the payment, not the checkout.** A purchase paid after its checkout expired, or
  after its product was made inactive, still gets its keys: the buyer paid. One whose product was
  deleted is recorded paid without keys and logged, so it can be refunded.
- **Reports arrive more than once.** The purchase row is locked and a second report changes
  nothing. The product is locked before the purchase, the order deleting a product takes them in.
- **The buyer becomes a customer by email.** The same email (ignoring case) is the same customer;
  a name or address the provider let through but a customer's rules wouldn't is tidied, never
  refused.
- **System work is audited without an admin.** The paid purchase and each licence it issues are
  recorded with no admin and no address.
- **Refunds come from the provider.** Under a Merchant of Record the provider may refund by
  itself, and a dispute is decided by the buyer's bank, so the dashboard has no Refund button:
  Clavren only hears about it. All the money back (a full refund, a lost dispute) revokes the keys
  it paid for; a partial refund is a goodwill gesture and keeps them, the administrator revokes
  by hand if not. An open dispute keeps them too: disputes can be won, and a buyer locked out
  meanwhile is worse than a seller who loses. The provider reports the total refunded so far, not
  each refund, so a repeated or late report can't count twice.

## Revoking a device is a reset

The dashboard can revoke an activation from the Activations page, and it is the same operation as
resetting its licence (for a test licence, only that computer's activation ends). A separate "unbound but still locked" state would need its own stored flag
and gives nothing a licence revocation doesn't already give.

## Licences can be deleted

The user decided (2026-11-03) that any licence can be deleted, revoked or not, so test keys and
mistakes don't stay in the table and in exports for ever. Deleting removes the licence, its
encrypted key and its activations in one transaction; `activations.license_id` stays `ON DELETE
RESTRICT`, so history can only disappear through that one function. Revoking is still the way to
stop a key while keeping its record: a revoked key's hash stays and is refused as revoked, while a
deleted key reads as unknown. The audit log keeps its entries for a deleted licence, which name it
by ID only and say what state it was in, so the log still shows whether a live key was cut off.

## Deleting a product takes its licences

The user decided (2026-11-03) that deleting a product always works and takes every licence of it
with it, live ones included; deactivating remains the way to pause a product without losing
anything. Unlike a bulk licence delete (at most 1,000, chosen on screen), this has no limit and
reaches licences no filter on screen shows, so the dashboard asks for the product's code to be
typed before it confirms, with the counts from the server in the warning. Customers stay: they may
have other products' licences.

## Product codes made from names

A new product's code is optional; without one the server makes it from the name (accents dropped,
lowercase, dashes, `-2`, `-3`, … when taken). The server makes it, not the dashboard, because only
the server knows which codes are taken, and a copy of the rules in TypeScript would drift. A typed
code that is taken is refused rather than suffixed: typing it was a choice. Renaming never changes
the code, because every token issued for the product carries it.

## The encrypted key lives in its own table

`license_key_secrets` holds the encrypted key, nonce and encryption version, one row per licence.
A revoked licence's key is gone because its row is deleted, rather than being two NULL columns
with a CHECK constraint keeping them in step.

## Changing the signing key is a setting, not a command

Signing keys are derived from the master key by version (`v1`, `v2`…), so there is nothing to
generate or store: the server signs with the version in `CLAVREN_SIGNING_KEY_VERSION`, and
`clavren-admin show-public-key` prints the key in use and the next one. An earlier draft had a
`rotate-signing-key` command; it would only have edited the configuration file, and switching
before every application trusts the new key would lock customers out, so the switch is a
deliberate edit and restart ([deployment.md](deployment.md#changing-the-token-signing-key)).

## The check repeats the challenge's nonce

The server keeps only a BLAKE3 hash of each challenge's nonce, so a leaked database row can't be
used to answer a challenge. To verify the device's signature it needs the nonce itself, so the
check request sends it back and the server compares its hash.

## Checks are counted by the hour

The Overview shows both the computers that checked in during the last 24 hours (from each
activation's last check) and the number of checks made. Checks are counted in `check_counts`, one
row per hour with its total, rather than one row per check: the count is all the Overview needs,
and a row per check would grow by one row per computer per day for nothing else. Hours older than
30 days are deleted by the hourly clean-up. The 24-hour total is the current hour plus the 23
before it.

## The client trusts the computer's certificates

`clavren-client` checks the server's certificate against the ones the operating system trusts
(`ureq`'s platform verifier), not a list built into the application. Schools and companies often
inspect HTTPS with a certificate of their own, installed on their computers; with a built-in list
every activation and check failed there while the browser worked.

The cost: such a network can read what the client sends, the licence key included. It can't forge
a licence, because tokens are signed and checked against the keys built into the application. On
Linux the system's certificate package (`ca-certificates`) must be installed.

## `jiff` in the protocol, `chrono` in the server

`chrono` is unmaintained (RUSTSEC-2026-0543), and applications that embed the client shouldn't get
it from Clavren, so `clavren-protocol` and `clavren-client` use `jiff`. The server keeps `chrono`,
the only one of the two that sqlx binds, and converts where it builds the protocol types, with
`wire_time::to_wire`.

`jiff` holds times up to 9999-12-30T22:00Z, while PostgreSQL and `chrono` go further, so a licence
"until 9999-12-31" lies past the end. Such a time counts as the last one `jiff` holds, in the
server's answers and in the client alike (`clavren_protocol::time`): failing would refuse a valid
licence, and "no end" would be wrong.

## Expanding inside an expanded record

`?expand=licence.customer` on the activations list expands the customer inside the expanded
licence, still one query per field. The Activations page needs the product and customer of every
computer, and the alternative, copying them onto each activation, would break the rule against
convenience copies.

## Remembered searches

Preferences remember each table's search, so a page comes back as the admin left it. A search
can name a customer, which is accepted; a licence key never is: the server refuses any search or
filter value that reads as a key, and the dashboard never sends one. Customer filters are stored
as IDs.

## The dashboard is embedded by `build.rs`

`build.rs` turns `web/admin/dist` into a table of `include_bytes!` entries; no crate is needed for
that. Without a build the server still compiles and serves the API, and the dashboard path shows
how to build it. `index.html` is never cached (it names the build's files); the hashed files under
`assets/` are cached for good. Pages get a strict Content-Security-Policy: no inline scripts,
nothing from elsewhere, no framing.

## Updates are found and installed outside the server

For updates the server makes no outgoing connection, and it runs as an unprivileged user under
`NoNewPrivileges` and `ProtectSystem=strict`: it can't replace its own binary or restart itself,
and must not be able to, or a stolen admin session would own the Pi. So two scripts do the work,
each started by a systemd path unit when the server writes a file in
`/var/lib/clavren/updates`; the server can write nothing outside `/var/lib/clavren`:

- **Checking** (`clavren-update-check.sh`, as the clavren user) runs from a timer every 6 hours
  and when **Check now** writes `check-request`. It writes `latest.json`, which the server only
  reads. Same split as backups: a script the system runs, a server that reports.
- **Installing** (`clavren-update.sh`, as root) runs when **Update** writes `request.json`. The
  request is untrusted (the unprivileged server wrote it): it may only name a version, three plain
  numbers, and whether to skip the backup, both checked before use and never put in a command
  unchecked. Everything else is decided by the root script: it asks the forges again and requires
  the version to be the newest release right now and newer than the installed one, checks the
  release's signature, takes the bundle from that release, checks it against the signed hash,
  and runs the bundle's own `install.sh`, so a release's new install steps apply as in an
  upgrade by hand.

The alternatives give the server too much. `sudo` for one command, a polkit rule allowing it to
start a unit, or running the server as root all let a compromised server choose what runs as
root; a request file lets it ask for one thing, which root checks.

Root never writes in the clavren-owned folder (the clavren user could plant a link there that
root would follow): it moves the request aside by name and writes its progress to
`/var/lib/clavren-update/status.json`, in a folder only root can write. The server reads both and
treats an update still "running" after 20 minutes (the service times out at 15) as failed.

Both scripts ask **GitHub and GitLab at once** (`release_pick` in
`deploy/clavren-release-verify.sh`), and the newer release wins, GitHub on a tie. A forge that
fails, times out or answers something that isn't a release is skipped while the other answers,
and the dashboard says so ("GitHub didn't answer (the request timed out); checked GitLab.");
only when both fail is the check failed, naming both reasons. Every request is HTTPS only, has
10 s to connect and 30 s in all (the bundle: 300 s), is capped in size (1 MiB for a release
answer, 1 KiB for a `.b3` or `.minisig`, 64 MiB for the bundle, which is about 5 MiB), and sends
nothing but `Accept` and `User-Agent: Clavren/<version>`. Drafts and pre-releases are never
offered.

## Signed releases

A BLAKE3 checksum next to the bundle only catches a broken download: whoever can publish on the
forge account could also publish a matching checksum, and the root updater would run their
`install.sh`. So every release asset also has `<asset>.minisig`, a signature in
[minisign's format](https://jedisct1.github.io/minisign/) made by `clavren-sign`
(`crates/clavren-sign`), and nothing is offered or installed unless it verifies against one of
two release public keys built into `deploy/clavren-release-verify.sh` (and `clavren-sign`, and
the README; tests compare the three).

- **What is signed.** minisign's prehashed signature covers the file's BLAKE2b-512 hash; its
  trusted comment is the release statement `clavren-release-v2 version:<version>
  file:<asset> blake3:<hash>`, signed too. Naming the version and the file means a genuine older
  bundle can't be served as the newer one, and the hash ties the signature to the `.b3`.
- **When it is checked.** The check script and the root updater each fetch the `.b3` and the
  `.minisig` first and check the statement for exactly the offered version, bundle name and hash,
  before one byte of the bundle is requested; the root updater never trusts what the check
  wrote. After the download, the bundle must have the signed BLAKE3 hash, and the first signature
  must hold for its BLAKE2b-512 hash. All of it with `openssl` (3.0 or newer) and `b3sum`, which
  the Pi has; `install.sh` installs `openssl` where it is missing.
- **Why minisign's format.** Anyone can check a download by hand with `minisign -Vm <bundle> -P
  <key>`, with a common tool, instead of trusting Clavren's own code; the same format is used
  across Breren's projects.
- **Two keys.** The first signs every release. The second is a backup kept offline, used only to
  sign the release that replaces a lost or stolen first key (that release then ships the backup
  and a new key). The signing key is kept encrypted to the maintainer's GPG key in
  `~/.release-keys/`, with a copy and the backup in a password manager; neither ever enters the
  repository, CI or a forge.
- **Trust on first use.** Servers on 0.7.0 or older have the unsigned updater: they install the
  first signed release (0.8.0) on the checksum alone, as before, and check signatures from then
  on. That release's notes say so.

Common practice for self-updating tools is the same shape (a detached signature over a hash,
keys pinned in the installed program: minisign itself, signify in OpenBSD, Tauri's updater). The
difference here is only that the updater is two shell scripts, so the checks are written with
`openssl` rather than a library; `crates/clavren-server/tests/update_scripts` runs the real
scripts against a fake forge with releases signed by `clavren-sign`.

## One bundle is both the portable form and the installer

The rule every Breren app follows is a portable build and an installer for every platform it
supports. Clavren supports one, 64-bit Raspberry Pi OS, and its bundle is both: unpacked, it runs
from its own folder (`bin/clavren`), and its `deploy/install.sh` is the installer. A separate
`-portable` and `-setup` file would carry the same bytes twice. The bundle keeps the name
`clavren-<version>-aarch64-linux.tar.gz` rather than the rule's `-portable`/`-setup` suffixes:
every installed server looks for exactly that name (`deploy/clavren-release-verify.sh`), and the
rule keeps old names for months when renaming, which here would mean every server ever
installed. `cargo xtask release` builds it, with the steps that once lived in a hand recipe
(the path remap, the home-folder scan, modes and line endings) in code and tests, because on
2026-11-15 every published bundle turned out to carry the build machine's user folder after one
such hand step was missing.

## The install and update scripts are one file each

`deploy/install.sh` and `deploy/clavren-update.sh` are longer than the 200 lines other files keep
to, on purpose. `install.sh` runs from the unpacked bundle and copies a fixed list of files; the
updater is replaced by `install.sh` while it may be running, which is why every function in it is
defined before `main` starts and `main` is the last line bash reads. The one-file rule covers the
file's length, not long functions: `main` only names its steps (`take_lock`, `read_request`,
`check_machine`, `find_release`, `verify_release`, `fetch_bundle`, `unpack_bundle`,
`run_installer`, `report`), each a function with its own failure message.

The exception is `deploy/clavren-release-verify.sh`, the release sources and signature checks
both update scripts source, so the unprivileged check and the root updater can't disagree about
what a valid release is. Each script reads it whole when it starts, so replacing it later
changes nothing in a running script. `install.sh` installs it before the two scripts: a check
that starts in between gets the new checks with the old script at worst, which is why the file's
functions stay usable by the previous release's scripts.

## Paired devices sign in with a key

The native admin app is used away from home, so typing a password and an authenticator code each time
would be the slow and the weak part (both would live on the same phone). It pairs once and then signs
in with a key that never leaves the device's secure hardware ([api.md](api.md#paired-devices)).

- **The host is signed.** The device signs the host it connects to, and the server checks it against its
  own `CLAVREN_PUBLIC_URL`, never the request's `Host`. A fake server that passes the real one's
  challenge on gets a signature the real one refuses. Changing the public address therefore means
  pairing again.
- **A device can't change how the admin signs in.** Inviting a device and changing the password, the
  recovery codes or the authenticator app need a session from a password sign-in, so an unlocked phone
  in the wrong hands can't take the account over, not even with the password.
- **An unknown device gets a challenge too**, stored in the same way, which is why
  `admin_device_challenges.device_id` has no foreign key: the answer and its timing say nothing about
  which devices exist. For the same reason the limit on challenges counts every one, not only those
  that lead nowhere.
- **Keys are compared, not parsed.** DER spells each value in one way, so for the two accepted kinds
  of key (P-256, and RSA 2048 with exponent 65537) all but the key's own numbers is a fixed prefix.
  Comparing it refuses every other curve, size and encoding without a DER parser. `ring`, which the
  server's TLS client already brings, verifies the signatures.
- **The alerts have a token of their own.** They are read in the background, when nobody is there to
  unlock the key. The token shows counts and times only, so losing it gives away how many things wait.
- **Shorter sessions than a browser's** (15 minutes idle, 12 hours): signing in again takes a
  fingerprint. They are constants, not settings, as nothing about an installation changes them.

## Claude has a token of its own

`clavren-mcp` ([mcp.md](mcp.md)) could have been paired as a device, and was not: a device's session may
do nearly everything an admin can, and its alert token only gives counts. An API token is the least that
answers questions.

- **Closed unless opened.** A handler opens to tokens by taking a `Reader` or a `Changer` in place of an `Admin`. A new
  endpoint is therefore closed until someone opens it, and a test tries every route in the source with a
  token, so opening one shows as a changed list.
- **The server withholds personal data, not only the program.** What a tool returns goes to Claude's
  provider, and a token can leak. Searches by name are refused too: finding someone says they are there.
  The names a computer has are personal data here, as they often hold their user's.
- **`clavren-mcp` drops it again.** Its answers name the fields they pass on, so even a token that may see
  personal data shows some only through the `personal_` tools, which one permission rule covers.
- **Changes need another kind of token, and the admin's yes for each.** Its input is partly strangers' text
  (an applicant's message), and text can try to steer a model. So the default token can't change anything,
  and every tool that does carries `anthropic/requiresUserInteraction`, which has Claude Code ask the user
  on every call. Tried with 2.1.358 in auto mode: a tool with it didn't run even where a rule allowed it.
  Not tried: bypassed permission checks, about which Claude Code's documentation says nothing.
  A confirmation step in the program would prove nothing, as Claude could take that step itself.
  Confirming on the dashboard would hold for any program, and was turned down: it takes the admin out of
  the conversation for every change. The price is that the server trusts the token, so a leaked one, or a
  program that doesn't ask, works without a yes.
- **What such a token can't open** is what would let it outlive its revoking: the account, devices, other
  tokens and updates.
- **Keys go around Claude.** The server gives such a token keys, and `clavren-mcp` puts them on the
  clipboard or in a file. The type its answer is read into can't be sent on to Claude. One tool shows a key
  in the conversation, for an admin who asks for just that.
- **Each change starts with an explanation, and what can't be undone also with names.** The question shows
  the tool's values, and an ID says nothing to a person. The explanation is only Claude's word, so for
  revoking, deleting and rejecting, for approving an application, and for giving a licence to a customer,
  `clavren-mcp` compares the product and the people named with the server's records first. Each is looked up on its own, hence at most 100 at
  a time.
- **An argument a tool doesn't have is refused.** serde drops it in silence, so the admin could approve an
  end date that a misspelled name then left out. So is a `null` in an edit, which could mean "empty it".
- **A program on the admin's computer, not an address on the server.** Over standard input and output only
  the Claude that started it can use it, and the server gets no new public way in.
- **Built from source, not in the releases.** The server's updater reads the release files, and a Windows
  program there would need an installer and an updater of its own for one user.
- **The connection file is in the home folder**, not `%APPDATA%`: Windows gives programs started by a
  packaged app, such as Claude's, a private view of that folder, so a login could be missing outside it.

## The dashboard's tests run against a frozen clock

The E2E and screenshot tests drive a real server (`examples/e2e_server.rs`) whose clock stands
still, so every date on screen is the same in every run and the screenshot baselines never drift.
A frozen clock leaves three authenticator codes (the frozen step and either side) plus the ten
recovery codes; the tests spend them carefully (`web/admin/e2e/credentials.ts`).

## Limits accepted at this size

Two weaknesses found in the 2026-11-08 audit are left as they are, because Clavren is sized for
hundreds to a few thousand licences ([spec.md](spec.md)) and fixing them costs more than they
risk at that size. Revisit them if that changes.

- **Deleting a huge product.** Deleting a product removes all its licences and their activations
  in one transaction (`crates/clavren-server/src/products/mod.rs`), and every request is cut off
  after 30 seconds (`crates/clavren-server/src/http/mod.rs`). Somewhere around 100,000 licences
  on a Raspberry Pi the delete would take longer, roll back, and answer `408` every time. A few
  thousand licences delete in well under a second. The fix, if ever needed: delete in batches in
  the background, or mark the product deleted and let the hourly clean-up remove its rows.
- **Using up an activation's checks.** The limit of 30 checks per hour per activation is counted
  once a challenge made for that activation is used, before the device's signature is checked
  (`crates/clavren-server/src/activations/checks.rs`; made-up activation IDs never get that far,
  so they cost no memory), so anyone who knows an activation's ID can spend them and keep that computer from checking for
  an hour. The computer keeps working on its cached token (its product's offline days), and the ID only exists on the
  computer itself and in the dashboard, so it can't be guessed. The fix, if ever needed: count only
  failed checks (wrong challenge or signature) against the activation.

## Normalization (BCNF) check

Each table's non-trivial functional dependencies have its key as the determinant:

| Table | Key | Notes |
|-------|-----|-------|
| `products` | `id`; `code` | Both candidate keys; the rest (`key_instructions` and its `_gl` and `_es`, `logo_svg`, `website_url`, `offline_days`, `trial_minutes` and the price included) depends on either |
| `customers` | `id`; `email` when present | Name and email live here, not on each licence |
| `licenses` | `id`; `key_lookup` | No stored state or redemption time (derived, see above); `is_test` depends on the licence alone; the price is what this key was charged, not a copy of the product's |
| `license_key_secrets` | `license_id` | |
| `purchases` | `id`; `secret_hash`; `(provider, payment_ref)` when paid | The price per key is what the buyer agreed to, a fact of the sale, not a copy of the product's; the buyer's name and email live on the customer, not here; the state is derived from `paid_at` and `ended_at` |
| `license_applications` | `id`; `secret_hash`; `license_id` when present | The name and email are what the applicant typed, a fact of the application, not a copy of a customer (who may not exist, or may have another name); the decision's details (`license_id`, `rejection_reason`, `key_collected_at`) depend on the application and are checked against `decision` |
| `activations` | `id` | At most one row per licence with `revoked_at IS NULL`, unless it is a test licence (trigger) |
| `admin_users` | `id`; `username` | |
| `admin_recovery_codes` | `id` | |
| `admin_sessions` | `id`; `token_hash` | Exception: for a session a device opened, `device_id → admin_user_id` also holds, as the device is one admin's. The column stays because password sessions have no device, and the foreign key on both columns makes a disagreement impossible |
| `admin_devices` | `id`; `alert_token_hash` | The key's algorithm isn't stored: `public_key` names it |
| `admin_api_tokens` | `id`; `token_hash` | |
| `admin_device_invites` | `admin_user_id`; `code_hash` | |
| `admin_device_challenges` | `challenge_hash` | |
| `admin_preferences` | `admin_user_id` | `preferences` is one opaque document per admin; the Issue panel's customer ID in it is a reference the database doesn't enforce, so deleting a customer removes it in the same transaction |
| `audit_logs` | `id` | `metadata` is a snapshot of the event, not a copy of live data. The record type isn't stored: `action → entity_type` held for every row, a dependency on a non-key column, so it is derived from the action in code (`audit/action.rs`) since 0.8 |
| `verification_challenges` | `id` | |
| `backup_runs` | `id` | |
| `check_counts` | `hour` | One total per hour, not a copy of anything stored elsewhere |
| `trials` | `(product_id, computer_hash)` | Which installation holds the trial, what it used and was given; the time left isn't stored, as it follows from the product's length |

`crates/clavren-server/tests/schema` pins each table's columns, and `schema/audit.rs` checks that every audit action has its record type and that the down migration restoring the old column maps the same actions.
