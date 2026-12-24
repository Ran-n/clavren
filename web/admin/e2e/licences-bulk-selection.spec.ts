// The Licences page's selection and filters in bulk: the filters that hide what they name (in the list and in
// the CSV), and a selection kept when one row is unticked.

import { readFileSync } from "node:fs";
import { createProduct, issue, unique } from "./data";
import { Device, expect, productFilter, test } from "./fixtures";

test.use({ permissions: ["clipboard-read", "clipboard-write"] });

test("filters hide what they name, in the list, in bulk and in the CSV", async ({ admin, api, request }) => {
  const product = await createProduct(api);
  const [kept, hidden] = [unique("Kept customer"), unique("Hidden customer")];
  const licences = (await issue(api, product.id, { customer: { name: kept }, quantity: 12 })).licences;
  await issue(api, product.id, { customer: { name: hidden } });
  await api.call("POST", `/licences/${licences[0]!.id}/revoke`, {});
  await new Device("EXCEPT-PC").activate(request, product.code, licences[1]!.key, "203.0.113.31");
  await admin.goto("/admin/licences");
  await admin.getByLabel("Rows").selectOption("25");
  await productFilter(admin).selectOption({ label: product.name });
  const rows = admin.getByRole("row").filter({ hasText: product.name });
  await expect(rows).toHaveCount(13);

  await admin.getByLabel("State").selectOption({ label: "Except revoked" });
  await expect(rows).toHaveCount(12);
  await expect(rows.filter({ hasText: "Revoked" })).toHaveCount(0);
  await expect(rows.filter({ hasText: "In use" })).toHaveCount(1);
  await expect(rows.filter({ hasText: "Unused" })).toHaveCount(11);

  await admin.getByLabel("Hide key, customer or licence ID").fill(hidden);
  await expect(rows.filter({ hasText: hidden })).toHaveCount(0);
  await expect(rows).toHaveCount(11);

  await admin.getByLabel("Rows").selectOption("10");
  await expect(rows).toHaveCount(10);
  await admin.getByLabel("Select every row on this page").check();
  await admin.getByRole("button", { name: "Select all that match the filter" }).click();
  const download = admin.waitForEvent("download");
  await admin.getByRole("region", { name: "Selected licences" }).getByRole("button", { name: "Export CSV" }).click();
  const csv = readFileSync(await (await download).path(), "utf8").trim().split("\r\n").slice(1);
  expect(csv).toHaveLength(11);
  csv.forEach((line) => expect(line).not.toMatch(/,revoked,|Hidden customer/));
});

// Regression: unticking one row while "all that match" was selected unticked every other row.
test("unticking a row of all that match keeps the rest of the page ticked", async ({ admin, api }) => {
  const product = await createProduct(api);
  await issue(api, product.id, { quantity: 12 });
  await admin.goto("/admin/licences");
  await productFilter(admin).selectOption({ label: product.name });
  await admin.getByLabel("Rows").selectOption("10");
  const boxes = admin.getByRole("table", { name: "Licences" }).getByLabel("Select this row");
  await expect(boxes).toHaveCount(10);
  await admin.getByLabel("Select every row on this page").check();
  await admin.getByRole("button", { name: "Select all that match the filter" }).click();
  await admin.getByRole("navigation", { name: "Table pages" }).getByRole("button", { name: "Next" }).click();
  await expect(boxes).toHaveCount(2);
  await expect(boxes.first()).toBeChecked();
  await boxes.first().uncheck();
  await expect(boxes.first()).not.toBeChecked();
  await expect(boxes.nth(1)).toBeChecked();
  await admin.getByRole("navigation", { name: "Table pages" }).getByRole("button", { name: "Previous" }).click();
  await expect(boxes).toHaveCount(10);
  for (let index = 0; index < 10; index += 1) await expect(boxes.nth(index)).toBeChecked();

  // the bulk action takes every matching licence but the one left out
  const bar = admin.getByRole("region", { name: "Selected licences" });
  await expect(bar).toContainText("except 1 unticked licence");
  const download = admin.waitForEvent("download");
  await bar.getByRole("button", { name: "Export CSV" }).click();
  const csv = readFileSync(await (await download).path(), "utf8").trim().split("\r\n").slice(1);
  expect(csv).toHaveLength(11);
});
