<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/03 16:07:10.331288
+ Revised: 	2026/12/24 18:33:22.179121
-->

# TODO

The planned work. Each item is self-contained: reading it alone is enough to
implement it fully, without asking anything. Work top to bottom unless an item
says otherwise. Ideas not planned yet live in `BACKLOG.md`.

| To do | Backlog |
|:-----:|:-------:|
| **1** | **2** |

Next item number: 58

## Index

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

## 57. Check selling with a real Stripe account, then release it

**[Blocked: needs the administrator's Stripe account]**

**Why:** the Stripe code follows Stripe's documentation and is tested against a stand-in, never against Stripe.
Some answers can only come from Stripe itself.
**Goal:** a sandbox purchase gives a key, a refund takes it back, and the release with it is on the server.

### Behaviour
- As in `docs/spec.md` §2, Buying a key.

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
