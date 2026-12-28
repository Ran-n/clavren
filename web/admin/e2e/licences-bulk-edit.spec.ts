// Bulk edits on the Licences page: the bulk bar changing every selected licence's notes, its expiry date and
// its price (test licences keep none). Results are checked through the API.

import { createProduct, issue, licence, unique } from "./data";
import { expect, productFilter, test } from "./fixtures";

test.use({ permissions: ["clipboard-read", "clipboard-write"] });

test("bulk actions change every selected licence", async ({ admin, api }) => {
  const product = await createProduct(api);
  const customer = unique("Bulk customer");
  const issued = (await issue(api, product.id, { customer: { name: customer }, quantity: 3 })).licences;
  await admin.goto("/admin/licences");
  // The search applies a moment after typing; until then the rows on screen are the unfiltered list.
  const searched = admin.waitForResponse((response) => response.url().includes(`q=${encodeURIComponent(customer).replaceAll("%20", "+")}`));
  await admin.getByLabel("Search by key, customer or licence ID").fill(customer);
  await searched;
  const rows = admin.getByRole("row").filter({ hasText: customer });
  await expect(rows).toHaveCount(3);
  await rows.nth(0).getByLabel("Select this row").check();
  await rows.nth(1).getByLabel("Select this row").check();

  const bar = admin.getByRole("region", { name: "Selected licences" });
  await expect(bar).toContainText("2 licences selected");
  await bar.getByRole("button", { name: "Edit notes" }).click();
  await bar.getByLabel("New notes (empty: none)").fill("Renewed");
  await bar.getByRole("button", { name: "Apply" }).click();
  await expect(admin.getByText("2 licences updated.")).toBeVisible();
  await expect(rows.filter({ hasText: "Renewed" })).toHaveCount(2); // the list has reloaded with the change

  await rows.nth(0).getByLabel("Select this row").check();
  await expect(bar).toContainText("1 licence selected");
  await rows.nth(1).getByLabel("Select this row").check();
  await expect(bar).toContainText("2 licences selected");
  await bar.getByRole("button", { name: "Revoke" }).click();
  await bar.getByLabel("Reason (optional)").fill("Refunded");
  await bar.getByRole("group", { name: "Revoke" }).getByRole("button", { name: "Revoke" }).click();
  await expect(admin.getByText("2 licences revoked.")).toBeVisible();

  const states = await Promise.all(issued.map((one) => licence(api, one.id)));
  const changed = states.filter((one) => one.state === "revoked");
  expect(changed).toHaveLength(2);
  changed.forEach((one) => expect([one.internal_notes, one.revocation_reason]).toEqual(["Renewed", "Refunded"]));
  expect(states.filter((one) => one.state === "unused")).toHaveLength(1);
});

test("the bulk bar sets one expiry date on the selected licences, or none", async ({ admin, api }) => {
  const product = await createProduct(api);
  const issued = (await issue(api, product.id, { quantity: 3, expires_at: "2028-01-31T23:59:59Z" })).licences;
  await admin.goto("/admin/licences");
  await productFilter(admin).selectOption({ label: product.name });
  const rows = admin.getByRole("row").filter({ hasText: "31 Jan 2028" });
  await expect(rows).toHaveCount(3);
  const bar = admin.getByRole("region", { name: "Selected licences" });
  const expiries = async () => (await Promise.all(issued.map((one) => licence(api, one.id)))).map((one) => one.expires_at).sort();

  await rows.nth(0).getByLabel("Select this row").check();
  await rows.nth(1).getByLabel("Select this row").check();
  await bar.getByRole("button", { name: "Edit expiry" }).click();
  await bar.getByLabel("New expiry (empty: permanent)").fill("2029-02-28");
  await bar.getByRole("button", { name: "Apply" }).click();
  await expect(admin.getByText("2 licences updated.")).toBeVisible();
  await expect(admin.getByRole("row").filter({ hasText: "28 Feb 2029" })).toHaveCount(2);
  expect(await expiries()).toEqual(["2028-01-31T23:59:59Z", "2029-02-28T23:59:59Z", "2029-02-28T23:59:59Z"]);

  // a date typed halfway is refused: nothing is sent
  await rows.getByLabel("Select this row").check();
  await bar.getByRole("button", { name: "Edit expiry" }).click();
  const field = bar.getByLabel("New expiry (empty: permanent)");
  await field.fill("2030-05-05");
  await field.press("Delete");
  await bar.getByRole("button", { name: "Apply" }).click();
  await expect(field).toBeFocused(); // the browser says there what is missing
  expect(await expiries()).toEqual(["2028-01-31T23:59:59Z", "2029-02-28T23:59:59Z", "2029-02-28T23:59:59Z"]);
  await bar.getByRole("button", { name: "Cancel" }).click();
  await rows.getByLabel("Select this row").uncheck();

  // an empty date makes them permanent
  await rows.getByLabel("Select this row").check();
  await bar.getByRole("button", { name: "Edit expiry" }).click();
  await bar.getByRole("button", { name: "Apply" }).click();
  await expect(admin.getByText("1 licence updated.")).toBeVisible();
  await expect(rows).toHaveCount(0);
  expect(await expiries()).toEqual(["2029-02-28T23:59:59Z", "2029-02-28T23:59:59Z", null]);
});

test("the bulk bar sets a price on the selected licences, keeping test licences without one", async ({ admin, api }) => {
  const product = await createProduct(api);
  await issue(api, product.id, { quantity: 2 });
  await api.call("POST", "/licences", { product: product.id, test: true });
  await admin.goto(`/admin/licences?product=${product.id}`);
  const rows = admin.getByRole("row").filter({ hasText: product.name });
  await expect(rows).toHaveCount(3);
  for (const index of [0, 1, 2]) await rows.nth(index).getByLabel("Select this row").check();
  const bar = admin.getByRole("region", { name: "Selected licences" });
  await bar.getByRole("button", { name: "Edit price" }).click();
  await bar.getByLabel("New price", { exact: true }).fill("9.50");
  await bar.getByRole("button", { name: "Apply" }).click();
  await expect(admin.getByRole("status")).toHaveText("2 licences updated. 1 test licence kept no price.");
  const { data } = await api.get<{ data: { is_test: boolean; price: unknown }[] }>(`/licences?product=${product.id}`);
  for (const licence of data) {
    expect(licence.price).toEqual(licence.is_test ? null : { amount: 950, currency: "EUR" });
  }
});
