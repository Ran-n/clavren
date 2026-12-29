<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/02 19:43:36.881392
+ Revised: 	2026/12/29 17:38:21.501626
-->

# HTTP API

[README](../README.md) · [Spec](spec.md) · **API** · [Client integration](client-integration.md) · [Deployment](deployment.md) · [Connecting Claude](mcp.md) · [Backup and recovery](backup-and-recovery.md) · [Development](development.md) · [Design decisions](design-decisions.md)

Every endpoint Clavren serves. The [specification](spec.md) says why each exists; integrating an
application is in [client-integration.md](client-integration.md).

All bodies are JSON. Times are RFC 3339 in UTC.

---

## Errors

Every error has the same shape and an HTTP status that matches it:

```json
{ "error": "invalid_credentials", "message": "the username, password or code is wrong" }
```

Clients decide what to do from `error`. The `message` is English text for logs and is not meant to
be shown to end users; the dashboard and the application form show it only for `invalid_request`,
where it names the field and what is wrong with it.

| `error` | Status | When |
|---------|--------|------|
| `invalid_request` | 400 | The body isn't valid JSON, a field is missing, unknown or too long, or a value is malformed |
| `invalid_credentials` | 401 | Wrong username, password or code. The same answer covers an unknown or disabled admin |
| `unauthorized` | 401 | No session, or the session expired, was revoked, or its admin was disabled |
| `invite_invalid` | 401 | A device's pairing code is wrong, used or expired |
| `device_refused` | 401 | A paired device's sign-in or alert token isn't accepted, whatever the reason |
| `token_refused` | 401 | An [API token](#api-tokens) is wrong or revoked, or the endpoint takes none |
| `personal_data_refused` | 403 | An API token made without personal data asked for some |
| `password_session_required` | 403 | A session opened by a paired device asked for an invite or an API token, or to change the password, recovery codes or authenticator app |
| `csrf_failed` | 403 | A state-changing request without this session's `X-CSRF-Token` |
| `not_found` | 404 | Nothing has this ID (a malformed ID too) |
| `method_not_allowed` | 405 | The address exists, but not for this method |
| `request_timeout` | 408 | The request took longer than 30 seconds |
| *conflict codes* | 409 | The request clashes with existing data; each endpoint lists its codes |
| `weak_password` | 422 | A new password shorter than 12 characters (or longer than the maximum) |
| `rate_limited` | 429 | Too many failed attempts. `Retry-After` gives the seconds to wait |
| `internal_error` | 500 | Something failed on the server. The details are only in the server log |

---

## Health

| Endpoint | Answer |
|----------|--------|
| `GET /health/live` | `200 {"status":"ok"}` while the process runs |
| `GET /health/ready` | `200 {"status":"ok"}` when the database answers, `503 {"status":"unavailable"}` when it doesn't |

---

## Application API

What applications call, under `/api/v1`. The [`clavren-client`](../crates/clavren-client) crate
does all of it for Rust applications. Bodies are JSON, up to 16 KiB. Binary values are unpadded
base64url, IDs are lowercase hyphenated UUIDs, and times are RFC 3339 in UTC. **Every answer,
errors included, has `server_time`** (except a path that doesn't exist, a method an address
doesn't take and a request cut off after 30 seconds), for diagnostics. It isn't signed, so `clavren-client` takes the server's time from
the token's signed `iat` instead and judges tokens by that rather than by the computer's clock: a
wrong clock still works and a clock set back gains nothing.

### `POST /api/v1/activations`

```json
{
  "product": "avalio-lite",
  "key": "brn 79yn 44xq w025 377z",
  "device_public_key": "<32-byte Ed25519 public key>",
  "device_fingerprint": "<optional 32-byte BLAKE3 hash of hardware identifiers>",
  "device_name": "ANA-LAPTOP",
  "platform": "windows-x86_64",
  "app_version": "1.4.0"
}
```

`device_name`, `platform` and `app_version` are 1 to 200 characters. `201`:

```json
{
  "activation": "0190…",
  "token": "eyJhbGciOiJFZERTQSIs…",
  "token_expires_at": "2026-12-02T12:00:00Z",
  "licence_expires_at": null,
  "server_time": "2026-11-02T12:00:00Z"
}
```

The same computer (the same device public key) asking again, because the first answer was lost,
gets `200` with its existing activation and a fresh token. A test licence is never
`already_activated`: every other computer gets its own activation.

### `POST /api/v1/activations/{activation}/challenges`

No body. `200`:

```json
{ "challenge": "0190…", "nonce": "<32 random bytes>", "expires_at": "…", "server_time": "…" }
```

A challenge works once, for 2 minutes, and only for its activation. The server keeps only a
BLAKE3 hash of the nonce.

### `POST /api/v1/activations/{activation}/checks`

```json
{ "challenge": "0190…", "nonce": "<the challenge's nonce>", "signature": "<64 bytes>", "app_version": "1.4.1" }
```

`signature` is Ed25519, made with the device's private key, over the UTF-8 bytes of four lines
joined with `\n` and no trailing newline:

```text
clavren-check-v1
<activation id>
<challenge id>
<nonce, base64url>
```

`200` with `token`, `token_expires_at`, `licence_expires_at` and `server_time`. The check records
`last_checked_at` and `app_version`.

### Licence applications

For the products that take them (`accepts_applications`). The web form at `/apply` and the client's
`apply` use these. The name, email and message are never logged, and the secret never leaves the
answer that creates it.

#### `GET /api/v1/applications/form`

```json
{ "products": [{ "code": "avalio-lite", "name": "Avalio Lite", "description": "Gradebook for one teacher" }],
  "turnstile_site_key": "0x4AAAAAAA…", "server_time": "…" }
```

The active products that take applications, A to Z, and the Cloudflare Turnstile site key the web
form shows its check with (`null` when the server has no Turnstile keys).

#### `GET /api/v1/applications/products`

```json
{ "products": [{ "code": "avalio-lite", "name": "Avalio Lite", "description": "Gradebook for one teacher",
                 "price": { "amount": 1999, "currency": "EUR" },
                 "logo_url": "/api/v1/applications/products/avalio-lite/logo?v=1798113600000000" }],
  "server_time": "…" }
```

What the front page at `/` lists: the active products that take applications or can be bought online
now, A to Z. `price` is per key; `price` and `logo_url` are `null` without one. No rate limit.

#### `GET /api/v1/applications/products/{code}/logo`

An active product's logo, `image/svg+xml`, which may be cached for a day: `logo_url` gives its address
with a version that changes with the product. It is as the administrator uploaded it, so it may hold
scripts: show it only in an `<img>`, which never runs them (the answer's `Content-Security-Policy`
stops them when it is opened by itself). `404` `not_found` without a logo, and for an inactive or
unknown product.

#### `GET /api/v1/applications/products/{code}`

```json
{ "code": "avalio-lite", "name": "Avalio Lite", "description": "Gradebook for one teacher",
  "key_instructions": "Write to licences@example.com…",
  "key_instructions_gl": "Escribe a licences@example.com…", "key_instructions_es": null,
  "accepts_applications": true,
  "price": { "amount": 1999, "currency": "EUR" }, "sells_online": true,
  "logo_url": "/api/v1/applications/products/avalio-lite/logo?v=1798113600000000",
  "website_url": "https://example.com/avalio-lite/", "trial_minutes": 120, "server_time": "…" }
```

What a product's key page at `/apply?product=<code>` shows: how to get a key, in the
administrator's words in English (the default), Galician (`key_instructions_gl`) and Spanish
(`key_instructions_es`), each `null` when not written (the page shows the visitor's language, else the
default, else whichever there is), whether it takes applications, its price per
key (`null` without one), and whether it can be bought online now (`sells_online`: it sells and a
payment provider takes cards; the page then offers **Buy a key**, leading to `/buy?product=<code>`), its logo and its page on the
website (`logo_url` and `website_url`, `null` without one), and how many minutes of running time it can be
tried without a key (`trial_minutes`, `null` without a trial). Only for
an active product: an inactive one and an unknown code are both `404` `product_unavailable`, with
the same body apart from `server_time`. Refusals are logged with the client address. No rate limit. The pages take `?lang=en|gl|es` to force their language (otherwise the browser's, English
by default).

#### `POST /api/v1/applications`

```json
{ "product": "avalio-lite", "name": "Ana López", "email": "ana@example.com",
  "message": "For my class of 2027", "source": "web", "turnstile_token": "0.Xa…" }
```

`name` is required (up to 200 characters), `email` must look like an address, `message` is
optional (up to 2,000). `source` is `app` (the default) or `web`. From `web`, when the server has
Turnstile keys, `turnstile_token` must be an answer Cloudflare accepts for the client's address;
from `app` there is none, so the rate limit and the one-waiting rule are what hold it.

**201** `{ "application": "0190…", "secret": "q8Vt…", "server_time": "…" }`. `secret` is 32 random
bytes, base64url: the only way to ask how the application went. The server keeps its BLAKE3 hash.

Errors: `invalid_request` (400), `product_unavailable` (403: unknown, inactive, or not taking
applications), `application_pending` (409: this email, ignoring case, already has an application
waiting for this product), `human_check_failed` (403), `rate_limited`. When Cloudflare can't be
reached or refuses the server's secret, the answer is `internal_error` and the log says why.

#### `POST /api/v1/applications/status`

`{ "secret": "q8Vt…" }` →

```json
{ "application": "0190…", "product": "avalio-lite", "status": "approved",
  "created_at": "…", "decided_at": "…", "reason": null,
  "key": "BRN-7KPX-4M9D-QW2R-8NFC", "licence_expires_at": null, "server_time": "…" }
```

| `status` | Meaning |
|----------|---------|
| `pending` | Waiting for the administrator |
| `approved` | `key` is the licence's key (as long as the licence has one) and `licence_expires_at` its expiry. The first answer with the key is audited as `application.key_collected` |
| `rejected` | `reason` is the administrator's, for the applicant, or `null` |
| `withdrawn` | Approved, but the licence was revoked or deleted since: no key |

Error: `application_unknown` (404): no application has this secret (a wrong one, or it was
deleted by the administrator).

#### `POST /api/v1/trials`

```json
{ "product": "avalio-lite", "computer": "cRXnV955Po6BSJLpWVebdCF_zKYaR_rm8s1CPzCHQyc",
  "installation": "kLx…base64url…", "used_seconds": 900 }
```

For an application without a key whose product has a trial: it starts the trial, or reports the
running time it counted. `computer` is the [computer code](#test-vectors) (32 bytes);
`installation` is 32 random bytes the application makes and saves before it first asks;
`used_seconds` is 0 the first time. The first installation to ask on a computer is given the whole
trial, and only its count is believed. For any other, all of it counts as used, so an application
whose data was deleted gets no time back.

```json
{ "grant": "eyJhbGciOi…", "used_seconds": 900, "limit_seconds": 7200, "server_time": "…" }
```

The application may run, online or not, until it has used `limit_seconds`; report every 15 minutes
of use when online. Take the figures from the signed `grant`, never
from the answer. It is a token like the ones [below](#tokens), with the header's `typ`
`clavren-trial+jwt` (refuse any other) and these claims:

| Claim | Meaning |
|-------|---------|
| `iss`, `aud`, `iat`, `jti` | As in a licence's token |
| `cmp` | The computer code: refuse a grant for another one |
| `used` | The time used, in seconds, as the server counts it: carry on from here |
| `limit` | The trial's length, in seconds: the time used at which it is over |

It has no `exp`: it bounds the time used, not the date. Errors: `trial_unavailable` (403: the
product has no trial), `product_unavailable` (403: unknown or inactive), `invalid_request` (400),
`rate_limited`.

#### `POST /api/v1/purchases`

```json
{ "product": "avalio-lite", "quantity": 2, "method": "card" }
```

`quantity` is 1 to 10 (1 when missing); `method` is how the buyer pays (`card` when missing), one
of the overview's `payment_methods`. The product must be active and sell online.

**201** `{ "purchase": "0190…", "secret": "Hn3p…", "checkout_url": "https://checkout.…",
"server_time": "…" }`. Send the buyer to `checkout_url`, the payment provider's page; after paying
or giving up they land on `<public URL>/buy/status?purchase=<purchase>`. `secret` is 32 random bytes,
base64url: the only way to ask how the purchase went and to collect its keys. The server keeps its
BLAKE3 hash.

Errors: `invalid_request` (400: a quantity outside 1 to 10), `product_unavailable` (404: unknown,
inactive, not selling online, or a method no provider takes; the same body for all apart from
`server_time`), `payments_unavailable` (503: the provider couldn't open a checkout; the purchase is
ended and the log says why), `rate_limited`.

#### `POST /api/v1/purchases/status`

`{ "secret": "Hn3p…" }` →

```json
{ "purchase": "0190…", "product": "avalio-lite", "status": "paid", "quantity": 2,
  "unit_price": { "amount": 1999, "currency": "EUR" }, "created_at": "…", "paid_at": "…",
  "keys": ["BRN-7KPX-4M9D-QW2R-8NFC", "BRN-2HJM-9QXT-6WCP-3RKD"], "server_time": "…" }
```

| `status` | Meaning |
|----------|---------|
| `pending` | Started; the provider hasn't reported it paid. `keys` is empty: ask again later |
| `paid` | `keys` are its licences' keys, oldest first; a licence revoked or deleted since is left out. The first answer with keys is audited as `purchase.keys_collected` |
| `ended` | Abandoned or expired before it was paid: no keys |
| `refunded` | Paid, then all the money went back (a full refund or a lost dispute): its keys were revoked, so `keys` is empty |

`unit_price` is the price of one key the buyer agreed to; `product` is `null` once the product was
deleted. A client should read a `status` it doesn't know as "ask again later". Error:
`purchase_unknown` (404): no purchase has this secret.

#### `POST /api/v1/payments/stripe`

Only for Stripe, which reports payments, refunds and disputes here ([setup](deployment.md#selling-keys-with-stripe)).
The body is a Stripe event, signed in `Stripe-Signature`; a signature older or newer than five
minutes is refused. **200** `{ "received": true }`, also for events about anything that isn't
Clavren's. Errors: `invalid_request` (400: a wrong signature or an unreadable event),
`purchase_not_paid` (409: a refund or dispute that arrived before its payment; Stripe sends it
again), `not_found` (404: Stripe isn't configured). Not rate limited.

### Tokens

A JWT signed with Ed25519: header `{"alg":"EdDSA","typ":"JWT","kid":"v1"}`. Claims:

| Claim | Meaning |
|-------|---------|
| `iss` | The service's public URL |
| `aud` | The product code |
| `sub` | The licence ID |
| `act` | The activation ID |
| `dev` | base64url of the BLAKE3 hash of the device public key |
| `lic_exp` | The licence's expiry (Unix seconds); absent for a permanent licence |
| `test` | `true` for a test licence; absent for any other (read as `false`) |
| `iat`, `exp` | Issued and expiry (Unix seconds). `exp` is the product's `offline_days` after issuing, or the licence's expiry if sooner |
| `jti` | A unique ID |

Applications embed the public keys they trust, by `kid`. `clavren-admin show-public-key` prints
them (see below).

### Errors

| `error` | Status | Meaning | Definitive? |
|---------|--------|---------|-------------|
| `invalid_key` | 404 | Malformed, unknown, or for another product (one answer for all) | Ask for another key |
| `already_activated` | 409 | In use on another computer | Ask the seller for a reset |
| `licence_revoked` | 403 | Revoked | Yes |
| `licence_expired` | 403 | Past its expiry date | Yes |
| `product_unavailable` | 403 | The product was deactivated | Yes |
| `activation_revoked` | 403 | This computer was reset or revoked, or (asking for a challenge) the activation doesn't exist | Yes |
| `challenge_invalid` | 401 | Unknown, used, expired or foreign challenge (a check for an activation that doesn't exist included), wrong nonce or signature | Ask for a new challenge |
| `application_pending` | 409 | This email already has an application waiting for this product | Wait for the decision |
| `application_unknown` | 404 | No application has this secret | Yes: apply again |
| `human_check_failed` | 403 | The web form's Turnstile answer was missing or refused | Check again |
| `purchase_unknown` | 404 | No purchase has this secret | Yes |
| `payments_unavailable` | 503 | The payment provider couldn't open a checkout | No: try again later |
| `trial_unavailable` | 403 | The product has no trial (now) | A key is needed; ask again daily |
| `rate_limited` | 429 | See `Retry-After` | No |
| `invalid_request` | 400 | Malformed request | No |
| `internal_error` | 500 | Server failure | No |

**Limits:** 10 activations per hour per client address; 120 challenges and checks per hour per
client address; 30 checks per hour per activation; 5 applications sent per hour per client address
(refused ones count too); 120 application status questions per hour per client address; 10
purchases started per hour per client address (refused ones count too); 120 purchase status
questions per hour per client address; 240 trial questions and 40 new trials per hour per client
address. An IPv6 client address counts by its /64
network.

### Test vectors

A client in another language can check its implementation against these.

**Key normalization.** The 10 random bytes `3A 7D 52 13 B7 E0 04 51 9C FF` make the key
`BRN-79YN-44XQ-W025-377Z`, canonical form `BRN79YN44XQW025377Z`. Normalizing drops spaces, tabs
and dashes, upper-cases the rest, and reads `I` and `L` as `1` and `O` as `0`. All of these
normalize to it:
`brn 79yn 44xq w025 377z`, `BRN79YN44XQWO25377Z` (`O` read as `0`), ` brn-79yn44xq-wO25-377z `.
`BRN-79YN-44XQ-W025-377U` (`U` isn't in the alphabet) and `BRN-79YN-44XQ-W025-377` (15
characters) are refused.

**Check message.** Activation `01900000-0000-7000-8000-000000000001`, challenge
`01900000-0000-7000-8000-000000000002`, and the nonce of bytes `00 01 02 … 1F` give:

```text
clavren-check-v1
01900000-0000-7000-8000-000000000001
01900000-0000-7000-8000-000000000002
AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8
```

**Device hash.** The `dev` claim for a device public key of 32 zero bytes is
`KtqDwYGaU3La4SOPwd7RI8gQT9qhWGKq7mlCihgg_No`.

**Computer code**, for a trial. BLAKE3 in key derivation mode, with the context
`clavren 2026-12-28 trial computer v1`, over the product code, a line feed and the computer's ID
([which one](client-integration.md#a-trial)) trimmed and in lower case. Product `avalio-lite` on machine `6F9619FF-8B86-D011-B42D-00C04FC964FF`
gives `cRXnV955Po6BSJLpWVebdCF_zKYaR_rm8s1CPzCHQyc`.

---

## Admin authentication

Everything under `/api/admin` answers with `Cache-Control: no-store`.

**Session.** Signing in sets the `clavren_session` cookie (`HttpOnly`, `SameSite=Strict`, `Secure`
over HTTPS, `Path=/`). A session ends after 12 hours without use or 7 days after sign-in, whichever
comes first. It also ends when the admin signs out or is disabled or reset with `clavren-admin`;
changing the password ends every other session of the admin, and keeps this one. A session opened by
a [paired device](#paired-devices) ends after 15 minutes without use or 12 hours after sign-in.

**CSRF.** Every request except `GET` must send the session's CSRF token in `X-CSRF-Token`. The
token comes back from sign-in and from `GET /api/admin/session`, so a reloaded page can fetch it
again. When the cookie now holds another session (signed in again in another tab), a change
answers `csrf_failed`; the dashboard then fetches the current token with `GET /api/admin/session`
and sends the change again once, unless the session now belongs to another admin.

**Rate limit.** 5 failed attempts in 15 minutes per client address and per username (however it
is spelt: case and surrounding spaces don't matter), after which sign-in answers `429`. An attempt
is counted before the password is checked, so attempts sent at once can't all get through; one
that signs in is taken back. Wrong passwords on the account endpoints count towards the same
per-username limit, and refused pairings and sign-ins of [devices](#paired-devices) towards the same
per-address one. A successful sign-in clears that username's count. An IPv6 client address
counts by its /64 network. At most two password checks run at a time; more wait their turn.

**Client address.** Behind Cloudflare Tunnel, the client's address comes from `CF-Connecting-IP`.
That header is believed only from the trusted proxies (localhost by default; see
[development.md](development.md#configuration)). When it is a list (`X-Forwarded-For`), the last
entry is used: the one the proxy added, not the ones the client sent.

### `POST /api/admin/session`: sign in

```json
{ "username": "alice", "password": "…", "code": "123456" }
```

`code` is the current code from the authenticator app, or one of the recovery codes. Recovery
codes can be typed in any case, with or without dashes or spaces, and with `I`/`L` for `1` and
`O` for `0`. Each authenticator code and each recovery code works once. The username ignores case.

`200`, with the session cookie:

```json
{
  "admin": { "id": "0190…", "username": "alice" },
  "csrf_token": "…",
  "expires_at": "2026-11-09T12:00:00Z"
}
```

Errors: `invalid_credentials`, `rate_limited`, `invalid_request`.

### `GET /api/admin/session`: the current session

`200` with the same body as sign-in, or `401 unauthorized`.

### `DELETE /api/admin/session`: sign out

`204`. The response clears the cookie.

### `POST /api/admin/session/revoke-others`: sign out everywhere else

`200 {"revoked": 2}`. The number is how many other sessions were ended; this one stays signed in.

The account endpoints below, [inviting a device](#post-apiadmindevicesinvites-invite-a-device) and making an [API token](#api-tokens)
need a session from a password sign-in; one opened by a paired device gets
`password_session_required`.

### `POST /api/admin/account/password`: change password

```json
{ "current_password": "…", "new_password": "…" }
```

`204`. Every other session of this admin is signed out. Errors: `invalid_credentials` (wrong
current password), `weak_password`, `rate_limited`.

### `POST /api/admin/account/recovery-codes`: new recovery codes

```json
{ "password": "…", "code": "123456" }
```

`200 {"recovery_codes": ["XXXXX-XXXXX-XXXXX-XXXXX-XXXXX-X", …]}` returns 10 new codes and makes
every old code stop working. The new codes are shown only this once.

### `POST /api/admin/account/totp/secret`: start moving to a new authenticator app

`200 {"secret": "BASE32…", "uri": "otpauth://totp/Clavren:alice?…", "qr_svg": "<?xml …<svg …"}`: the
URI also as an SVG QR code, for the dashboard to show. Nothing is stored yet: the old app keeps
working until the new secret is confirmed.

### `PUT /api/admin/account/totp`: confirm the new authenticator app

```json
{ "password": "…", "secret": "BASE32…", "code": "123456" }
```

`code` comes from the new app. `204`; from then on, only the new app's codes work. Errors:
`invalid_credentials` (wrong password), `invalid_request` (the secret is malformed or the code
doesn't match it).

### Paired devices

The admin app pairs once, with a code from the dashboard, and then signs in with a key its phone or
computer keeps in secure hardware. A device has two credentials:

| Credential | Made by | Opens |
|---|---|---|
| Signing key | The device; the server keeps the public half | A session, like a password sign-in |
| Alert token | The server, 32 random bytes, given once when pairing; the server keeps its BLAKE3 hash | The [alerts](#get-apiadmindevicesalerts-what-waits-for-the-admin), nothing else |

Binary values are unpadded base64url.

#### `POST /api/admin/devices/invites`: invite a device

```json
{ "password": "…", "code": "123456" }
```

Needs a session from a password sign-in, and its CSRF token. `201`:

```json
{ "code": "XXXXX-XXXXX-XXXXX-XXXXX-XXXXX-X", "expires_at": "…", "address": "https://licences.example.com", "qr_svg": "<?xml …<svg …" }
```

The code is 128 random bits, works once and for 10 minutes, and replaces the admin's earlier one. It
can be typed as loosely as a recovery code. The QR code holds
`{"v":1,"server":"<address>","code":"<code>"}`. Errors: `invalid_credentials`, `rate_limited`,
`password_session_required`.

#### `POST /api/admin/devices/pair`: pair

```json
{ "code": "…", "name": "Pixel 7", "platform": "android", "algorithm": "es256", "public_key": "<DER SubjectPublicKeyInfo>" }
```

Needs no session. `algorithm` is `es256` (ECDSA P-256 with SHA-256, DER signatures, the key as an
uncompressed point) or `rs256` (RSA of exactly 2048 bits with the exponent 65537, PKCS#1 v1.5 with SHA-256).
`name` has up to 100 characters; `platform` up to 32 lowercase letters, digits, `-` and `_`.

`201 {"device": "0190…", "username": "alice", "alert_token": "…"}`. Errors: `invalid_request` (which
spends neither the code nor an attempt), `invite_invalid`, `rate_limited`.

#### `POST /api/admin/devices/challenges`: ask for a challenge

`{"device": "0190…"}` answers `201 {"challenge": "…", "expires_at": "…"}`: 32 random bytes, good
once and for 2 minutes. An unknown device gets one too. 60 per hour per client address.

#### `POST /api/admin/devices/session`: sign in with a device

```json
{ "device": "0190…", "challenge": "…", "signature": "…" }
```

The signature is over these UTF-8 lines, joined with `\n` and with no newline at the end:

```text
clavren-admin-device-v1
<host>
<device>
<challenge>
```

`<host>` is the host of the server's public address (`CLAVREN_PUBLIC_URL`), in lowercase, with its
port only when it isn't the scheme's own (443 for `https`, 80 for `http`). The server never takes it
from the request, so another server can't pass a challenge on. For the server
`https://licences.example.com`, the device `01900000-0000-7000-8000-000000000001` and the challenge
bytes `00 01 … 1f`, the signed text is

```text
clavren-admin-device-v1
licences.example.com
01900000-0000-7000-8000-000000000001
AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8
```

`200` with the cookie and body of a [password sign-in](#post-apiadminsession-sign-in). The session
has the same rights, except inviting devices and changing the password, the recovery codes or the
authenticator app. Any try spends the challenge. Errors: `device_refused`
(every refusal), `rate_limited`, `invalid_request` (the body isn't the JSON above).

#### Managing devices

| Endpoint | Answer |
|----------|--------|
| `GET /api/admin/devices` | `{"data": [{"id", "name", "platform", "created_at", "last_used_at", "current"}]}`, the first paired first |
| `PATCH /api/admin/devices/{id}` | `{"name": "…"}` renames it; answers the device |
| `DELETE /api/admin/devices/{id}` | `204`. Its sessions end, and its key and alert token stop working |

These need a session, and only show the admin's own devices; any other is `not_found`.
`last_used_at` is the last sign-in (`null` before the first), and `current` marks the device whose
session is asking. `reset-password` and `disable-admin` ([below](#clavren-admin)) remove all of an
admin's devices; changing the password removes none.

#### `GET /api/admin/devices/alerts`: what waits for the admin

With `Authorization: Bearer <alert token>`, which is the only thing it takes:

```json
{ "pending_applications": 1, "newest_application_at": "…",
  "paid_purchases_24h": 2, "newest_paid_at": "…",
  "open_disputes": 0, "newest_dispute_at": null,
  "backup_overdue": false, "new_version": null }
```

Each time is the newest among what its count counts, `null` when the count is 0. `backup_overdue` is
the Overview's warning, and `new_version` the newer release the last update check found. No name, email
or key is ever in it. `401 device_refused` means the device was removed.

### API tokens

A program of the admin's uses the admin API with `Authorization: Bearer <token>`, without a session or a
CSRF token. `clavren-mcp`, which [connects Claude](mcp.md), is the first. Every token opens these, with
`GET` only:

`/overview`, `/products`, `/products/{id}`, `/products/{id}/usage`, `/licences`, `/licences/{id}`,
`/activations`, `/applications`, `/applications/{id}`, `/purchases`, `/purchases/{id}`, `/customers`,
`/customers/{id}` and `/tokens/current`.

A token made with `makes_changes` also opens every request below that changes a product (its logo
included), a customer, a licence, an activation or an application, and the ones that give keys: `reveal`,
`message` and `export`. Issuing answers it with the keys, too. No token opens the admin's account,
devices, tokens, preferences, audit log, backups or updates. A token that only reads starts with
`clavren_read_`, one that makes changes with `clavren_change_`.

What a token does is audited as its admin's, with the token's name as `api_token` in the entry's
`metadata`.

Everywhere else, and once revoked, the answer is an error with `401`. A request with an `Authorization`
header is judged by it alone, whatever cookie comes with it.

Without `reads_personal_data`, these read as `null`: an application's `name`, `email`, `message` and
`rejection_reason`, a licence's `internal_notes` and `revocation_reason`, and an activation's
`device_name`. `/customers`, `q`, `not_q` and expanding a `customer` are `personal_data_refused` (403).

| Endpoint | Answer |
|----------|--------|
| `POST /api/admin/tokens` | `201 {"token", "secret"}`: the token as in the list, and its text (`clavren_read_…` or `clavren_change_…`), which is never given again. Body: `name` (up to 100 characters), `password`, `code`, optional `reads_personal_data` and `makes_changes` (both `false`); `makes_changes` without `reads_personal_data` is `invalid_request`, as its answers name people. Needs a session from a password sign-in. Errors: `invalid_credentials`, `rate_limited`, `password_session_required`, `invalid_request` |
| `GET /api/admin/tokens` | `{"data": [{"id", "name", "reads_personal_data", "makes_changes", "created_at", "last_used_at"}]}`, the oldest first; `last_used_at` is the last request, to the minute |
| `DELETE /api/admin/tokens/{id}` | `204`. It stops working at once |
| `GET /api/admin/tokens/current` | With a token only: that token, as in the list. Any other request is `token_refused` (401) |

The first three need a session and only show the admin's own tokens. `reset-password` and
`disable-admin` ([below](#clavren-admin)) revoke all of an admin's tokens; changing the password
revokes none.

---

## Admin API conventions

Everything below needs a signed-in session, and its CSRF token on every request that isn't a `GET`. An
[API token](#api-tokens) opens some of it instead.

**Lists** are paged: `?limit=50` (1 to 100, default 50) and `?after=<next_cursor>` from the
previous page. The answer is

```json
{ "data": [ … ], "next_cursor": "eyJr…" }
```

`next_cursor` is `null` on the last page. A cursor is opaque: pass it back unchanged, and only to
the same list with the same order and filters.

**Edits** use `PATCH` with only the fields to change. A field set to `null` is cleared; a blank
text field counts as `null`. An edit that changes nothing returns the record without touching it
or the audit log. Unknown fields are refused with `invalid_request`, so a typo never passes
unnoticed.

**Expand.** Related records are IDs unless `?expand=<field>` asks for the whole record. The
parameter repeats or takes a comma-separated list; a dotted field (`licence.customer`) expands a
field of an expanded record. Each list says which fields it expands; any other is
`invalid_request`. A page is expanded with one query per field, never one per row.

**Text** is trimmed. An error names the field it is about.

---

## Products

```json
{
  "id": "0190…",
  "code": "avalio-lite",
  "name": "Avalio Lite",
  "description": null,
  "message_template": "Hello {customer_name},\n\n…{key}…",
  "is_active": true,
  "accepts_applications": false,
  "key_instructions": null,
  "key_instructions_gl": null,
  "key_instructions_es": null,
  "website_url": "https://example.com/avalio-lite/",
  "has_logo": true,
  "offline_days": 30,
  "trial_minutes": 120,
  "price": { "amount": 1999, "currency": "EUR" },
  "sells_online": false,
  "created_at": "2026-11-02T12:00:00Z",
  "updated_at": "2026-11-02T12:00:00Z"
}
```

- `code` is up to 63 lowercase letters, digits and `-`, starting with a letter or digit. Uppercase
  input is lowercased. Tokens carry it, so it **can't change once the product has licences or trials**.
  On create, without `code` (or with a blank one) the code is made from the name: accents
  dropped, lowercase, other characters as `-`, `product` if nothing is left, and `-2`, `-3`, …
  when taken. A typed code that is taken is refused. Renaming a product never changes its code.
- `name` is up to 200 characters, `description` up to 2,000.
- `message_template` is up to 10,000 characters. Its placeholders are `{customer_name}`,
  `{product_name}` and `{key}`; any other `{word}` is refused. Without a template, a product gets a
  default one.
- Deactivating a product (`"is_active": false`) makes every computer that uses it lock at its
  next check, and keeps everything. Deleting it deletes its licences too, with their keys and
  activations; their computers lock at their next check and their keys read as unknown. Customers
  stay. Its licence applications are deleted with it.
- `accepts_applications` (false for a new product unless the request sets it) opens the product to
  [licence applications](#licence-applications-1). Closing it refuses new ones and keeps those sent.
- `key_instructions` (up to 2,000 characters, blank as `null`) says how to get a key, shown on the
  product's key page (`/apply?product=<code>`) as plain text with its `https://` addresses as links.
  It is the default text, written in English; `key_instructions_gl` and `key_instructions_es`, with
  the same limits, are the Galician and Spanish ones. A visitor sees their language's text, else the
  default, else whichever was written.
- `website_url` (up to 500 characters, blank as `null`) is the product's page on your website, linked
  from its key page: a whole address starting with `https://`.
- `has_logo` says whether the product has a logo; the logo itself has its own address (below), so
  lists stay small.
- `price` is the price per key, `{"amount", "currency"}` or `null`: `amount` is a whole number in the
  currency's minor unit (1999 with `EUR` is €19.99), from 0 (free) to 99,999,999; `currency` is
  three uppercase letters (ISO 4217; only the shape is checked). Issuing fills it in for each new
  licence. Money is never a float anywhere in the API.
- `sells_online` (false for a new product; set on update only) lets buyers buy its keys online
  through a payment provider. Turning it on needs a price above 0 (`invalid_request` otherwise) and a
  configured provider (`payments_unavailable`, 409, otherwise). While it
  sells, the price can't be cleared or set to 0.
- `offline_days` (a whole number from 2 to 3,650; on create, absent is `CLAVREN_TOKEN_DAYS`, 30 by
  default; on update, absent leaves it as it is, and `null` is refused) is how long its
  applications work without a check: every token of its licences lasts that long, capped at the
  licence's expiry. A change applies at each computer's next activation or check.
- `trial_minutes` (a whole number from 1 to 60,000, or `null`, the default: no trial) is how long
  each computer may run it without a key, in running time. A change applies the next time each
  computer connects: after at most 15 minutes of use, or a day once its trial ended.

| Endpoint | Answer |
|----------|--------|
| `GET /api/admin/products?active=true\|false` | A page of products, A to Z by name |
| `POST /api/admin/products` | `201` with the product and `test_licence` (`{"id", "key"}`, or `null`), sent with `Cache-Control: no-store`. Body: `name`, optional `code`, `description`, `message_template`, `is_active`, `accepts_applications`, `key_instructions`, `key_instructions_gl`, `key_instructions_es`, `website_url`, `offline_days`, `trial_minutes`, `price`, `test_licence` (`false` for none) |
| `GET /api/admin/products/{id}` | The product |
| `PATCH /api/admin/products/{id}` | The product after the change. Any of `code`, `name`, `description`, `message_template`, `is_active`, `accepts_applications`, `key_instructions`, `key_instructions_gl`, `key_instructions_es`, `website_url`, `offline_days`, `trial_minutes` and `price` (`null` clears any of them that may be empty), `sells_online` |
| `GET /api/admin/products/{id}/logo` | The logo, `image/svg+xml`, of any product, active or not; `404` without one. For an `<img>` only |
| `PUT /api/admin/products/{id}/logo` | The product, with its logo set or replaced. Body: `{"svg": "<svg xmlns=…"}`, an SVG up to 64 KiB; anything else is `invalid_request` |
| `DELETE /api/admin/products/{id}/logo` | The product, without a logo |
| `GET /api/admin/products/{id}/usage` | `{"licences": 120, "in_use": 34}`: what deleting it would take with it |
| `DELETE /api/admin/products/{id}` | `204`. The product, every licence of it (no 1,000 limit), their keys and activations; one `licence.deleted` audit entry per licence and a `product.deleted` with the counts |

Conflict codes: `product_code_taken` (another product has the code), `product_code_locked` (the
product has licences, or computers that tried it).

A new product comes with one **test licence** (no customer, permanent), issued in the same
transaction and audited as `licence.issued` with `"test": true`, even when the product starts
inactive; `"test_licence": false` skips it. Its key is in the answer once, and can be revealed
later like any key.

---

## Customers

```json
{
  "id": "0190…",
  "name": "Ana López",
  "email": "ana@example.com",
  "notes": null,
  "created_at": "2026-11-02T12:00:00Z",
  "updated_at": "2026-11-02T12:00:00Z"
}
```

- `name` is required, up to 200 characters. `email` is optional and unique ignoring case. `notes`
  are up to 2,000 characters.
- **Deleting a customer erases them.** Their licences keep working, without the link. The audit
  log refers to customers by ID only, so nothing personal remains. The licence applications their
  licences came from go too, and the ones sent from their email address.

| Endpoint | Answer |
|----------|--------|
| `GET /api/admin/customers?q=…&order=name\|newest` | A page of customers whose name or email contains `q` (ignoring case), A to Z (`name`, the default) or newest first |
| `POST /api/admin/customers` | `201` with the customer. Body: `name`, optional `email`, `notes` |
| `GET /api/admin/customers/{id}` | The customer |
| `PATCH /api/admin/customers/{id}` | The customer after the change. Any of `name`, `email`, `notes` |
| `DELETE /api/admin/customers/{id}` | `204` |

Conflict code: `customer_email_taken`.

---

## Licences

```json
{
  "id": "0190…",
  "product": "0190…",
  "customer": "0190…",
  "state": "redeemed",
  "active_activation": "0190…",
  "active_computers": 1,
  "is_test": false,
  "created_at": "2026-11-02T12:00:00Z",
  "expires_at": null,
  "revoked_at": null,
  "revocation_reason": null,
  "internal_notes": null,
  "price": { "amount": 1999, "currency": "EUR" }
}
```

- `state` is `unused`, `redeemed` (in use on a computer) or `revoked`. It is derived from the
  licence and its activations, never stored.
- `customer` and `active_activation` are `null` when there is none. `expires_at` `null` means
  permanent.
- `is_test` marks a **test licence**: for trying an application, not a sale. It is active on any
  number of computers at once (`active_computers` counts them, and `active_activation` is the
  latest), its tokens carry `"test": true`, and the Overview leaves it out. It is chosen when
  issuing and never changes.
- `?expand=product`, `?expand=customer` and `?expand=active_activation` replace the IDs with the
  records. The parameter repeats, or takes a comma-separated list. An activation shows `id`,
  `licence`, `device_name`, `platform`, `app_version`, `activated_at`, `last_checked_at`,
  `revoked_at` and `revocation_reason` (`reset` or `licence_revoked`).
- `price` is what the key was charged, as on products, or `null` (not recorded); `0` is a key given
  for free. A test licence never has one.
- Lists and single licences never contain the key. It appears only when issuing, revealing,
  copying the message and exporting, and the last three are recorded in the audit log.

### `POST /api/admin/licences`: issue

```json
{
  "product": "0190…",
  "customer": { "name": "Ana López", "email": "ana@example.com" },
  "quantity": 2,
  "expires_at": "2027-07-01T00:00:00Z",
  "internal_notes": "School order 42",
  "test": false,
  "price": { "amount": 1999, "currency": "EUR" }
}
```

`customer` is an existing customer's ID, a new customer (created in the same transaction), or
absent. `quantity` is 1 to 1,000 (default 1). `expires_at` must be in the future. `test: true`
issues test licences. `price` is what each key is charged: absent, the product's price (none for
test licences); `null`, none recorded. A price with `"test": true` is `invalid_request` ("test
licences can't have a price"). `201`:

```json
{
  "licences": [ { "id": "…", "product": "…", "state": "unused", …, "key": "BRN-7KPX-4M9D-QW2R-8NFC" } ],
  "customer": { "id": "…", "name": "Ana López", … },
  "message": "Hello Ana López, …"
}
```

`licences` come in the order issued. `message` is the product's template filled in, with every
key on its own line where `{key}` is; it is `null` without a customer. Errors: `invalid_request`
(including an unknown product or customer), `product_inactive`, `customer_email_taken`.

### Finding licences

`GET /api/admin/licences` takes:

| Parameter | Meaning |
|-----------|---------|
| `q` | A key typed in any form (found by its hash), a licence ID, or part of the customer's name or email |
| `product`, `customer` | IDs |
| `state` | `unused`, `redeemed` or `revoked` |
| `expiry` | `permanent`, `expiring` (within 30 days) or `expired` |
| `test` | `true`: only test licences; `false`: only the others |
| `not_product`, `not_customer`, `not_state`, `not_expiry`, `not_q`, `not_test` | The same values, hiding what they match; licences without a customer are never hidden by a customer exclusion |
| `order` | `newest` (default) or `expiry` (soonest first, permanent last) |
| `limit`, `after`, `expand` | As everywhere |

The filters combine: `?q=acme&not_q=test@acme.com&not_state=revoked` lists Acme's live licences
except that address's. A contradiction (`state=revoked&not_state=revoked`) is an empty list.

`GET /api/admin/licences/{id}` returns one licence. `expand` works there too, and on the answers
of `PATCH`, `revoke` and `reset` below.

### Changing a licence

| Endpoint | Body | Answer |
|----------|------|--------|
| `PATCH /api/admin/licences/{id}` | Any of `customer` (an existing customer's ID, `{"name", "email"}` for a new one, or `null` for none), `expires_at` (`null`: permanent; a past date ends it now), `internal_notes`, `revocation_reason` (revoked licences only), `price` (`null`: none; `409` `test_licence_price` on a test licence). Every other field (product, key, state, dates) is read-only and refused | The licence |
| `POST /api/admin/licences/{id}/revoke` | `{}` or `{"reason": "…"}` | The licence. The key is deleted and can never be accepted again; a computer using it locks at its next check |
| `POST /api/admin/licences/{id}/reset` | | The licence, now `unused`. The same key activates on another computer; the old one (every one, for a test licence) locks at its next check |
| `DELETE /api/admin/licences/{id}` | | `204`. The licence, its key and its activations are gone in any state; a computer using it locks at its next check, and the key reads as unknown (`invalid_key`) |
| `POST /api/admin/licences/bulk/edit` | `ids` (up to 1,000) and the fields of `PATCH`; a new customer is created once for the batch | `{"updated": 3, "kept_test": 1}`: the licences that changed (one already as asked isn't counted, nor audited), and the test licences a `price` left without one |
| `POST /api/admin/licences/bulk/revoke` | `ids`, optional `reason` | `{"revoked": 3}` |
| `POST /api/admin/licences/bulk/delete` | `ids`, optional `"dry_run": true` (only counts) | `{"deleted": 12, "in_use": 3}` |

Bulk requests change every licence or none. When some licences block the batch, the error lists
them:

```json
{ "error": "licence_revoked", "message": "some licences are already revoked", "ids": ["0190…"] }
```

Errors: `not_found` (with `ids` for a batch), `licence_revoked`, `licence_not_in_use` (reset),
`licence_not_revoked` (a revocation reason for a live licence, with `ids`), `customer_email_taken`
(a new customer with an existing email), `invalid_request` (including an empty batch, more than
1,000 IDs, an ID listed twice, or an unknown customer). The audit names the changed fields
(`licence.updated` with `fields`) and the state a deleted licence was in (`licence.deleted` with
`was`), never names, emails or reason text.

### The key, again

| Endpoint | Answer |
|----------|--------|
| `POST /api/admin/licences/{id}/reveal` | `{"key": "BRN-…"}` |
| `POST /api/admin/licences/{id}/message` | `{"message": "…"}`, the product's template filled in |
| `POST /api/admin/licences/export` | CSV, for `{"ids": [...]}` (up to 1,000) or `{"filter": {"state": "unused", …}}` (the list filters, exclusions included, up to 10,000 licences) |

A revoked licence has no key left: `licence_revoked`. The CSV has the columns `licence_id,
product_code, customer_name, customer_email, key, state, issued_at, expires_at, notes, test,
price, currency` (`test` is `true` or `false`; `price` is a decimal with the currency's digits,
such as `19.99`, and both are empty without a price), with CRLF
line ends. A cell that a spreadsheet would run as a formula (starting with `=`, `+`, `-`, `@`, tab
or carriage return) starts with `'`.

## Activations

An activation is one computer using one licence. Device public keys never leave the server.

`GET /api/admin/activations` lists them, newest first:

| Parameter | Meaning |
|-----------|---------|
| `licence`, `product` | IDs |
| `state` | `active` or `revoked` |
| `q` | Part of the device name, platform or app version |
| `test` | `true`: only computers of test licences; `false`: only the others |
| `limit`, `after` | As everywhere |
| `expand` | `licence`, and inside it `licence.product`, `licence.customer`, `licence.active_activation` |

Each row has `id`, `licence`, `device_name`, `platform`, `app_version`, `activated_at`,
`last_checked_at`, `revoked_at` and `revocation_reason` (`reset`, `licence_revoked`, or `null` while active).

`POST /api/admin/activations/{id}/revoke` ends that activation, so the same key works on another
computer; a test licence's other computers go on. It is audited as `licence.reset` with the
`activation`. Answer: the activation. Errors: `not_found`,
`activation_revoked` (409) when it has already ended.

## Licence applications

```json
{
  "id": "0190…",
  "product": "0190…",
  "name": "Ana López",
  "email": "ana@example.com",
  "message": "For my class of 2027",
  "source": "web",
  "state": "approved",
  "created_at": "2027-01-10T09:00:00Z",
  "decided_at": "2027-01-10T11:30:00Z",
  "licence": "0190…",
  "rejection_reason": null,
  "key_collected_at": "2027-01-10T11:42:00Z"
}
```

`state` is `pending`, `approved` or `rejected`. `licence` is the licence the approval issued
(`null` before, and once that licence is deleted). Expandable: `product`, `licence`, and the
licence's own fields as `licence.product`, `licence.customer`, `licence.active_activation`. The
secret and its hash are never shown.

| Endpoint | Answer |
|----------|--------|
| `GET /api/admin/applications?state=&product=&q=` | A page, newest first. `q` matches part of the name or email |
| `GET /api/admin/applications/{id}` | The application |
| `POST /api/admin/applications/{id}/approve` | The application, approved. Body (all optional): `customer` (an existing customer's ID, or `{"name", "email"}` for a new one; none: no customer), `expires_at`, `internal_notes`, `price` (none unless given: an application is usually not a sale). Issues one licence for the application's product (audited as `licence.issued`, and `customer.created` for a new customer) and records `application.approved`, in one transaction |
| `POST /api/admin/applications/{id}/reject` | The application, rejected. Body: `reason` (optional, up to 500 characters, shown to the applicant). Audited as `application.rejected` |
| `DELETE /api/admin/applications/{id}` | `204`. Any state; an approved one's licence stays. Audited as `application.deleted` |
| `POST /api/admin/applications/bulk/reject` | `204`. `{"ids": […], "reason": "…"}`: all or nothing |
| `POST /api/admin/applications/bulk/delete` | `204`. `{"ids": […]}`: all or nothing |

Errors: `application_decided` (409, naming the `ids`) when approving or rejecting one that was
already decided; `not_found` (naming the `ids` in bulk); the issuing errors when approving
(`product_inactive`, `customer_email_taken`, `invalid_request`). Bulk requests take 1 to 1,000 IDs;
a repeated ID counts once. Decided applications are kept as history until deleted here;
deleting a customer deletes the applications whose licence is theirs and the ones sent from
their email address, waiting ones included.

## Purchases

Keys bought online (see the public `POST /api/v1/purchases`). Read only: purchases are history.

```json
{
  "id": "0190…", "product": "0190…", "customer": "0190…", "state": "paid",
  "quantity": 3, "unit_price": { "amount": 1999, "currency": "EUR" },
  "total": { "amount": 5997, "currency": "EUR" }, "method": "card", "provider": "stripe",
  "payment_ref": "pi_…", "created_at": "…", "paid_at": "…", "ended_at": null,
  "keys_collected_at": "…", "refunded": null, "refunded_at": null, "disputed_at": null,
  "dispute_lost_at": null, "licences": ["0190…", "0190…", "0190…"]
}
```

`state` is `pending`, `paid` or `ended`. `product` is `null` once the product was deleted, and
`customer` until the purchase is paid. `licences` are the licences it paid for that still exist,
oldest first; a paid purchase with none was paid after its product was deleted and needs a refund
at the provider. `refunded` is the total the provider refunded so far (a price, or `null`) and
`refunded_at` when it last grew; a total equal to `total` is a full refund, which revoked the
licences. `disputed_at` marks an open dispute (cleared when the seller wins it) and
`dispute_lost_at` one the seller lost, which revoked the licences. Refunds and disputes are made at
the provider and reported by it (audited as `purchase.refunded` and `purchase.disputed`); this API
never makes them. Expandable: `product`, `customer`. The secret and its hash are never shown.

| Endpoint | Answer |
|----------|--------|
| `GET /api/admin/purchases?state=&product=&q=&waiting=` | A page, newest first. `q` matches part of the customer's name or email; `waiting=true` keeps only what waits for you: open disputes, and paid purchases without licences whose money hasn't all gone back |
| `GET /api/admin/purchases/{id}` | The purchase; `purchase_unknown` (404) when there is none |

Each licence also names its `purchase` (an ID, or `null` when it wasn't bought online).

## Overview

`GET /api/admin/overview` returns the numbers for the dashboard's first page:

```json
{
  "active_products": 1, "inactive_products": 0,
  "unused": 12, "redeemed": 40, "revoked": 2,
  "active_computers": 40, "computers_checked_last_24h": 31, "checks_last_24h": 33,
  "last_backup": { "id": "0190…", "finished_at": "2027-01-15T03:00:12Z", "archive_name": "clavren-20270115.tar", "size_bytes": 20480 },
  "backup_overdue": false,
  "pending_applications": 3,
  "charged": [ { "currency": "EUR", "last_30_days": 5997, "total": 39980 } ],
  "unpriced": 4,
  "default_currency": "EUR",
  "payment_methods": []
}
```

`computers_checked_last_24h` counts computers in use that checked in (or activated) in the last 24
hours; `checks_last_24h` counts successful checks, by the hour (the current hour and the 23 before
it). Test licences, their computers and their checks are left out of every number.
`backup_overdue` is `true` when there is no backup or the last one is more than 48 hours old.
`pending_applications` counts the licence applications waiting for a decision. `charged` sums what
keys were charged, per currency (A to Z, in minor units, never converted): the licences issued in
the last 30 days and all of them; a free key counts as 0, revoked ones still count, deleted ones are
gone, and money that went back is taken off when it went back (a refund's amount, or a purchase's
whole total for a lost dispute, never more than its licences still count for). `unpriced` counts the licences with no recorded price. `default_currency` is
`CLAVREN_CURRENCY`, which the dashboard preselects for prices. `payment_methods` lists what buyers
can pay with, one per configured payment provider (`["card"]`…); empty while none is configured,
so no product can sell online.

## Updates

`GET /api/admin/updates`: the running version, the last check for a newer release, and the
current or last update. The check and the update are done by scripts on the server
([deployment.md](deployment.md#upgrading)); the server only reads what they write.

```json
{
  "running_version": "0.3.0",
  "checking": "on",
  "last_check": { "checked_at": "2027-01-15T14:02:00Z", "error": null, "note": null },
  "available": { "version": "0.4.0", "release_url": "https://github.com/Ran-n/clavren/releases/tag/v0.4.0", "published_at": "2027-01-15T10:00:00Z", "installable": true, "not_installable": null },
  "backup_drive_mounted": true,
  "update": null,
  "updater_installed": true,
  "can_install": true
}
```

- `checking`: `on`, `off` (`CLAVREN_UPDATE_SOURCE=off`: `last_check` and `available` are `null`)
  or `never_checked`.
- `last_check.error`: why the last check failed, in one English sentence; the release it knew
  before stays in `available`.
- `last_check.note`: when one forge failed and the other answered, which one ("GitHub didn't
  answer (the request timed out); checked GitLab."); otherwise `null`.
- `available`: set only for a release newer than `running_version`; `installable` once its
  bundle, checksum and signature are uploaded and the signature verifies against Clavren's
  release keys. Otherwise `not_installable` says why: `not_uploaded` (a file is missing) or
  `unsigned` (the signature doesn't verify); the dashboard then shows no Install button.
- `update`: `{version, state, stage, message, started_at, finished_at}` while it matters (running,
  or it was for a newer version than the one running). `state` is `running`, `succeeded` or
  `failed`; `stage` is `starting`, `downloading`, `checking`, `backing_up`, `installing` or
  `restarting`; `message` says what went wrong and what to do, in plain English. A request the
  updater hasn't picked up yet is `running` at `starting`; after two minutes it is `failed` (the
  path unit isn't running), and Update can be sent again.
- `updater_installed`: the root updater exists (an installation from a release bundle).
- `can_install`: an installable newer release, the updater, and no update running.

Errors: `update_file_unreadable` (500) when the last check's file can't be read (the message and the
log name it). An unreadable update status or request is logged and counts as absent.

`POST /api/admin/updates/check`: check now. Answers `202 {"requested": true}`; the result shows in
`last_check` a few seconds later. Errors: `updates_off` (409).

`POST /api/admin/updates/install` with `{"version": "0.4.0", "skip_backup": false}` (both
required, nothing else): install that release. Answers `202 {"requested": true}`, and audits
`server.update_requested` (entity type `server`, no ID) with `{"from", "to", "skip_backup"}`.
Errors, all 409: `updates_unsupported` (no updater), `update_running`, `update_not_available` (not
the available release, or not installable yet), `backup_required` (the backup drive isn't mounted
and `skip_backup` is `false`).

## Audit log

`GET /api/admin/audit` lists what admins and the application API did, newest first:

| Parameter | Meaning |
|-----------|---------|
| `action` | An action (`licence.revoked`) or a prefix ending in a dot (`licence.`) |
| `admin`, `entity` | IDs |
| `entity_type` | `licence`, `product`, `customer`, `application`, `purchase`, `activation`, `admin_user`, `device`, `api_token` or `server`: the entries whose action is about that kind of record; any other value lists nothing |
| `from`, `to` | RFC 3339 times; `from` included, `to` not |
| `limit`, `after` | As everywhere |
| `expand` | `admin_user` (`{id, username}`) |

Each entry has `id`, `admin_user` (`null` when no admin did it: an application, a buyer, a payment
provider, Clavren itself, a failed sign-in or `clavren-admin`), `action`, `entity_type`,
`entity_id`, `metadata`, `ip_address` and `created_at`. `entity_type` follows from the action
(`check.refused` is about an `activation`); an action this version doesn't know (written by a
newer one) reads as `unknown`. Entries are never changed or deleted.

## Backups

`GET /api/admin/backups` returns `{"data": [...]}`: the last 14 backup runs, newest first, each
with `id`, `finished_at`, `archive_name` and `size_bytes`. Backups are made by the backup timer
(see [deployment.md](deployment.md)); the server only reports them.

## Preferences

What the dashboard remembers for each admin, on any browser. `GET /api/admin/preferences` returns
them (the defaults until the admin saves any); `PUT /api/admin/preferences` replaces them and
returns what was saved.

```json
{
  "version": 1,
  "theme": "dark",
  "last_page": "/licences",
  "tables": {
    "licences": {
      "filters": { "state": "unused" }, "search": "López", "order": "expiry", "page_size": 25, "columns": ["key", "customer"],
      "issue": { "open": true, "product": "0190…", "quantity": 3, "expires_at": "2027-12-31" }
    }
  }
}
```

`issue` (the licences table only) is the Issue panel as the admin left it: whether it is open,
and the product, customer (by ID), quantity (1 to 1,000), expiry date and notes in it. They are kept
until the keys are issued; notes that hold a licence key are not.

`theme` is `system` (the default), `light` or `dark`. Tables are `licences`, `customers`,
`products`, `activations`, `applications`, `purchases`, `audit` and `backups`. `page_size` is 10–100; texts are up to 200
characters. Unknown fields, another `version`, and anything that reads as a licence key (in
`search` or a filter) are refused with `invalid_request`, so a key typed into a search box is
never stored.

---

## `clavren-admin`

Admins are managed on the server with `clavren-admin`, which reads the same `CLAVREN_*` variables
as the server. On the Pi, run it as the `clavren` user so it can read the master key.

| Command | What it does |
|---------|--------------|
| `create-admin <username>` | Asks for a password twice, shows a QR code (and the key, to type in by hand) for the authenticator app, and saves the admin only after a valid code. Prints 10 recovery codes |
| `reset-password <username>` | Same steps for an existing admin: new password, new authenticator, new recovery codes. Signs out all their sessions, removes their paired devices and revokes their API tokens |
| `disable-admin <username>` | Stops the admin signing in, ends their sessions, removes their paired devices and revokes their API tokens |
| `enable-admin <username>` | Lets a disabled admin sign in again |
| `list-admins` | Username, status, creation date and last sign-in of every admin |
| `--version` | Prints `Clavren X.Y.Z`, the same line as `clavren --version`, without reading any configuration |
| `show-public-key` | The token-signing public key in use (`v1`) and the next one, to embed in a new app version before switching `CLAVREN_SIGNING_KEY_VERSION` |

A new username has up to 63 characters: lowercase letters, digits, `.`, `_` and `-`, starting with
a letter or digit. The other commands find an admin's username whatever its case. Every change is
recorded in the audit log.
