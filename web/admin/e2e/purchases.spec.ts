// The Purchases page on the flows server, whose stand-in payment provider reports every purchase
// paid at once: a purchase made on the buy page shows as paid with its three keys' licences, the
// state filter and the search narrow the list and are remembered, a column can be hidden, and a licence bought online says
// so on its page.

import { ownAddress } from "./applications-helpers";
import { createProduct } from "./data";
import { expect, settingsSaved, test } from "./fixtures";

test("a purchase shows on the Purchases page with its keys, and the filters are remembered", async ({ admin, api, browser }) => {
  const product = await createProduct(api);
  await api.call("PATCH", `/products/${product.id}`, { price: { amount: 1999, currency: "EUR" } });
  await api.call("PATCH", `/products/${product.id}`, { sells_online: true });
  const buyer = await browser.newPage();
  await ownAddress(buyer);
  await buyer.goto(`/buy?product=${product.code}`);
  await buyer.getByLabel("How many keys").fill("3");
  await buyer.getByRole("button", { name: "Pay with card" }).click();
  await expect(buyer.getByText("Paid. Here are your 3 keys")).toBeVisible();
  await buyer.close();

  await admin.goto("/admin/purchases");
  const row = admin.getByRole("row").filter({ hasText: product.name }).first();
  await expect(row.getByText("Paid", { exact: true })).toBeVisible();
  await expect(row.getByText("€59.97")).toBeVisible();
  await expect(row.getByText("buyer@example.com")).toBeVisible();
  await expect(row.getByRole("link", { name: /^Key \d+$/ })).toHaveCount(3);
  await expect(row.getByText(/^Collected /)).toBeVisible();

  await admin.getByLabel("State").selectOption("pending");
  await expect(admin.getByRole("row").filter({ hasText: product.name })).toHaveCount(0);
  await admin.reload();
  await expect(admin.getByLabel("State")).toHaveValue("pending");
  await admin.getByLabel("State").selectOption("paid");
  await admin.getByLabel("Search by customer name or email").fill("buyer@example");
  await expect(row).toBeVisible();
  await admin.getByLabel("Search by customer name or email").fill("nobody-like-this");
  await expect(admin.getByText("No purchase matches.")).toBeVisible();
  await admin.getByLabel("Search by customer name or email").fill("");
  await admin.getByLabel("State").selectOption("all");

  // the secondary columns can be hidden, and stay so
  const columns = admin.locator(".column-picker");
  await columns.locator("summary").click();
  await expect(columns.getByRole("checkbox")).toHaveCount(7);
  await columns.getByLabel("Payment").uncheck();
  await expect(admin.getByRole("columnheader", { name: "Payment" })).toHaveCount(0);
  await expect(admin.getByRole("columnheader", { name: "Total" })).toBeVisible();
  await settingsSaved(api, ({ tables }) => tables["purchases"]?.columns?.includes("payment") === false);
  await admin.reload();
  await expect(row).toBeVisible();
  await expect(admin.getByRole("columnheader", { name: "Payment" })).toHaveCount(0);

  await row.getByRole("link", { name: "Key 1" }).click();
  await expect(admin.getByRole("link", { name: "Bought online" })).toBeVisible();
});
