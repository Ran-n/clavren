<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/02 14:18:55.098038
+ Revised: 	2026/12/29 17:38:21.657671
-->

# Clavren — Specification

[README](../README.md) · **Spec** · [API](api.md) · [Client integration](client-integration.md) · [Deployment](deployment.md) · [Connecting Claude](mcp.md) · [Backup and recovery](backup-and-recovery.md) · [Development](development.md) · [Design decisions](design-decisions.md)

Why each decision was made is in [design-decisions.md](design-decisions.md).

---

## 1. What Clavren is

Clavren is the licensing server for Breren's own applications (avalio-lite first, others later). An application asks for a licence key when it is installed; Clavren says whether that key is valid, ties it to that computer, and keeps checking it whenever the computer is online.

- The administrator hands out keys **by hand** (e.g. by email after a sale), and records who received each one.
- People can also **apply for a licence**, from inside the application or on a web form, for the products that take applications. The administrator approves (which issues the licence) or rejects each one; an approved application's key reaches the applicant by itself.
- Licences are **permanent** or **time-limited** (work until a date, which can be extended).
- A key works on **one computer (one Windows user account) at a time**. The administrator can **reset** it so the customer can move to a new computer, or **revoke** it for good.
- An application checks its licence with Clavren **once a day**: whenever its last successful check is more than 24 hours old, at start or while running, if it has internet. A revocation or expiry change reaches an online computer within about a day. A computer without internet keeps working for as many days as its product's **offline limit** (30 unless the administrator sets 2 to 3,650 on the Products page), then needs to check in.
- Expected size: hundreds to a few thousand licences, a handful of products, one administrator at first (more later).
- It runs on a **Raspberry Pi 5**, natively (no Docker), with PostgreSQL on the same Pi, reachable from the internet through Cloudflare Tunnel.

### Out of scope

- Taking money itself: card data, carts, buyers' accounts, subscriptions billing. The public front page lists the products and leads to each one's key page (section 2); screenshots and long texts about them stay on the website, so nothing is written twice. Keys can be **sold online through a payment provider**, which sells to the buyer and takes the money; Clavren records each purchase and issues its keys once the provider reports it paid (section 7, `purchases`). Stripe is built in; until it is configured no product sells online and the administrator issues keys by hand, as before. Clavren records prices either way: each product's price per key and what each key was charged (section 3), shown in the Licences table, the CSV and the Overview.
- Customer accounts or any page customers log into. Customers type a key into an app, or apply for one and follow their application through a private link (section 2).
- Sending email: the dashboard prepares the message and the administrator sends it; an applicant sees the outcome in the application or on their application's page.
- Feature tiers (editions). Can be added later.
- Stopping people who patch the application binary to skip the check. Clavren prevents key sharing and casual piracy, not cracking; nothing is added that only aims at that.

---

## 2. How it is used

### Trying it first

A product can have a **trial**: an amount of running time, from 1 minute to 1,000 hours, that each computer may use it without a key. The administrator sets it on the Products page; none is the default, and then nothing here applies. It needs an application built for it (the client's `Config::with_trial`): any other sends nothing until a key is typed, as before.

1. The first time the application opens without a key, it asks Clavren for a trial by itself, which needs the internet. No name, email or computer name is sent, only a code for the computer and one for the installation (section 5).
2. The computer gets the whole trial at once, so from then on it runs without internet. The time counts only while the application is open, minimised included. Days, the clock and a sleeping computer don't count.
3. Five minutes before the end the application warns. At the end it saves what the person was doing and asks for a key; with one, they go on where they were.
4. Deleting the application's data ends the trial: the computer was given all of it. Updating or reinstalling the application keeps the data, so it goes on. On most computers, installing Windows again doesn't start another either.
5. The trial is the computer's, and belongs to the first installation that starts it: a second Windows account, or a second copy with data of its own, gets none.
6. Virtual machines get no trial, because a new one is a new computer. A key works in them as anywhere.

A longer trial also reaches the computers whose trial ended, at their next daily check. A shorter one, or none, reaches a running one when it next reports, after at most 15 minutes of use online; one that stays offline keeps what it was given. The product's key page says how long the trial is. An application that ever had a licence on the computer doesn't go back to a trial.

### Issuing a key

1. A customer buys or is granted a product.
2. In the dashboard the administrator clicks **Issue licences**, picks the product, the customer (an existing one, or a new name and email typed in place), how many, and optionally an expiry date.
3. Clavren generates the keys, e.g. `BRN-7KPX-4M9D-QW2R-8NFC`, stores them encrypted and shows them, already copied to the clipboard.
4. **Copy message** puts a ready-to-send text on the clipboard (the product's message template with the customer's name and key filled in). The administrator pastes it into an email.

### Finding the key page

`/`, the public front page, lists every product someone can get a key for by themselves: active, and taking applications or selling online now, by name. Each entry shows its logo (its first letter without one), name, description and price per key ("€19.99 per key", "Free" when 0, nothing without a price) and leads to its key page. With none it says "No app takes key requests right now." An application, and its page on the website, link straight to the key page. An address with no page says so and links here.

### Applying for a licence

Each product has one page that says how to get a key: `/apply?product=<code>` (the Products page copies the link as **Copy key page link**, open or closed). It shows the product's logo, description, a link to its page on the website (**More about <name>**, when the administrator gave one) and the administrator's **How to get a key** text (written on the Products page in English, Galician and Spanish; only the visitor's language shows, else the English one, which is the default, else whichever was written; line breaks kept, `https://` addresses as links), then the application form when the product takes applications. Closed and without text, it says "Ask the seller of <name> for a licence key."; an inactive or unknown product reads "This product isn't available." Applications link to it from their key prompt (**How to get a key**, the client's `get_key_url()`) instead of carrying instructions of their own, so changing the text changes it for every installed copy at once.

The front page, the key page, the form and the status page are in English, Galician or Spanish: the first of them in the browser's languages, English otherwise; `?lang=en|gl|es` in the address forces one (a product can link to a fixed language), and the status link keeps it. Dates follow the language. What the administrator typed (names, descriptions, the How to get a key texts, a rejection's reason) is shown as typed. Adding a language is one file in `web/admin/src/apply/locales/`.

1. The administrator opens applications for a product (**Open** in its Getting a key column on the Products page). Closed is the default.
2. Someone applies with their name, email and an optional message: in the application (the client's `apply`), on the product's key page, or on the web form at `/apply` (with a product picker over the products that take applications). The web form shows Cloudflare Turnstile's check when the server has Turnstile keys.
3. They get a random secret: the application keeps it; the web form moves to the application's private page, `/apply/status#<secret>`, to bookmark.
4. On the **Applications** page the administrator approves it (the issue fields inline: the customer is the existing one with that email, or a new one from the name and email; optional expiry, notes and price, empty by default), which issues one licence, or rejects it with an optional reason the applicant is shown.
5. Once approved, the application asks (every 15 minutes while waiting) and activates the key by itself; the status page shows the key with **Copy**. A rejection shows the reason.

One application per address may wait for each product; each client address sends at most five an hour. Decided applications are kept as history until the administrator deletes them.

### Buying a key

Once a payment provider is configured (Stripe, always as the seller: Stripe Managed Payments) and a product **sells online** (it needs a price above 0), buyers can pay for its keys. The provider sells to the buyer and takes the money; Clavren never sees card data.

1. The product's key page shows **Buy a key — <price>** as its main action, above the application form (whose send button is then a normal one). It leads to the buy page, `/buy?product=<code>`: the number of keys (1 to 10, with − and +), the live total ("3 × 19,99 € = 59,97 €"), "Tax included", who sells and charges (the provider, whose name is on the receipt), and **Pay with card**. Clavren records a pending purchase at the product's current price, the browser keeps the purchase's random secret (`localStorage`), and the buyer goes to the provider's checkout page.
2. The buyer pays and the provider sends them back to `/buy/status?purchase=<purchase>`; the page takes the secret kept for that purchase and moves to `/buy/status#<secret>`, the address to bookmark (the provider never sees the secret).
3. The provider reports the payment: Clavren issues the keys, permanent licences at the agreed price, to the customer with the buyer's email (or a new one).
4. The purchase's page asks every 5 seconds for 2 minutes, then every minute, until it is paid: then it shows each key with **Copy** (and **Copy all**), and "Bookmark this page". An ended purchase reads "This purchase wasn't paid. Nothing was charged."; a refunded one says the money went back and its keys no longer work. The first answer with keys is audited. The pages are in English, Galician and Spanish, as the application pages.

A buyer whose address chose a language (`?lang=`) comes back from paying in that language: the browser keeps it beside the purchase's secret.

A checkout the buyer gives up on ends, reported by the provider or after 48 hours. Each client address starts at most ten purchases an hour.

The application can buy too, through the client crate (`Client::buy`): it opens the provider's checkout page in the browser and keeps the purchase's secret in its protected state; the browser page it returns to has no secret, so it says to go back to the application. The client asks at once, then every minute for the first 30 minutes, then every 15, activates the first key once paid, and gives the application every key once, to show for other computers. A purchase that ends or is refunded is forgotten; a purchase and a licence application never wait on one computer together.

### Activating

1. The customer installs the application and types the key.
2. The application creates a device key pair (protected by Windows), and sends the licence key and the device's public key to Clavren.
3. Clavren checks the key belongs to that product, isn't revoked or expired, and isn't in use on another computer. It records the activation and returns a signed token.
4. The application stores the token and works.

### Once a day

1. The application starts immediately if its stored token is valid (checked offline: signature, product, expiry, this device).
2. If its last successful check is more than 24 hours old (at start, or later while it keeps running), it asks Clavren to confirm in the background. Clavren checks the licence is still valid and returns a fresh token (valid for the product's offline days, or until the licence's expiry if sooner).
3. If Clavren says the licence was revoked, reset or has expired, the application locks with a clear message within seconds.
4. If Clavren can't be reached, nothing changes: the application keeps running on its token and tries again later.

### Moving to a new computer

1. The customer writes: "I have a new PC". The administrator finds them by name or email.
2. **Reset** on their licence. The old computer is locked at its next check; the same key now activates on the new computer.

### Revoking

**Revoke** on a licence (used or not) makes it permanently unusable. A computer using it locks at its next daily check (within about a day if it goes online); an offline one at the latest when its product's offline limit runs out (its token expires). The confirmation strip in the dashboard says this, with the product's limit.

### Changing the expiry

The administrator edits the expiry date in place (extend a school year, make it permanent, end it early). Online computers pick it up at their next check.

---

## 3. Concepts

- **Product**: an application that uses Clavren. It has a unique `code` (e.g. `avalio-lite`, used in tokens), made from the name when none is given, a name, a description, an active flag, whether it takes licence applications (off until the administrator opens them), the message template for issued keys, its offline limit (2 to 3,650 days, 30 by default; there is no unlimited), an optional price per key, an optional trial length, and what its public pages show: optional instructions on how to get a key (up to 2,000 characters), an optional logo (an SVG up to 64 KB) and an optional link to its page on the website (`https://` only). Deleting a product deletes all its licences and their history, and its applications; their computers lock at their next check. Deactivating keeps everything.
- **Licence application**: someone's request for a licence of a product that takes applications: name, email, optional message, where it came from (the application or the web form), when it arrived, and the decision: waiting, **approved** (with the licence it issued, and when the key was first collected) or **rejected** (with an optional reason for the applicant). The applicant holds a 256-bit secret; only its BLAKE3 hash is stored. An approval whose licence was revoked or deleted since reads as **withdrawn** to the applicant.
- **Customer**: who received a key: name, optional email, notes. Only the administrator sees it. One customer can have several licences.
- **Licence**: one key for one product, optionally for a customer, optionally with an expiry date, and what its key was charged (filled in from the product's price when issued, changeable; `0` is a key given for free, none is "not recorded"; a test licence never has one). Its state is **unused**, **redeemed** (in use on a computer) or **revoked**; the state is derived, never stored (section 7).
- **Test licence**: a licence for trying an application against the real server, not a sale. It works on **any number of computers at once**, its tokens say it is a test licence (the application may show so), and the Overview leaves it, its computers and its checks out. Every new product comes with one (the product's creation shows its key); more are issued with **Issue licences** by ticking **Test licences**. A licence is a test licence from issuing to deletion.
- **Trial**: the running time one computer has used of a product's trial, what it was given, and which installation holds it. The computer is known only by a hash made for that product. Kept until the product is deleted: deleting it would give that computer a new trial.
- **Activation**: one computer (Windows user account) a licence was bound to: its public key, name, platform, app version, when it was activated and last checked, and whether and why it was revoked. A licence has at most one active activation (a test licence any number); earlier ones stay as history.

---

## 4. Licence keys

Format: `BRN-7KPX-4M9D-QW2R-8NFC`: fixed prefix `BRN` and 16 Crockford Base32 characters in four groups. Alphabet `0123456789ABCDEFGHJKMNPQRSTVWXYZ` (no I, L, O, U). 16 characters carry 80 random bits, so guessing a key is infeasible; the prefix only identifies the format.

Generation, per key:
1. 10 random bytes from the operating system's cryptographic RNG.
2. Encode as 16 Crockford Base32 characters; add prefix and dashes.
3. Lookup hash: keyed BLAKE3 of the canonical key (prefix + 16 characters, uppercase, no dashes).
4. Encrypt the key with XChaCha20-Poly1305 (fresh 24-byte nonce; licence ID and product ID as additional authenticated data).
5. Store the lookup hash (unique) and the encrypted key. On a lookup-hash collision, generate again.

Normalization of a typed key: accept any letter case, ignore spaces and dashes, map the Crockford look-alikes `I`/`L` → `1` and `O` → `0`, then require the prefix and exactly 16 characters of the alphabet. The same function (in `clavren-protocol`) runs in the application, to reject a mistyped key before going online, and on the server.

The encrypted key is kept while the licence is unused or redeemed, so the administrator can show it again (e.g. after a reset, for a customer who lost it). Revoking deletes it; the lookup hash stays so the key can never be accepted again. Any licence can be deleted, with its activations; its key then reads as unknown and a computer using it locks at its next check.

---

## 5. The licence check, as the application sees it

The `clavren-client` crate does all of this for Rust applications; others follow the HTTP protocol in section 6.

### Device identity

- On first activation the client generates an Ed25519 key pair. The private key is protected with Windows DPAPI in **CurrentUser** scope and stored under the user's `%APPDATA%`, with the activation ID, the cached token and the latest time seen.
- A licence therefore belongs to one Windows user account on one PC. On a shared PC each account needs its own licence.
- An optional hardware fingerprint (hashed with BLAKE3 on the device; raw serial numbers never leave it) is sent for diagnostics only, never trusted as proof.
- Device storage is behind a trait so macOS Keychain and Linux secret storage can be added later.

### The trial

- **The computer's code** is a BLAKE3 hash (in key derivation mode) of the product code and the operating system's ID for the computer: on Windows its system ID when it comes from the security chip or the firmware, which outlives a new installation of Windows, and otherwise `MachineGuid`; on Linux `/etc/machine-id`. The ID never leaves the computer, the hash can't be turned back into it, and two products' codes for one computer can't be matched. Computers cloned from one disk image without `sysprep` may share an ID, and then a trial.
- **The installation's code** is 32 random bytes, made and saved in the protected state before the first request, so an answer lost on the way loses nothing. The server keeps its BLAKE3 hash. The computer's code is saved with it, and the trial goes on while either that ID or `MachineGuid` is still the same.
- **The client counts** the time with a clock that only measures how long the program runs, at most two minutes at a time, so sleep isn't counted and changing the system clock does nothing. It saves the count every minute with the next minute already charged, stops the trial when the count can't be saved, and gives the unused part back on an orderly stop: ending the program by force gains nothing.
- **The server gives the whole trial** at once, signed, to the first installation that asks on a computer, and counts all of it as used for any other: that is what makes deleting the data gain nothing. It believes the holder's count, up to what it was given, and never lets it go down. The client reports after every 15 minutes of use. When the product's trial was made longer since, another installation may take over, for the time added, once the holder used up its own or hasn't asked for 30 days.
- **A virtual machine** is recognised by its processor's hypervisor name and by the maker and model of its hardware. Windows running under its own hypervisor for protection isn't one. An unknown kind gets the benefit of the doubt.
- **Not covered**, as section 1 says of cracking: patching the application or building it from its source, restoring an old copy of the state file while staying offline, faking the computer's ID (switching its security chip off counts) or hiding that it is virtual, and another real computer.

### When the client checks

- **At start**: validate the cached token offline (signature with the embedded public key, `aud` = this product, not expired, the token's `dev` claim matches this device's key, no clock rollback). Valid → the application starts at once. If the last successful check is more than 24 hours old, check online in the background.
- **While running**: check online once 24 hours have passed since the last successful check. The interval is configurable in the client.
- **While an application waits**: without an activation but with a licence application sent, ask how it went every 15 minutes (configurable); once approved, activate its key.
- **During a trial**: report after 15 minutes of use, and when it ends; after that, or when the product has none, ask once a day. A trial that couldn't start is tried again every minute, because someone is waiting.
- **Always online first**: without a valid cached token (first activation, token expired, clock rolled back) the application checks at once, whatever the interval.
- **After a network failure**: retry with backoff (1, 5, 15, 60 minutes), never more often. A key typed, an application sent or a purchase started is looked at right away.
- Checks run off the UI thread; the application is never blocked waiting for the network.

### What the client reports

The application receives one typed outcome and shows its own translated message:

| Outcome | Meaning | Application does |
|---|---|---|
| `Licensed { licence_expires_at, offline_until, test }` | Valid | Runs. May show a notice when `offline_until` is under 5 days away ("connect to the internet to keep using…"), and that it runs on a test licence when `test` |
| `NeedsActivation` | No licence on this computer | Asks for a key |
| `InvalidKey` | Malformed, unknown, or for another product | Asks again |
| `AlreadyActivatedElsewhere` | Key in use on another computer | Shows the support contact (to ask for a reset) |
| `Revoked` | Licence revoked, or this computer was reset | Locks; shows the support contact |
| `Expired { at }` | Licence past its expiry date | Locks; shows the support contact |
| `ProductUnavailable` | Product deactivated | Locks |
| `NeedsCheck` | Token expired (the product's offline days without a check) or clock rolled back | Asks to connect to the internet |
| `RateLimited { retry_after }` | Too many attempts | Waits |
| `ApplicationPending` | A licence application from this computer waits | Says so; may offer to type a key instead |
| `ApplicationRejected { reason }` | It was rejected (or withdrawn); `reason` is the administrator's, for the applicant | Shows it; asks for a key or offers to apply again |
| `PurchasePending` | A purchase from this computer waits for its payment | Says so; may offer to set it aside |
| `PurchaseEnded` | It ended unpaid, or the money went back. Told once | Says so; asks for a key or offers to buy again |
| `Unreachable` | A key couldn't reach the server | Asks to connect and try again |
| `Trial { remaining, limit }` | No key, and the trial is running | Runs. Warns when 5 minutes are left. An application or purchase that waits meanwhile is told apart (`waiting()`) |
| `TrialNotStarted` | The server couldn't be asked about a trial yet, or the time used can't be saved | Asks to connect to start it, or for a key |
| `TrialEnded` | The trial is used up | Saves and locks; asks for a key |

The three trial outcomes only reach an application that opted in. How a purchase or an approved key ended (`PurchaseEnded`, say) also comes during a trial, once, and doesn't stop it: whether the application runs is always `may_run()`'s answer on `status()`. A refused licence (revoked, expired) never goes back to a trial.

`apply(applicant)` sends an application and answers `Sent`, `AlreadyPending` (that address has one waiting, or this computer does: nothing sent), `InvalidDetails`, `ProductUnavailable`, `AlreadyLicensed` (nothing sent), `RateLimited` or `Unreachable`. Sending one sets aside the licence the computer had (locked, or waiting for a check). `dismiss_application()` sets an application aside (back to `NeedsActivation`).

**Definitive** refusals (`Revoked`, `Expired`, `ProductUnavailable`, unknown activation) delete the cached token and lock immediately. **Temporary** failures (no network, timeout, server error, rate limit) change nothing while the token is valid.

### Clock rollback

The client keeps the latest system-clock time it has seen and, at each successful answer, the difference between the server's time (the signed token's `iat`, never the unsigned `server_time`) and its own; it judges the cached token by its clock plus that difference. If the system clock is ever more than 1 hour earlier than the latest time seen, or was set back more than 1 hour in all since the last successful check (small steps back add up, across restarts too), the cached token is treated as invalid until an online check succeeds. A wrong clock therefore works normally, and a clock set back before a check gains nothing.

### Never

The client never logs or displays the licence key, the token or the private key.

---

## 6. Public HTTP API (used by applications)

All under `/api/v1`, JSON over HTTPS. Every response includes `server_time`. Binary values are unpadded base64url; IDs are lowercase hyphenated UUIDs.

### `POST /api/v1/activations`

Request: `product` (code), `key`, `device_public_key` (32-byte raw Ed25519), `device_fingerprint` (optional), `device_name`, `platform`, `app_version`.

In one transaction: normalize the key, compute its lookup hash, find the licence and lock its row (`SELECT … FOR UPDATE`), check it belongs to that product, the product is active, the licence isn't revoked or expired and has no active activation (a test licence may have any number); create the activation.

- **201** `{ activation, token, token_expires_at, licence_expires_at, server_time }`.
- **Same device retrying** (the response was lost): if the active activation has this exact device public key, return it with a fresh token (200) instead of refusing.
- Errors: `invalid_key`, `already_activated`, `licence_revoked`, `licence_expired`, `product_unavailable`.

### `POST /api/v1/activations/{activation}/challenges`

Returns `{ challenge, nonce, expires_at }`: a random 32-byte nonce valid for 2 minutes. Only its BLAKE3 hash is stored. A challenge proves the request comes from the device holding the private key, without depending on the device's clock (school PCs often have the wrong time).

### `POST /api/v1/activations/{activation}/checks`

Request: `challenge`, `nonce` (as the challenge gave it), `signature`, `app_version`. The signature is Ed25519 over the UTF-8 bytes of:

```
clavren-check-v1
<activation id>
<challenge id>
<nonce>
```

(lines joined with `\n`, no trailing newline). Clavren verifies the signature with the stored device public key, consumes the challenge atomically (a challenge works once), checks the activation isn't revoked, the licence isn't revoked or expired, and the product is active; updates `last_checked_at` and `app_version`.

- **200** `{ token, token_expires_at, licence_expires_at, server_time }`.
- Errors: `activation_revoked` (reset or revoked), `licence_revoked`, `licence_expired`, `product_unavailable`, `challenge_invalid`.

### `GET /api/v1/applications/form`

`{ products: [{ code, name, description }], turnstile_site_key, server_time }`: the active products that take applications, by name, and the Turnstile site key (`null` without one).

### `GET /api/v1/applications/products`

`{ products: [{ code, name, description, price, logo_url }], server_time }`: what the front page lists, the active products that take applications or can be bought online now, by name. `price` and `logo_url` are `null` without one. No rate limit.

### `GET /api/v1/applications/products/{code}/logo`

An active product's logo, `image/svg+xml`, cached for a day (`logo_url` carries a version, so a new logo has a new address). An SVG can carry scripts: the pages show it only through `<img>`, and the answer has a `Content-Security-Policy` that lets nothing run or load. 404 `not_found` without a logo, or for an inactive or unknown product.

### `GET /api/v1/applications/products/{code}`

A product's key page: `{ code, name, description, key_instructions, key_instructions_gl, key_instructions_es, accepts_applications, price, sells_online, logo_url, website_url, trial_minutes, server_time }`, for an active product; `price` is `{ amount, currency }` or `null`, and `sells_online` is true while the product sells online and a payment provider takes cards (the buy page uses the same answer). An inactive or unknown code is **404** `product_unavailable`, the same for both. No rate limit (one indexed read, no secrets).

### `POST /api/v1/applications`

Request: `product` (code), `name` (up to 200), `email`, `message` (optional, up to 2,000), `source` (`app`, the default, or `web`), `turnstile_token` (the web form's, required from `web` when the server has Turnstile keys). The product must be active and take applications.

- **201** `{ application, secret, server_time }`: `secret` is 32 random bytes, shown this once; the server keeps its BLAKE3 hash.
- Errors: `invalid_request`, `product_unavailable`, `application_pending` (409: this address already has one waiting for this product), `human_check_failed` (403). A Turnstile check that can't run (Cloudflare unreachable, a wrong secret) is `internal_error`, logged.

### `POST /api/v1/applications/status`

Request: `secret`. **200** `{ application, product, status, created_at, decided_at, reason, key, licence_expires_at, server_time }`; `status` is `pending`, `approved` (`key` is the licence key while the licence has one), `rejected` (`reason`, when given) or `withdrawn` (approved, but the licence was revoked or deleted since). The first answer with the key is audited. Error: `application_unknown` (404: wrong secret, or deleted).

### `POST /api/v1/trials`

Request: `product` (code), `computer` (its code, 32 bytes), `installation` (its code, 32 bytes), `used_seconds`. In one transaction, with the computer's row locked: the first installation to ask is given the product's whole trial. From then on its count is believed, up to what it was given, and never goes down; for another installation, everything given counts as used, and the first one's trial stays as it was. Another takes the trial over only when the product's was made longer since and the first used up its own or hasn't asked for 30 days.

- **200** `{ grant, used_seconds, limit_seconds, server_time }`. `grant` is a token like the activation token, with `typ` `clavren-trial+jwt` so that neither can pass for the other, and claims `iss`, `aud`, `cmp` (the computer), `used`, `limit`, `iat`, `jti`. It doesn't expire: it bounds the time used, not the date.
- Errors: `trial_unavailable` (403: the product has none), `product_unavailable`, `invalid_request`.

### `POST /api/v1/purchases`

Request: `product` (code), `quantity` (1 to 10, default 1), `method` (default `card`). The product must be active and sell online, and a configured provider must take the method.

- **201** `{ purchase, secret, checkout_url, server_time }`: the buyer pays at `checkout_url`; `secret` is 32 random bytes, shown this once; the server keeps its BLAKE3 hash.
- Errors: `invalid_request` (quantity outside 1 to 10), `product_unavailable` (404: unknown, inactive, not selling online, or a method no provider takes; the same for all), `payments_unavailable` (503: the provider couldn't open a checkout; the purchase ends and the log says why).

### `POST /api/v1/purchases/status`

Request: `secret`. **200** `{ purchase, product, status, quantity, unit_price: { amount, currency }, created_at, paid_at, keys, server_time }`; `status` is `pending`, `paid` (`keys` are the licence keys still valid: revoked or deleted ones are left out) `ended` (abandoned or expired unpaid) or `refunded` (all the money went back: its keys were revoked); `product` is `null` once the product was deleted. The first answer with keys is audited. Error: `purchase_unknown` (404: wrong secret).

### `POST /api/v1/payments/stripe`

Where Stripe reports, configured with both `CLAVREN_STRIPE_*` secrets (404 without them). Only a body whose `Stripe-Signature` (HMAC-SHA-256, five minutes' tolerance) matches is read.

- A paid checkout issues the keys; one completed but not paid yet waits for the later report. An expired checkout or a failed late payment ends the purchase.
- A refund counts by the share of the charge that went back, because the buyer may have paid in another currency. An inquiry isn't a dispute.
- Reports about payments that aren't Clavren's are accepted and ignored; one that may still apply later is refused, so Stripe sends it again. A dispute can come before its payment and doesn't name the purchase, so one of an unknown payment is refused during its first hour.

### Activation token

A JWT signed with Ed25519 (EdDSA), header `kid`. Claims: `iss` (public service URL), `aud` (product code), `sub` (licence ID), `act` (activation ID), `dev` (BLAKE3 of the device public key, base64url), `lic_exp` (licence expiry, if any), `test` (`true` for a test licence, absent otherwise), `iat`, `exp`, `jti`. `exp` = `min(now + the product's offline days, licence expiry)`; each product sets its offline days (2 to 3,650), and new products start at `CLAVREN_TOKEN_DAYS` (30).

Applications embed a **list** of trusted public keys by `kid`. Each signing key is derived from the master key with a versioned context (`v1`, `v2`…). Rotation: ship application versions that trust both keys, then switch the server with `CLAVREN_SIGNING_KEY_VERSION` once old versions are retired.

### Errors

Every error is `{ "error": "<code>", "message": "<English, for logs>" }`; 429 adds `Retry-After`. A method an address doesn't take is `method_not_allowed` (405) and a request cut off after 30 seconds `request_timeout` (408), in the same shape. Codes: `invalid_key`, `already_activated`, `licence_revoked`, `licence_expired`, `product_unavailable`, `activation_revoked`, `challenge_invalid`, `application_pending`, `application_unknown`, `human_check_failed`, `purchase_unknown`, `payments_unavailable`, `trial_unavailable`, `rate_limited`, `invalid_request`, `internal_error`. An unknown key and a key for another product share `invalid_key`, so the server never reveals that a key exists for another product. Other refusals say why, because "already in use" is exactly when the customer needs to ask for a reset, and 80-bit keys with rate limits make guessing pointless.

### Limits

- Rate limits per client IP: activations 10/hour; challenges and checks 120/hour; applications sent 5/hour (refused ones count too); application status questions 120/hour; purchases started 10/hour (refused ones count too); purchase status questions 120/hour; trial questions 240/hour and new trials 40/hour (a classroom behind one address). Per activation: 30 checks/hour. Counted in memory (single instance).
- Request bodies up to 16 KiB; text fields up to 200 characters, an application's message up to 2,000.
- No CORS (desktop applications don't need it).

`docs/api.md` documents every endpoint with examples, and **test vectors** for key normalization, the signed check message and the device fingerprint, so a client in another language can be verified against them.

---

## 7. Data model (PostgreSQL)

SQL migrations embedded in the binary and run at startup. All timestamps `TIMESTAMPTZ` in UTC. Every table is in BCNF; the check per table is in `docs/design-decisions.md`.

### `products`
`id` UUID PK · `code` text unique (immutable once it has licences or trials, because every copy in use carries it) · `name` · `description` nullable · `message_template` text (placeholders `{customer_name}`, `{product_name}`, `{key}`) · `is_active` boolean · `accepts_applications` boolean (false by default) · `key_instructions`, `key_instructions_gl` and `key_instructions_es` text nullable (up to 2,000 characters each: the default, English; Galician; Spanish) · `logo_svg` text nullable (up to 64 KiB) · `website_url` text nullable (`https://`, up to 500 characters) · `offline_days` integer 2 to 3,650 (30 by default: how long its tokens last) · `price_amount` bigint nullable and `price_currency` text nullable (both or neither: the price per key in minor units, 0 to 99,999,999, and an ISO 4217 code) · `sells_online` boolean (false by default; only with a price above 0, and turned on only while a payment provider is configured) · `trial_minutes` integer nullable, 1 to 60,000 (NULL: no trial) · `created_at` · `updated_at`.

### `customers`
`id` UUID PK · `name` text · `email` nullable text, unique case-insensitively when present · `notes` nullable · `created_at` · `updated_at`.

Deleting a customer erases their personal data: their licences keep working and lose the link (`customer_id` set to NULL). Audit entries reference customers by ID only, never by name or email, so deletion really removes them.

### `licenses`
`id` UUID PK · `product_id` FK · `customer_id` nullable FK · `key_lookup` BYTEA unique (keyed BLAKE3) · `created_at` · `expires_at` nullable (NULL = permanent) · `revoked_at` nullable · `revocation_reason` nullable · `internal_notes` nullable · `is_test` boolean (never changes once issued) · `price_amount` and `price_currency` as on `products` (what this key was charged; never on a test licence) · `purchase_id` nullable FK (the purchase that paid for it; NULL once that purchase is gone, which never happens today).

There is no stored state and no redemption time; both would copy facts held elsewhere. The view `license_states` derives the state: **revoked** if `revoked_at` is set, else **redeemed** if it has an activation with `revoked_at IS NULL`, else **unused**. The redemption time is that activation's `activated_at` (the latest one's, for a test licence on several computers), and `active_computers` counts them.

### `license_applications`
`id` UUID PK · `product_id` FK (deleted with the product) · `name` · `email` · `message` nullable · `source` (`app` or `web`) · `secret_hash` BYTEA unique (BLAKE3 of the secret) · `created_at` · `decided_at` nullable · `decision` nullable (`approved` or `rejected`, set with `decided_at`) · `license_id` nullable unique FK (only when approved; NULL once that licence is deleted) · `rejection_reason` nullable (only when rejected) · `key_collected_at` nullable (only when approved).

One waiting application per product and email, ignoring case (a partial unique index). Deleting a customer deletes the applications whose licence is theirs and the ones sent from their email address (waiting ones too), so their name and email go too. Decided applications are kept as history until the administrator deletes them.

### `purchases`
`id` UUID PK · `product_id` nullable FK (NULL once the product is deleted: payment records outlive products) · `quantity` 1 to 10 · `unit_amount` (1 to 99,999,999) and `currency`: the price per key the buyer agreed to, a fact of the sale · `method` (`card`…) and `provider` (which payment provider took it) · `checkout_ref` and `payment_ref` nullable (the provider's references; one payment is one purchase) · `secret_hash` BYTEA unique (BLAKE3 of the buyer's secret) · `customer_id` nullable FK (who the keys went to once paid; NULL once that customer is deleted) · `created_at` · `paid_at` nullable · `ended_at` nullable (abandoned or expired unpaid) · `keys_collected_at` nullable (only once paid) · `refunded_amount` (0 to quantity × `unit_amount`: the total the provider refunded so far) and `refunded_at` (when it last grew; set exactly when the amount is above 0) · `disputed_at` nullable (an open or lost dispute; a won one clears it) and `dispute_lost_at` nullable (needs `disputed_at`); all four only once paid.

No buyer name or email is stored here: they live on the customer, so deleting the customer erases them. A paid purchase issues `quantity` permanent licences at the agreed price to the customer with the buyer's email (ignoring case), or a new one, even if the product was made inactive since; one whose product was deleted is recorded paid with no licences, logged for a refund. A payment reported twice issues once, and one reported after the purchase ended still issues. Refunds and disputes are made at the provider, which reports them: when all the money goes back (a full refund, or a lost dispute) the purchase's licences still working are revoked with the reason "Refunded" or "Dispute lost", by the system (audited without an admin), and the buyer's page says the money went back; a partial refund or an open dispute revokes nothing. A repeated report, or a refund total lower than the one known, changes nothing, nor does a report that a dispute is open from before it was won; a lost dispute is final.

### `trials`
`product_id` FK (deleted with the product) and `computer_hash` BYTEA (32 bytes), together the PK · `installation_hash` BYTEA (32 bytes): the installation that holds the trial · `used_seconds` BIGINT · `granted_seconds` BIGINT (the most it was ever given, at least `used_seconds`) · `started_at` · `last_asked_at`. What is left isn't stored: it follows from the product's trial length, which can change. Trials aren't audited (no administrator acts) and the log names no computer.

### `license_key_secrets`
`license_id` UUID PK/FK · `ciphertext` · `nonce` · `encryption_version` (1 for every key so far; written so that keys encrypted another way later can be told from these, and not read until then). Deleted when the licence is revoked.

### `activations`
`id` UUID PK · `license_id` FK · `device_public_key` BYTEA · `device_fingerprint_hash` nullable BYTEA · `device_name` · `platform` · `app_version` (last reported) · `activated_at` · `last_checked_at` nullable · `revoked_at` nullable · `revocation_reason` nullable (`reset` or `licence_revoked`).

A trigger keeps at most one active activation per licence, except test licences (it locks the licence row, as activating does); revoked ones stay as history.

### `verification_challenges`
`id` UUID PK · `activation_id` FK · `nonce_hash` BYTEA · `created_at` · `expires_at` · `consumed_at` nullable.

### `admin_users`
`id` UUID PK · `username` unique · `password_hash` (Argon2id) · `totp_secret_ciphertext`, `totp_secret_nonce` (encrypted under their own derived key, admin ID as additional data) · `totp_last_used_step` nullable BIGINT · `created_at` · `last_login_at` nullable · `disabled_at` nullable.

### `admin_recovery_codes`
`id` UUID PK · `admin_user_id` FK · `code_hash` (BLAKE3; codes are 128-bit random) · `used_at` nullable.

### `admin_sessions`
`id` UUID PK · `admin_user_id` FK · `token_hash` BYTEA unique (BLAKE3) · `created_at` · `last_seen_at` · `expires_at` · `revoked_at` nullable · `device_id` nullable: the paired device that opened it (with the admin, a foreign key: a device's session is its own admin's, and goes with the device). Raw session tokens are never stored.

### `admin_devices`
`id` UUID PK · `admin_user_id` FK · `name` · `platform` · `public_key` BYTEA (DER SubjectPublicKeyInfo, which also names its algorithm: ECDSA P-256 or RSA 2048) · `alert_token_hash` BYTEA unique (BLAKE3) · `created_at` · `last_used_at` nullable (last sign-in).

### `admin_api_tokens`
`id` UUID PK · `admin_user_id` FK · `name` · `token_hash` BYTEA unique (BLAKE3) · `reads_personal_data` boolean · `makes_changes` boolean, only with `reads_personal_data` · `created_at` · `last_used_at` nullable (last request, to the minute).

### `admin_device_invites`
`admin_user_id` UUID PK/FK: one live invite per admin · `code_hash` BYTEA unique (BLAKE3; codes are 128-bit random) · `expires_at`.

### `admin_device_challenges`
`challenge_hash` BYTEA PK (BLAKE3) · `device_id` UUID, the ID asked for, which may not exist · `expires_at`.

### `admin_preferences`
`admin_user_id` UUID PK/FK · `preferences` JSONB (theme, per-table filters, search, sort, page size, visible columns, last page), validated against a versioned schema; never contains a licence key (a search or filter that reads as one is refused), while a remembered search may name a customer · `updated_at`.

### `audit_logs`
`id` UUID PK · `admin_user_id` nullable FK · `action` · `entity_id` nullable UUID · `metadata` JSONB · `ip_address` nullable INET · `created_at`. The kind of record an entry is about (`entity_type` in the API) isn't stored: each action is always about the same kind (`licence.issued` a licence, `check.refused` an activation), so it is worked out from the action in one place in the code; an action the running version doesn't know reads as `unknown`.

Recorded: licences issued, key revealed, copied as message or exported, licence edited (the names of the fields changed), reset, revoked, deleted (with the state it was in), activation created, refused checks (revoked, expired, unavailable), product and customer changes, licence applications (received, approved, rejected, deleted, key collected), purchases (started, paid, which also records each licence issued with no admin, ended, keys collected), admin login, failed login, logout, password and TOTP changes, devices (invited, paired, renamed, removed, refused), API tokens (made, revoked). Successful checks are not audited (they update `last_checked_at`). Kept indefinitely. A change made through an API token also records the token's name. Never contains keys, passwords, the text of a token, or customer names and emails.

### `backup_runs`
`id` UUID PK · `finished_at` · `archive_name` · `size_bytes` BIGINT.

### `check_counts`
`hour` TIMESTAMPTZ PK (a whole hour) · `checks` BIGINT (> 0): successful checks in that hour, for the Overview (test licences' checks aren't counted). One row per hour, not per check.

### Housekeeping
An hourly background task deletes used or expired challenges, expired invites of devices, expired or revoked sessions, and check counts older than 30 days, and ends purchases still unpaid 48 hours after they started. Licence applications and purchases are never deleted: they are history.

---

## 8. Admin dashboard

A polished, responsive web application (React, TypeScript, Vite) embedded in the server binary, for administrators only, under `/admin`; its addresses from before it moved there (`/licences`, `/products`…) redirect. English only (the public application pages are translated: section 2).

### Interaction rules (every page)

- **Inline editing**: click a value (product name, description, message template, customer name, email, notes, licence expiry, price, notes and revocation reason), edit, Enter or leaving the field saves, Escape cancels. A licence's customer is edited in place too, with **Save**: it is a picker (an existing customer, or a new name and email), so there is no single value to save on Enter. An edit that changes nothing sends nothing. No edit dialogs or edit pages.
- **Inline creation**: a new product or customer is a new editable row at the top of its table; a new customer can also be typed straight into the **Issue licences** panel.
- **No modal dialogs**: a destructive action (revoke, reset, deactivate, delete licence, delete product, delete customer) turns its button into an inline confirmation strip: what will happen in plain words, an optional reason, a red **Confirm** and **Cancel**. Escape cancels; the strip opens with the keyboard on its reason or on **Cancel**, never on **Confirm**, and closing it (or an inline editor) gives the keyboard its place back. Deleting a product that has licences also needs its code typed before **Confirm** is enabled.
- **Disabled actions look disabled**: dimmed background and label, with a tooltip saying why (e.g. Reset on a licence that isn't in use).
- **One primary action per page**, large and on its own line (e.g. **Issue licences**); secondary actions smaller.
- **Everything is remembered**: theme, filters, search, sort, page size, visible columns, last page and the **Issue licences** panel's draft (product, quantity, expiry, the customer by ID only and the notes, until the keys are issued; a past expiry is dropped) are saved in `admin_preferences` and restored at the next login, on any browser. Deleting a customer removes them from every admin's draft. Defaults (theme follows the system) apply until the admin picks something.
- **Selection and bulk actions**: row checkboxes and "select all matching the filter"; bulk actions use bulk endpoints.
- **Never frozen, never silent**: requests run in the background with a visible loading state; errors are shown in plain English with what to do. Raw codes, HTTP statuses and stack traces never reach the screen. A settings change that couldn't be saved because the session ended is retried at the next sign-in in that tab, which says "Your last settings change wasn't saved" if it fails again; one still waiting when the tab closes is sent as the page goes away.
- **Light and dark themes**, switched with an icon button in the header that cycles System, Light and Dark.

### Pages

- **Overview**: products, licences by state, what keys were charged less the money that went back (last 30 days and in total, one figure per currency; how many keys have no recorded price; deleted licences aren't counted), active computers, computers that checked in and checks made in the last 24 hours (all without test licences, which the page says), last successful backup (warning if over 48 hours old), and the server: its version, the last check for a newer release (or why it failed) and **Check now**.
- **Every page**: when a newer release is out, a notice with the version, **What's new** (the release page) and **Update to X.Y.Z**, which turns into an inline confirmation (with "Update without a backup" to tick when the backup drive isn't mounted), then shows the update's progress and, after the dashboard reloads itself, "Updated to X.Y.Z".
- **Licences**: table with key (hidden, **Reveal** / **Copy**), product, customer, state, issued, redeemed, last check, expiry, price (an optional column, hidden by default; read-only on test licences) and notes (inline; revocation reason inline on revoked licences); the product, key, state and the issued, redeemed and last-check dates are read-only. Search by key (normalized and looked up by hash), customer name or email, licence ID. Filters by product, state, expiry (permanent, expiring within 30 days, expired), kind (test licences), each of which can also exclude ("Except revoked"), plus a hide box for key, customer or licence ID. Test licences carry a **Test** badge. Primary action **Issue licences**: inline panel with product, customer (picked from a searchable list of every customer, or typed as a new one), quantity (up to 1,000), optional expiry and notes, **Price per key** (filled in from the product, changeable, empty for none; empty and off while **Test licences** is ticked), and a **Test licences** tick (never remembered: a tick left from last time would issue free keys by mistake); the new keys appear there, already on the clipboard, with **Copy key(s)** (and **Copy** per key when there are several), **Copy message** (one customer) and **Download CSV**. Bulk: set customer, edit expiry, edit notes, edit price (test licences keep none, and the result says how many), edit reason, export CSV, revoke, delete (with the server's count of what goes).
- **Licence detail**: all fields (a test licence also how many computers it is on), Reveal/Copy, **Copy message**, Reset (only when in use; every computer of a test licence), Revoke (unless revoked), Delete (any state), and the activation history (every computer it was on, with reasons).
- **Customers**: table (inline editing and creation), search by name or email, each with their licences; delete with inline confirmation ("their licences keep working; their name and email are erased").
- **Applications**: table of licence applications, newest first: received, applicant (name and email), product, message, from (application or web form), state (waiting, approved, rejected) and outcome (the licence and whether its key was collected, or the reason); filters by state (waiting by default) and product, search by name or email. **Approve** unfolds the issue fields below the row (customer prefilled: the existing customer with that email, or a new one from the name and email; expiry; notes); **Reject** and **Delete** turn into inline confirmation strips (Reject with a reason for the applicant). Bulk: reject or delete a selection, or every application matching the filter. The Overview says when applications are waiting, with a link here.
- **Products**: table (inline editing and creation, the code made from the name when left empty; a new product's test licence key is shown with **Copy key** until the page is left), activate/deactivate (inline confirmation warning that every computer of that product locks at its next check), a **How to get a key** column (one multi-line text each in English, Galician and Spanish, up to 2,000 characters, shown on the product's key page), a **Logo and website** column (the logo added from an SVG file, replaced or removed in place; a file a browser can't show is refused; the website's `https://` address edited in place), a **Price** column (per key, edited in place: an amount typed as `19.99` or `19,99` and a currency, preselected from `CLAVREN_CURRENCY`; empty for none), an **Offline** column (days its applications work without a check, 2 to 3,650, edited in place; fewer days asks first in an inline strip, more days saves at once), a **Trial** column (running time without a key, typed as `2 h`, `90 min` or `1 h 30 min`, empty for none; a shorter or removed trial asks first in an inline strip), a **Getting a key** column: open or close licence applications with **Copy key page link** (open or closed), and **Sell online** / **Stop selling** with **Copy buy link** while it sells (Sell online is dimmed, with the reason, until a payment provider is set up, the price is above 0 and the product is active; Stop selling asks first in an inline strip), delete with its licences (the strip shows how many and how many are in use), link to its licences.
- **Activations**: table of computers: product, licence (with a **Test** badge), customer, device name, platform, app version, activated, last check, state; filters by state, product and kind. Revoking an activation here ends that computer's activation: the same as resetting its licence, except that a test licence's other computers go on.
- **Purchases**: every purchase of keys online, newest first: started, state (pending, paid, ended; "Paid, no keys" flags a purchase paid after its product was deleted, to refund at the provider; "Partly refunded" with the amount, "Refunded", "Disputed" and "Dispute lost" show what came back), product, customer (once paid), keys, price per key, total, a link to each key's licence and whether the buyer collected them, and the provider with its payment reference; filter by state and search by the customer's name or email, both remembered. Read only. Every column but Started and State can be hidden. A licence bought online says **Bought online** on its page, linking here.
- **Audit log**: who did what, when, from which IP; filters by action, admin, entity, date. A change made through an API token shows its admin "through" the token's name. An entry without an admin names who acted, by its action: the application, someone signing in, the applicant, the buyer, the payment provider, Clavren or the payment provider (a purchase that ended unpaid), or `clavren-admin` for what the command-line tool does; an action it doesn't know reads "Not an admin".
- **Account**: change password, re-enrol TOTP, regenerate recovery codes, sign out everywhere else; **Devices**: the paired devices (name, edited in place, platform, paired on, last used), **Remove** with an inline confirmation, and **Pair a device**, which asks for the password and an authenticator code and then shows a QR code, the address and a code to type, until a device has paired or the code expires; **API tokens**: the tokens (name, whether it makes changes and sees personal data, made on, last used), **Revoke** with an inline confirmation, and **Make a token**, which asks for a name, whether it may see personal data and whether it may make changes (no by default; the second brings the first), the password and an authenticator code, and then shows the token once; and, last, **About**: Clavren and what it is, the version and whether it is an installed release or built from source, the author, Breren with its logo (linking to breren.com), the licence, and links to the source, releases, changelog and issue tracker, and **Third-party licences**, a text file the server carries with the licences of the dashboard's npm packages and the server's crates (each opens in a new tab). The Account page is the dashboard's settings, so About lives there rather than on a page of its own. Both binaries answer `--version` with `Clavren X.Y.Z`.

### Keys in the browser

Responses containing a plaintext key carry `Cache-Control: no-store`. Keys are never written to browser storage, preferences, analytics or logs, and a revealed key is hidden again when the admin leaves the page. Reveal, copy-message and export are audited.

CSV export columns: `licence_id, product_code, customer_name, customer_email, key, state, issued_at, expires_at, notes, test, price, currency` (`price` as a decimal with the currency's digits, e.g. `19.99`; both empty when none). Cells starting with `=`, `+`, `-`, `@`, tab or carriage return are prefixed with `'` so spreadsheets don't run them as formulas.

---

## 9. Admin API

Under `/api/admin`, authenticated by session cookie plus CSRF header; same-origin only in a browser. The native admin app uses the same API with a session its paired device opens, and reads its background alerts with a token that opens nothing else. An API token reads the overview, products, licences, activations, applications, purchases and customers, and, when made to, changes all of them but the overview and purchases (section 10). Every endpoint is documented in [api.md](api.md).

- **Expand**: related entities are IDs by default and full objects with `?expand=<field>` (repeatable). No `*_id` fields and no copied convenience fields. Licence: `product`, `customer`, `active_activation`. Activation: `licence`. Audit entry: `admin_user`. Expanding a page runs one query per field, never one per row.
- **Pagination** on every list (cursor-based, page size up to 100).
- **Bulk endpoints**: issue N licences (one multi-row insert), revoke a selection, edit expiry and/or notes of a selection, export a selection or the current filter. Up to 1,000 IDs, one transaction, all-or-nothing with an error naming the IDs that blocked it, one audit entry per item.
- Resources: products, customers, licences (+ reveal, message, reset, revoke), activations (+ revoke), licence applications (+ approve, reject, bulk reject and delete), audit log, overview stats, backup status, updates (status, check now, install), session (login, logout, logout others), account (password, TOTP, recovery codes), devices (invite, pair, challenge, session, list, rename, remove, alerts), API tokens (make, list, revoke, current), preferences.

---

## 10. Administrator security

- No registration. Admins are created with `clavren-admin create-admin`.
- **Password + TOTP** at every login from a browser: Argon2id password; TOTP per RFC 6238 (SHA-1, 6 digits, 30 s, ±1 step); a code can't be reused (`totp_last_used_step`). `create-admin` shows the TOTP QR code in the terminal and 10 one-time recovery codes, and needs a valid code before saving the account. The login failure message never says which factor was wrong.
- **Sessions**: 256-bit random token in an `HttpOnly`, `Secure`, `SameSite=Strict` cookie; only its BLAKE3 hash is stored; expires after 12 hours idle or 7 days; revocable. CSRF token required on every state-changing request.
- **Paired devices**: the native admin app signs in with a key its device keeps in secure hardware and uses only after a fingerprint, face or PIN. Pairing needs a one-time code (10 minutes), which the dashboard gives for the password and a second factor; a device can't invite another, nor change the password, recovery codes or authenticator app. Signing in is signing a one-time challenge (2 minutes) together with the server's own public host, so another server can't pass a challenge on; an unknown device gets a challenge too. A device's session ends after 15 minutes idle or 12 hours. Its alert token, kept as a hash, reads counts of what waits (never a name, an email or a key) and opens nothing else. Removing the device ends its sessions, key and token at once; resetting or disabling the admin removes all of theirs. All of it is audited.
- **API tokens**: a program of the admin's, such as `clavren-mcp` (section 14), uses the server with a token of 256 random bits, shown once and kept as a BLAKE3 hash. Making one needs a password sign-in, the password again and a second factor. A token opens only the endpoints that take one; every other, and every one added later, refuses it. By default it only reads and never sees a licence key. One made to make changes also changes products, licences, customers, activations and applications and gets keys, and always sees personal data; none opens the admin's account, devices, tokens or the server's updates. `clavren-mcp` has Claude Code ask the user before every change, and hands keys to the user on the clipboard or in a file, so Claude sees one only when the user asks for it in the chat. Unless it was made to see personal data it gets no name, email, message, note, reason or computer's name, can't search by them, and can't read customers. It has no end date: the Account page shows when each was last used, and revoking one, or resetting or disabling the admin, ends it at once. Making and revoking are audited, and what one changes is audited as the admin's with the token's name.
- **Login rate limit**: 5 failures per 15 minutes per IP and per username; a device's refused pairings and sign-ins count towards the IP's.
- **Account changes** (password, recovery codes, authenticator app) ask for the password again; new recovery codes also need the second factor, and a new authenticator needs a code from it. Wrong passwords there count towards the login rate limit, so a stolen session can't be used to guess the password. Changing the password signs out every other session.
- **CLI** (`clavren-admin`, run on the Pi as the `clavren` user): `create-admin`, `reset-password <user>` (also re-enrols TOTP, revokes sessions and API tokens and removes paired devices), `disable-admin` / `enable-admin`, `list-admins`, `show-public-key` (the token-signing key in use and the next one). Changing the signing key is the `CLAVREN_SIGNING_KEY_VERSION` setting, switched once every application in use trusts the next key.

---

## 11. Keys and secrets on the server

- **Master key**: 256 random bits, created on first start in the data directory (`/var/lib/clavren/master.key`, mode `0600`, directory `0700`, owned by `clavren`). Never in the repository, a release package or a log.
- If `master.key` is missing but the database has licences or admin accounts (their keys and TOTP secrets depend on it), Clavren **refuses to start** with a clear message. It never creates a replacement in that situation.
- **Subkeys** derived with `blake3::derive_key`, one fixed versioned context each: licence encryption, licence lookup, token signing (`v1`, `v2`… for rotation), TOTP secret encryption.
- **Hashes are BLAKE3**, except Argon2id for passwords, HMAC-SHA-1 inside TOTP, SHA-512 inside Ed25519, HMAC-SHA-256 on Stripe's reports and SHA-256 inside a paired device's signatures (each required by its standard or service).
- Use established crates (`blake3`, `chacha20poly1305`, `ed25519-dalek`, `argon2`, `rand`/OS RNG); no hand-written cryptography.

---

## 12. Server behaviour

- **Logging**: `tracing`, one target per module (`clavren::licences`…), level from `CLAVREN_LOG` (default `info`, with PostgreSQL's routine notices from `warn` up), to stdout and the systemd journal, with a request ID per HTTP request. `info` for every successful operation and background task start/finish; `warn` for expected refusals (invalid key, already activated, failed login, rate limit); `error` for unexpected failures with the error chain. Never logged: keys, passwords, tokens, the master key, private keys, customer names or emails. Request bodies are never logged.
- **No silent failures**: every error is returned, logged, or both.
- **Graceful shutdown** on SIGTERM/SIGINT: stop accepting connections, finish in-flight requests (with a timeout), stop background tasks, close the database pool.
- **Concurrency**: independent startup steps (loading the master key, connecting to the database) run in parallel; a batch inserts in one statement; list expansion is one query per field.
- **Client IP**: forwarded headers are trusted only from configured proxies; behind Cloudflare Tunnel the header is `CF-Connecting-IP` (configurable). Otherwise every request would look like it came from `cloudflared`, and one customer could rate-limit everyone.
- **Health**: `/health/live` (process up) and `/health/ready` (database reachable), revealing nothing else.
- **Configuration** by environment variables (`/etc/clavren/clavren.env`): database URL, listen address (localhost by default), data directory, public service URL, the offline limit new products start with, the currency prices start in, the sign-in limits, session lifetimes, trusted proxies and header, backup directory and retention, and the web application form's Cloudflare Turnstile site key and secret (both or neither; without them the form has no human check), and Stripe's secret key and webhook secret (both or neither; without them nothing sells online).

---

## 13. Deployment (Raspberry Pi 5, no Docker)

- Raspberry Pi OS 64-bit. **PostgreSQL 17 on the same Pi**, from `apt`, listening on localhost only, with a dedicated `clavren` role and database.
- Clavren is one `aarch64` binary with the dashboard embedded, plus `clavren-admin`. Migrations run at startup.
- `clavren` system user without a login shell; `clavren.service` (systemd) runs as it with `NoNewPrivileges`, `ProtectSystem=strict`, `ProtectHome`, `PrivateTmp`, `ReadWritePaths=/var/lib/clavren`, restart on failure.
- `cloudflared` exposes Clavren over HTTPS; Clavren itself listens on localhost. Nothing in Clavren depends on Cloudflare.
- **Upgrade**: replace the binary, restart; keep the previous binary to roll back, and a fresh backup before every upgrade. From the dashboard: the server only writes request files in `/var/lib/clavren/updates`; `clavren-update-check` (clavren user, timer every 6 hours and on request) finds new releases on GitHub and GitLab at once (`CLAVREN_UPDATE_SOURCE`, `CLAVREN_UPDATE_SOURCE_GITLAB`; `off` to stop; the newer wins, a failing forge is skipped), and the root `clavren-update` (on request, through a path unit) re-checks the request and the forges, checks the release's minisign signature against Clavren's two release keys before downloading the bundle, verifies the bundle against the signed BLAKE3 hash and runs its `install.sh`. A release without a valid signature is never offered (design-decisions.md, Signed releases). Requests are audited as `server.update_requested`.

### Backups

The database and `master.key` are useless without each other, and losing either breaks every customer's licence.

- `clavren-backup.timer` runs nightly (`Persistent=true`, so a missed run happens at next boot).
- It writes one archive with a `pg_dump` (custom format) and `master.key`, plus its BLAKE3 checksum, to a directory **off the SD card** (USB drive or network share). It refuses to run if that directory isn't mounted, so it never fills the SD card.
- Archives are mode `0600`; optionally encrypted with `age` to a configured public key.
- Keeps the last 14; records each success in `backup_runs` (shown on the Overview); a failure exits non-zero, visible in `systemctl --failed` and the journal.
- `docs/backup-and-recovery.md`: a tested restore onto a fresh Pi (install, restore dump and key, verify checksum, start, confirm an existing activation still checks in).

---

## 14. Project structure

One repository: a Rust workspace plus the dashboard. Folders are named after the domain; each feature folder keeps its routes, logic and queries together. Dependencies point one way (HTTP → service → repository).

```text
clavren/
├── crates/
│   ├── clavren-protocol/   # shared by server and client: key format and normalization,
│   │                       # wire types, error codes, check message, token claims, test vectors
│   ├── clavren-server/     # library + binaries `clavren` and `clavren-admin`
│   │   ├── src/            # products/ customers/ licences/ activations/ applications/ purchases/ trials/
│   │   │                   # payments/ admin_auth/ devices/ api_tokens/
│   │   │                   # admin_cli/ admin_preferences/ audit/ backups/ updates/ crypto/ http/
│   │   │                   # config/ maintenance.rs overview.rs money.rs logging.rs bin/
│   │   └── tests/          # integration tests against a real database
│   ├── clavren-client/     # activation, checks, offline validation, outcomes,
│   │                       # store.rs (protected state file) + dpapi.rs (Windows);
│   │                       # tests/: against a fake server and the real one
│   ├── clavren-mcp/        # the MCP server that lets Claude use a Clavren server: one tool per
│   │                       # question or change, the token protected by DPAPI (docs/mcp.md)
│   └── clavren-sign/       # signs release files (minisign format) and checks them
│                           # against the built-in release keys
├── xtask/                  # repository tasks: `cargo dev`, `cargo xtask release`
├── migrations/
├── web/admin/              # pages/ (the two HTML entry pages), public/ (served as-is), src/ by
│                           # page: login/ overview/ licences/ customers/ products/ activations/
│                           # applications/ audit/ account/, shell/ (the frame around them),
│                           # updates/ (the updater), shared/, and apply/: the public pages
│                           # (pages/apply.html); e2e/: the Playwright tests
├── deploy/                 # clavren.service, the backup, update and install scripts and units,
│                           # the release-check library, clavren.env.example
└── docs/                   # spec, design-decisions, development, api, client-integration,
                            # deployment, mcp, backup-and-recovery
```

No file over about 200 lines and no function over about 20 lines without a strong reason. Every `.rs` and `.md` file has the author header (`metadata` tool).

---

## 15. Testing

Every step ships with its tests; none are left for the end.

- **Unit**: key format and normalization, token claims, error mapping, client outcome mapping, CSV escaping, message template filling.
- **Property-based** (`proptest`): encode/normalize round trips; any casing, spacing or dashes of a valid key normalize to it; any character outside the alphabet is rejected; encrypt/decrypt round trips.
- **Integration** (real PostgreSQL, real migrations, a fresh database per test): every endpoint, success and every error path.
- **Concurrency**: simultaneous activations of one key → exactly one succeeds, no orphan rows; reset racing a check or a revoke ends consistent.
- **Applications**: sending (every refusal, the rate limit, one waiting per address, the human check passing, failing and unable to run), status by secret (pending, approved with the key, rejected with the reason, withdrawn, unknown), approve (once; issuing in the same transaction), reject, bulk all-or-nothing, decided ones kept as history, a deleted customer or product taking theirs; the client sending, waiting across restarts and activating the approved key by itself (also against the real server).
- **Trials**: a trial started, reported and ended; deleted data, a second installation and an exaggerated count give no time back, and a first answer lost on the way loses none; a changed, removed or restored trial length; the limits; the client counting, sleeping, offline to the end, killed, in two copies at once, on a disk it can't write, with a clock moved, with an application or purchase waiting or come to nothing, after a licence, and also against the real server; virtual hardware told from real; an application that didn't opt in sends nothing.
- **Front page**: only active products that take applications or sell now are listed; a logo with a script is served so that it can't run; the dashboard's old addresses redirect to `/admin`.
- **Lifecycle**: issue → activate → check → reset → activate elsewhere (old device refused) → revoke (checks refused, key gone, cannot be reset or activated); expiry edit picked up at the next check; token `exp` capped at licence expiry; product deactivation; delete in each state; product deletion; same-device retry is idempotent; deleting a customer keeps their licences working and leaves no name or email anywhere (including audit).
- **Security**: tampered ciphertext and wrong key rejected; replayed, expired or foreign challenges rejected; wrong signature rejected; tokens with bad signature, wrong product, tampered claims or expired rejected; missing master key with existing licences refuses to start; logs never contain keys, passwords, tokens or customer data.
- **Admin**: every admin endpoint refuses anonymous requests and missing CSRF; login with wrong password, wrong or reused TOTP, recovery code used twice, all give the same answer; rate limits; bulk endpoints are all-or-nothing; `expand` without per-row queries; preferences saved, restored, invalid ones rejected.
- **API tokens**: every admin route in the source tried with each kind of token, against the exact list it may open; a customer placed in every field that can hold one, and found nowhere without the permission; revoking, resetting and disabling end it. `clavren-mcp` over its real standard input and output against the real server: only the protocol on standard output, no personal data outside the `personal_` tools, no token or key in a log; every tool that changes something marked to ask the user, and no key in any answer but the one that shows it.
- **Contract**: pinned JSON for every public response and error, the token claim set, the CSV export byte for byte against a golden file, every kept golden backup still restoring, and golden test vectors (normalization, check message, fingerprint).
- **Live** (`--features live`, off by default): the web form's human check against Cloudflare's real Turnstile service with its published test keys.
- **Migrations**: up from empty, down and up again; data inserted at each step survives the next.
- **Schema**: every table matches its documented functional dependencies; `license_states` matches section 7.
- **Client**: against a real server: offline start, background check, definitive vs temporary failures, clock rollback, a wrong clock, and a clock set back before a check, backoff, nothing on the UI thread.
- **Dashboard E2E** (Playwright, headless, never the real mouse or keyboard): login with TOTP, issue, copy message, reveal, export, inline edit (Enter, blur, Escape), reset, revoke, bulk actions, preferences restored after logging in again; results checked through the API.
- **Rendered**: a reviewed baseline screenshot of every page in light and dark, at normal and phone width; disabled actions dimmed; nothing clipped.
- **Entry points and lifecycle**: server start with and without a master key, graceful shutdown, every CLI command and its output.
- **Backups**: an archive restores into an empty database and licences, activations and reveal still work; every kept golden dump restores over the current schema with the restore script's own function; a damaged one changes nothing.
- **Regression**: every bug fix starts with a test that fails without it.

Coverage is gated with `cargo llvm-cov` (minimum raised as it grows, never lowered); the command is in `docs/development.md`.

---

## 16. Build order

Each step is finished (code, tests, docs) before the next:

1. **Foundation**: configuration, logging, database pool, migrations for every table, master key and subkey derivation, health endpoints, graceful shutdown.
2. **Admin access**: `clavren-admin create-admin` with TOTP, login, sessions, CSRF, rate limit, the other CLI commands.
3. **Products and customers**: admin API.
4. **Licences**: issuing (single and bulk), encryption, reveal, message, export, edit, search, filters, audit.
5. **Activation**: atomic, idempotent, error codes, tokens.
6. **Checks**: challenges, signed checks, renewal, reset and revoke.
7. **Client crate**: device identity (DPAPI), activation, offline validation, background checks, outcomes. Applications (avalio-lite first) integrate it in their own repositories, following `docs/client-integration.md`.
8. **Dashboard**: every page, with E2E and rendered tests.
9. **Deployment and backups**: systemd units, backup script, restore test, Raspberry Pi guide.
10. **Docs**: `api.md` with test vectors, `client-integration.md` with a desktop example, `deployment.md`, `backup-and-recovery.md`.

Done when a licence can be issued in the dashboard to a customer, sent with **Copy message**, activated by the client crate against the real server (its end-to-end test), checked, reset and activated on a second computer (the first one locks), and revoked (the second one locks at its next check; for this test, with the client's check interval shortened).
