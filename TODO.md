<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/03 16:07:10.331288
+ Revised: 	2026/12/24 17:30:03.807970
-->

# TODO

The planned work. Each item is self-contained: reading it alone is enough to
implement it fully, without asking anything. Work top to bottom unless an item
says otherwise. Ideas not planned yet live in `BACKLOG.md`.

| To do | Backlog |
|:-----:|:-------:|
| **2** | **2** |

Next item number: 58

## Index

- [56. List every product on a public front page](#56-list-every-product-on-a-public-front-page)
- [57. Check selling with a real Stripe account, then release it](#57-check-selling-with-a-real-stripe-account-then-release-it)

## Adding an item

- Write for someone who has never seen the conversation: what happens today,
  what should happen instead, and why each non-obvious decision was made.
- Be concrete: real file paths, names, sizes, colours, keys. No open "maybe";
  if the implementer must choose, say how to choose and how to check.
- Use the template below. Implementation is a numbered list of steps in the
  order to do them; Done when is a checklist.
- Number it with "Next item number" above, then increase that number.
- File order is priority: the first item is the next one to do.
- Numbers ascend in file order. Deleting leaves a gap; when adding at the top
  or moving an item breaks the order, renumber every item in file order (from
  the lowest number in use) and update every reference to them.
- Keep the Index in file order: one `- [<n>. title](#anchor)` line per item;
  update it whenever an item is added, retitled, moved or deleted.
- Keep the count table above the Index equal to the items here and in
  `BACKLOG.md`, in both files; update it whenever an item is added, deleted,
  promoted or parked.
- Screenshots go in `docs/todo/<n>-<slug>.png`, linked from the item.
- Split anything bigger than one sitting into items that ship alone.

## Implementing an item

1. Read the whole item and every file it names; check `git status` first.
2. If the code has drifted from the item, adapt and note it; if the item
   contradicts a newer decision, ask before building.
3. Do the Implementation steps in order.
4. Write the listed tests, plus any others the change needs.
5. Lint, format, update file headers and run the full test suite until clean.
6. For visible changes, run the app and check it in the states the item names.
7. Update the listed docs; write the changelog line when committing.
8. Tick every Done when line, with evidence.
9. Delete the item, its Index line and its screenshots; add follow-up work as
   new items (here if it's planned, in `BACKLOG.md` if not).

## Template

```markdown
## <n>. <short imperative title>

**Why:** what happens today and what is wrong with it.
**Goal:** the result, as the user will see it.

### Behaviour
- One bullet per case, edge cases included.

### Out of scope
- What this item deliberately doesn't change.

### Implementation
1. `<path>`: what changes and why.

### Tests
- `<test file>`: each case and what it proves.

### Docs
- `<doc file>`: what to change. Changelog: "<line>".

### Done when
- [ ] Checkable result.
```

---

## 56. List every product on a public front page

**Why:** someone who wants a key has to know the address of the app's own key page
(`/apply?product=<code>`). The address people would type, `clavren.breren.com/`, opens the administrator's sign-in.
The owner wants a place where a visitor sees every app that needs a key and picks one (decided 2026-12-24).
**Goal:** `/` lists the products, each with its logo, name, one line and price; picking one opens its key page, which
carries the same logo. Coming from an app or from breren.com still goes straight to that app's key page.

### Behaviour
- `/` is public. It lists the active products that take applications or sell online, by name. None: "No app takes
  key requests right now."
- Each entry shows the logo, name, description and price ("€19.99 per key"; no price is shown when none is set) and
  leads to `/apply?product=<code>`.
- The key page shows the logo and a link to the app's page on breren.com. It stays small: **screenshots and long
  texts live only on breren.com**, so nothing is written twice.
- English, Galician and Spanish, `?lang=` and light/dark, as the other public pages.
- The dashboard moves under `/admin`; its old addresses (`/licences`, `/products`…) redirect there.

### Out of scope
- A cart, accounts for buyers, and the payment provider (item 57).

### Implementation
1. `docs/spec.md` §1 says shops listing every product are out of scope: change it, and §2 and §8, first.
2. `migrations/`: `products` gains `logo_svg` and `website_url` (both nullable), edited on the Products page. Serve a
   logo from its own address with a strict `Content-Security-Policy` and show it only through `<img>`, because an SVG
   can carry scripts.
3. `crates/clavren-server/src/applications/public_routes.rs`: a public list of those products; add the two fields
   and the price to the single-product answer.
4. `crates/clavren-server/src/dashboard.rs`: serve `apply.html` for `/` and the dashboard under `/admin`.
5. `web/admin/src/apply/`: the front page, and the logo and link on `KeyPage.tsx`; texts in every `locales/` file.

### Tests
- Server: only active, open or selling products are listed; an inactive one never is; a logo with a script is
  served so it can't run; old dashboard addresses redirect.
- `web/admin/e2e/`: list, empty list, picking a product, three languages, and baselines in light/dark, desktop/phone.

### Docs
- `docs/api.md`, `docs/client-integration.md`. Changelog: "A public front page lists the apps that need a key".

### Done when
- [ ] A visitor at `/` reaches any app's key page in one click, and no screenshot or long text is kept in Clavren.
- [ ] The dashboard works under `/admin`, and its old addresses still lead there.

## 57. Check selling with a real Stripe account, then release it

**[Blocked: needs the administrator's Stripe account]**

**Why:** the Stripe code follows Stripe's documentation and is tested against a stand-in, never against Stripe.
Some answers can only come from Stripe itself.
**Goal:** a sandbox purchase gives a key, a refund takes it back, and the release with it is on the server.

### Behaviour
- As in `docs/spec.md` §2, Buying a key.

### Out of scope
- The public front page (item 56).

### Implementation
1. The administrator creates the account and a sandbox key (`docs/deployment.md`, Selling keys with Stripe).
2. Run Clavren locally with the sandbox key and `stripe listen --forward-to localhost:8080/api/v1/payments/stripe`,
   whose printed `whsec_…` is the webhook secret. Give a product a price and sell it.
3. Buy with card `4242 4242 4242 4242`, and check:
   - the checkout answer has `managed_payments.enabled`, the page says "Sold through Link", and the total equals the price;
   - the keys show on the purchase's page, and the `#secret` in its address survives coming back from Stripe;
   - a partial refund keeps the keys and a full one revokes them;
   - `charge.dispute.created` arrives (card `4000 0000 0000 0259`), and a lost dispute revokes the keys;
   - paying from another country (email with `+location_US`) records the price in euros and refunds in full.
4. Correct what differs, with a test that has Stripe's real answer.
5. Release, update the server, repeat the setup with the real account and turn on **Sell online**.

### Tests
- `crates/clavren-server/tests/stripe/`: whatever step 3 shows to be different.

### Docs
- `docs/deployment.md`: any step that differed.

### Done when
- [ ] Every line of step 3 was seen in the sandbox.
- [ ] The key page of a product on the live server offers **Buy a key**.
