<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/03 16:07:10.331288
+ Revised: 	2026/12/24 19:44:21.426174
-->

# TODO

The planned work. Each item is self-contained: reading it alone is enough to
implement it fully, without asking anything. Work top to bottom unless an item
says otherwise. Ideas not planned yet live in `BACKLOG.md`.

| To do | Backlog |
|:-----:|:-------:|
| **1** | **3** |

Next item number: 59

## Index

- [57. Release selling with Stripe and set it up on the live server](#57-release-selling-with-stripe-and-set-it-up-on-the-live-server)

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

## 57. Release selling with Stripe and set it up on the live server

**[Blocked: needs the administrator's Stripe account activated, and prices]**

**Why:** the Stripe code passed every check in Stripe's sandbox on 2026-12-24 (a purchase, partial and full refunds,
an opened and a lost dispute, a buyer paying in dollars), but the live server runs 0.7.0, which can't sell.
**Goal:** Reixa's and avalio lite's key pages on the live server offer **Buy a key**.

### Behaviour
- As in `docs/spec.md` §2, Buying a key.

### Implementation
1. Release (`docs/development.md`, Building a release) and update the server.
2. The administrator activates the Stripe account and follows `docs/deployment.md`, Selling keys with Stripe. The live
   key is never handed over: it goes straight into the server's settings. Only a full-access key was tried in the
   sandbox: check that the first checkout opens with a key that has only **Checkout Sessions: Write**.
3. Set each product's price (not decided on 2026-12-24) and turn on **Sell online**.

### Tests
- None: no code.

### Docs
- `docs/deployment.md`: any step that differed.

### Done when
- [ ] The key page of a product on the live server offers **Buy a key**, and its checkout says "Sold through Link".
