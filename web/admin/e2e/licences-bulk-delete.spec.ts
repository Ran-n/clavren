// Bulk delete on the Licences page: the warning with the server's counts for a selection and for everything
// that matches, and a delete after signing in again in another tab. Checked through the API.

import { createProduct, issue } from "./data";
import { Device, expect, newSession, productFilter, settingsSaved, signedInPage, test } from "./fixtures";

test.use({ permissions: ["clipboard-read", "clipboard-write"] });

test("bulk delete warns with the server's counts, for a selection and for everything that matches", async ({ admin, api, request }) => {
  const product = await createProduct(api);
  const issued = (await issue(api, product.id, { quantity: 12 })).licences;
  await new Device("BULK-DELETE-PC").activate(request, product.code, issued[0]!.key, "203.0.113.42");
  await admin.goto("/admin/licences");
  await admin.getByLabel("Rows").selectOption("10");
  await productFilter(admin).selectOption({ label: product.name });
  const rows = admin.getByRole("row").filter({ hasText: product.name });
  await expect(rows).toHaveCount(10);
  const bar = admin.getByRole("region", { name: "Selected licences" });

  await admin.getByLabel("Rows").selectOption("25");
  await expect(rows).toHaveCount(12);
  await rows.filter({ hasText: "In use" }).getByLabel("Select this row").check();
  await rows.filter({ hasText: "Unused" }).first().getByLabel("Select this row").check();
  await bar.getByRole("button", { name: "Delete" }).click();
  const strip = bar.getByRole("group", { name: "Delete" });
  await expect(strip).toContainText("Delete 2 licences? 1 is in use: that computer locks at its next check.");
  await strip.getByRole("button", { name: "Cancel" }).click();
  await bar.getByRole("button", { name: "Clear selection" }).click();

  await admin.getByLabel("Rows").selectOption("10");
  await admin.getByLabel("Select every row on this page").check();
  await admin.getByRole("button", { name: "Select all that match the filter" }).click();
  await bar.getByRole("button", { name: "Delete" }).click();
  await expect(strip).toContainText("Delete 12 licences? 1 is in use");
  await strip.getByRole("button", { name: "Delete" }).click();
  await expect(admin.getByText("12 licences deleted.")).toBeVisible();
  await expect(admin.getByText("No licence matches.")).toBeVisible();
  expect((await api.get<{ data: unknown[] }>(`/licences?product=${product.id}`)).data).toHaveLength(0);
});

// The warning is about the licences ticked when Delete was pressed: with other ones ticked, it is gone.
test("changing the selection takes a bulk delete's warning away", async ({ admin, api }) => {
  const product = await createProduct(api);
  await issue(api, product.id, { quantity: 2 });
  await admin.goto("/admin/licences");
  await productFilter(admin).selectOption({ label: product.name });
  const ticks = admin.getByRole("row").filter({ hasText: product.name }).getByLabel("Select this row");
  await expect(ticks).toHaveCount(2);
  const bar = admin.getByRole("region", { name: "Selected licences" });
  const strip = bar.getByRole("group", { name: "Delete" });
  await ticks.nth(0).check();
  await bar.getByRole("button", { name: "Delete" }).click();
  await expect(strip).toContainText("Delete 1 licence?");
  await ticks.nth(1).check();
  await expect(strip).toHaveCount(0);
  await ticks.nth(0).uncheck();
  await expect(bar).toContainText("1 licence selected");
  await expect(strip).toHaveCount(0);
  await bar.getByRole("button", { name: "Delete" }).click();
  await expect(strip).toContainText("Delete 1 licence?");
  await ticks.nth(1).uncheck();
  await ticks.nth(0).check();
  await expect(strip, "it doesn't come back for another licence").toHaveCount(0);
  expect((await api.get<{ data: unknown[] }>(`/licences?product=${product.id}`)).data).toHaveLength(2);
});

// The retried request carries its body again: a bulk change after signing in again in another tab.
test("a bulk delete after signing in again in another tab deletes every selected licence", async ({ admin, api, request, credentials, baseURL }) => {
  const product = await createProduct(api);
  await issue(api, product.id, { quantity: 2 });
  await admin.goto("/admin/licences");
  await productFilter(admin).selectOption({ label: product.name });
  const rows = admin.getByRole("row").filter({ hasText: product.name });
  await expect(rows).toHaveCount(2);
  // once the filter is saved, Delete is the next change
  await settingsSaved(api, (settings) => settings.tables.licences?.filters?.product === product.id);
  const { username, password } = credentials.info;
  await signedInPage(admin, await newSession(request, username, password, credentials.recoveryCode()), baseURL as string);
  await admin.getByLabel("Select every row on this page").check();
  const bar = admin.getByRole("region", { name: "Selected licences" });
  await bar.getByRole("button", { name: "Delete" }).click();
  await bar.getByRole("group", { name: "Delete" }).getByRole("button", { name: "Delete" }).click();
  await expect(admin.getByText("2 licences deleted.")).toBeVisible();
  await expect(admin.getByText("This page is out of date")).toHaveCount(0);
  expect((await api.get<{ data: unknown[] }>(`/licences?product=${product.id}`)).data).toHaveLength(0);
});
