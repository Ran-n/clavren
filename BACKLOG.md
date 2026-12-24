[//]: # ( ---------------------------------------------------------------------- )
[//]: # (+ Authors: 	Ran# <ran.hash@proton.me> )
[//]: # (+ Created: 	2026/11/13 19:46:08.759494 )
[//]: # (+ Revised: 	2026/11/23 10:48:12.459186 )
[//]: # ( ---------------------------------------------------------------------- )

# Backlog

Ideas worth keeping that aren't planned yet. Planned work lives in
`TODO.md`; nothing here is picked up by "do next". Items are light on
purpose: the full spec is written when an item is promoted to `TODO.md`,
against the code as it is then.

| To do | Backlog |
|:-----:|:-------:|
| **0** | **3** |

Next backlog number: 7

## Index

- [B1. Add Stripe Checkout with Managed Payments as the payment provider](#b1-add-stripe-checkout-with-managed-payments-as-the-payment-provider)
- [B5. Take Bitcoin into a watch-only wallet checked through public explorers](#b5-take-bitcoin-into-a-watch-only-wallet-checked-through-public-explorers)
- [B6. Take Monero into a view-only wallet on a public node](#b6-take-monero-into-a-view-only-wallet-on-a-public-node)

B1, B5 and B6 (payments) were parked on 2026-11-13 until the administrator decides how to take
payments. The provider-neutral parts (the old B2, B3 and B4) are built. What stays builds on each
other: B1 first, then B5, then B6.

## Using the backlog

- Write for someone who has never seen the conversation: what happens today,
  what is wrong with it, and the result wanted.
- Number new items with "Next backlog number" (B1, B2, …), add them at the
  end, then increase that number. Deleting leaves a gap; nothing is renumbered.
- Keep the Index in file order: one `- [B<n>. title](#anchor)` line per item;
  update it whenever an item is added, retitled or deleted.
- Keep the count table above the Index equal to the items here and in `TODO.md`,
  in both files.
- Screenshots go in `docs/todo/B<n>-<slug>.png`, linked from the item.
- To build an item, promote it: it becomes a full `TODO.md` item and leaves
  this file.
- Items older than 6 months get reviewed: keep, promote or drop.

## Template

```markdown
## B<n>. <short imperative title>

**Added:** YYYY-MM-DD
**Why:** what happens today and what is wrong with it.
**Goal:** the result, as the user will see it.

### Notes
- What is already known: files involved, constraints, related items, links.
```

---

## B1. Add Stripe Checkout with Managed Payments as the payment provider

**Added:** 2026-11-13
**Why:** second step of "charge per key" (decided 2026-11-12: record prices first, then sell
online; prices are already done). Today a buyer must pay somewhere else and wait for the
administrator to issue the key by hand.
**Goal:** a product marked **Sells online** can be bought through the public API: Clavren
creates a Stripe Checkout page for one to ten keys at the product's price, Stripe tells Clavren
when the payment went through, and Clavren issues the keys to a customer made from the buyer's
name and email, with the price recorded. The buyer collects the keys with a secret, as an
applicant collects an approved key.

### Notes
- **Split on 2026-11-23:** the provider-neutral part (purchases, fulfilment, the public purchase
  endpoints, `PaymentProvider`) was built first, because the administrator
  isn't sure about Stripe yet. What stays here is the Stripe adapter: its configuration, the
  Checkout Session call, the webhook and the manual test-mode checks below.
- **Stripe is the Merchant of Record** through Stripe Managed Payments (decided 2026-11-13: the
  administrator sells as a hobby and wants no VAT registration or returns). Chosen over Paddle
  (strict seller review, leans to businesses), Polar (dearer on non-US cards), Lemon Squeezy
  (being folded into Managed Payments) and Gumroad (10%): about 3.5% on top of Stripe's card fee,
  and it is one parameter (`managed_payments[enabled]=true`) on an ordinary Checkout Session.
  Stripe docs: `docs.stripe.com/payments/managed-payments` (eligibility, `…/update-checkout`,
  `…/how-it-works`). Never fall back to a session without `managed_payments` (that would make the
  administrator the seller unknowingly): answer 503 `payments_unavailable` instead.
- Hosted Checkout means Clavren never sees card numbers (no PCI work); two HTTPS calls and a
  webhook fit the Pi.
- **Providers behind one `PaymentProvider` interface** (Strategy): purchases, fulfilment, the
  status endpoint and tables are provider-neutral so B5 and B6 add coins without touching them,
  and another MoR stays possible if Stripe turns the account down.
- Config: `CLAVREN_STRIPE_SECRET_KEY` and `CLAVREN_STRIPE_WEBHOOK_SECRET`, both or neither (as the
  Turnstile keys); `CLAVREN_STRIPE_API_URL` for tests only (`https://` except loopback).
- Routes planned: `POST /api/v1/purchases` (`product`, `quantity` 1–10, `method` default `card`;
  answers `secret` + `checkout_url`; only the BLAKE3 hash of the secret stored);
  `POST /api/v1/payments/stripe` (webhook, raw body, HMAC-SHA256 `Stripe-Signature` with a 5-minute
  window: SHA-256 is Stripe's requirement, not a choice); `POST /api/v1/purchases/status`.
  Unknown, inactive, not-selling product or unconfigured method all read as 404
  `product_unavailable`. Rate limits as `applications/status` (`FailureLimiter` in `http/mod.rs`).
- Session details: tax code `txcd_10202000`, `tax_behavior=inclusive` (EU consumer prices include
  VAT; the recorded licence price is what the buyer paid), `Idempotency-Key` = purchase ID,
  `Stripe-Version` pinned to `2026-04-22.dahlia`; Managed Payments refuses `automatic_tax`,
  `tax_id_collection`, `invoice_creation`, `payment_method_types`, `customer_update[…]`,
  `shipping_…`, `payment_intent_data.receipt_email`.
- Fulfilment is idempotent (Stripe resends events), reuses a customer by email ignoring case,
  issues even for a product deactivated after checkout (the buyer paid), and marks paid with no
  licences if the product was deleted. Pending purchases are deleted by housekeeping after 48 h.
- Schema idea: `products.sells_online` (needs a price above 0), table `purchases` (product, quantity,
  unit price, secret hash, provider + checkout/payment references, customer, created/paid/ended),
  `licenses.purchase_id`. No buyer name or email on `purchases`: they live on the customer, so
  deleting a customer still erases them (`docs/spec.md` §7). Payment records outlive products.
- Touches: `config/`, `audit/mod.rs` (`Actor.admin_id` becomes optional for system work),
  `licences/issue.rs` (move the `is_active` check out of `issue_in`), `products/mod.rs`,
  `maintenance.rs`, `http/error.rs`, a new `purchases/` module; `hmac` and `sha2` crates.
- `docs/spec.md` §1 lists selling as out of scope today: change it first when building.
- Manual test to do when built: in Stripe test mode, check the seller shows as Link, the total
  equals the price, `charge.refunded` / `charge.dispute.*` reach the webhook for Managed Payments
  payments (they call `purchases::refunded`, with the total
  refunded so far, and `purchases::disputed`), and whether the `#secret` fragment survives the redirect (the buy
  page keeps the secret in `localStorage` either way).
- Out of scope: the pages, the Purchases page, acting on refunds, and buying from the client (all built),
  coins (B5, B6), other providers, coupons, subscriptions, any tax handling in Clavren, emailing
  keys (Clavren sends no email).

## B5. Take Bitcoin into a watch-only wallet checked through public explorers

**Added:** 2026-11-13
**Why:** the administrator wanted to be paid in Bitcoin and Monero as well as by card (2026-11-12,
then deferred the same day). The BTCPay Server plan was replaced on 2026-11-13 by watching the
administrator's own wallets through public services: the Pi 3B+ can't hold nodes, a VPS costs
about €5–15 a month, and the old laptop may not cope.
**Goal:** the buy page offers **Pay with Bitcoin** beside **Pay with card**; Clavren shows its own
payment page with a fresh address, the amount in BTC at the current rate and a QR code, and issues
the keys once the payment has one confirmation on two explorers.

### Notes
- **Conflicts with the Merchant of Record decision (B1):** no MoR takes coins, so every coin sale
  makes the administrator the seller, with VAT and returns. Raise it first when promoting (coins
  with the tax work, coins as donations with no key, or drop coins).
- Watch-only: Clavren holds only the BIP84 zpub (`CLAVREN_BTC_ZPUB`), so nothing can be spent.
  Two independent Esplora explorers (default mempool.space and blockstream.info) must agree before
  acting, since one could lie or err; the privacy cost is that both see the addresses and the Pi's IP.
- Rates from two sources (Kraken, CoinGecko), within 2% of each other, using the higher; cached
  60 s; EUR products only. Price held 30 minutes; amount rounded up to the satoshi.
- Fresh address per purchase from a database sequence, never reused; tell the administrator to set
  Sparrow's gap limit to 1000 so expired purchases' addresses don't hide payments.
- A background watcher (beside `maintenance::spawn`, same `CancellationToken`) every 60 s; states
  Seen → Paid (one confirmation is enough for a key's price) → or Ended with `partly_paid` /
  `paid_late` for the administrator to settle by hand. Coin buyers stay anonymous (no customer,
  no email asked).
- Coin-neutral pieces (`/buy/pay` page, watcher with a `CoinWatcher` trait, `rates.rs`, payment
  issues) are built here so B6 only adds Monero. `rust-bitcoin` for derivation; QR drawn in the
  browser (`qrcode` npm). Test against the BIP84 vectors; manual test on testnet.
- Buy page: card stays primary, coins secondary on their own rows.
- Out of scope: Lightning (needs a hot wallet), other coins, Tor, running a node, hosted processors.

## B6. Take Monero into a view-only wallet on a public node

**Added:** 2026-11-13
**Why:** the second coin, after B5 (which builds the pay page, watcher, rates and payment
issues). Monero hides amounts and addresses, so explorers can't report payments.
**Goal:** the buy page offers **Pay with Monero**; the pay page shows a fresh subaddress, the
amount in XMR and a QR code; after 10 confirmations, checked on two nodes, the keys are issued.

### Notes
- Same Merchant of Record conflict as B5: raise it first.
- `monero-wallet-rpc` (official `linux-armv8` release, hash-checked) on the Pi as a systemd service
  `clavren-monero-wallet`, loopback-only RPC with a login, holding a **view-only** wallet (primary
  address + private view key, restore height of setup day) on a **public remote node**, not
  `--trusted-daemon`. The view key never leaves the Pi; the node sees only the IP and sync times.
- Every payment is confirmed on a second independent node (`get_transactions`) before issuing;
  never issue on one node. 10 confirmations (Monero's lock time).
- Config: `CLAVREN_XMR_WALLET_RPC`, `CLAVREN_XMR_RPC_LOGIN`, `CLAVREN_XMR_CHECK_NODE`, all or none.
  Nodes from `monero.fail` with SSL, run by different people.
- Rates: CoinGecko plus a second XMR/EUR source (Kraken dropped Monero for EU clients in 2024;
  check what still lists it when building).
- From July 2027 EU-regulated exchanges may stop handling Monero (EU AML regulation).
- `deploy/install.sh` installs the service disabled; the wallet binary is downloaded, not shipped.
- Out of scope: running `monerod`, Monero refunds (by hand), Tor.
