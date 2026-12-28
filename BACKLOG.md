<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/13 19:46:08.759494
+ Revised: 	2026/12/29 00:32:30.592294
-->

# Backlog

Ideas worth keeping that aren't planned yet. Planned work lives in
`TODO.md`; nothing here is picked up by "do next". Items are light on
purpose: the full spec is written when an item is promoted to `TODO.md`,
against the code as it is then.

| To do | Backlog |
|:-----:|:-------:|
| **1** | **4** |

Next backlog number: 9

## Index

- [B5. Take Bitcoin into a watch-only wallet checked through public explorers](#b5-take-bitcoin-into-a-watch-only-wallet-checked-through-public-explorers)
- [B6. Take Monero into a view-only wallet on a public node](#b6-take-monero-into-a-view-only-wallet-on-a-public-node)
- [B7. Ignore a dispute's older report that arrives after it was won](#b7-ignore-a-disputes-older-report-that-arrives-after-it-was-won)
- [B8. Let Claude change things on the server, each time with the administrator's yes](#b8-let-claude-change-things-on-the-server-each-time-with-the-administrators-yes)

B5 and B6 (coins) were parked on 2026-11-13. Cards are built (Stripe); B5 comes before B6.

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
- **Conflicts with the Merchant of Record decision (Stripe Managed Payments):** no MoR takes coins, so every coin sale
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

## B7. Ignore a dispute's older report that arrives after it was won

**Added:** 2026-12-24
**Why:** Stripe doesn't promise its reports arrive in order. A won dispute clears `purchases.disputed_at`, so an
"opened" report of the same dispute that arrives later marks the purchase disputed again, for good.
**Goal:** a purchase whose dispute was won isn't shown as disputed because of an older report.

### Notes
- Found by reading the code, not seen happening. The keys aren't affected: only a lost dispute revokes them.
- `next_dispute` in `crates/clavren-server/src/purchases/refunds.rs` can't tell a late report from a new dispute, because
  nothing of a won one is kept. Keeping when it was decided, and comparing it with the report's own time, would.
- Stripe's events are read in `crates/clavren-server/src/payments/stripe/events.rs`; `created` is the time to compare.

## B8. Let Claude change things on the server, each time with the administrator's yes

**Added:** 2026-12-29
**Why:** `clavren-mcp` only reads, so approving an application or making a licence still means opening the dashboard.
**Goal:** the administrator asks Claude to approve or reject an application, make, revoke or extend a licence, and
nothing happens until they have said yes to that exact change.

### Notes
- Left out on purpose of 0.11.0, which built the reading tools first.
- An API token can't write anywhere (`Reader` in `crates/clavren-server/src/api_tokens/reader.rs`), and shouldn't start
  to: a second kind of token, which only proposes a change that the administrator confirms on the dashboard, keeps the
  yes on the server, where a message that fools Claude can't give it.
- A new licence's key must not reach Claude: show it on the dashboard, or send it to the customer.
