// Selling a product's keys online from the Products page, on the flows server, whose stand-in
// payment provider takes cards: Sell online waits for a price above 0 and an active product, the
// buy link is copied while it sells, and Stop selling asks first. Results are checked through the API.

import { createProduct } from "./data";
import { expect, test } from "./fixtures";

test.use({ permissions: ["clipboard-read", "clipboard-write"] });

type Selling = { sells_online: boolean };

test("a product sells online once it has a price, and stops after asking", async ({ admin, api }) => {
  const product = await createProduct(api);
  await admin.goto("/admin/products");
  const row = admin.getByRole("row").filter({ hasText: product.name });
  const sell = row.getByRole("button", { name: "Sell online" });
  await expect(row.getByText("Not selling")).toBeVisible();
  await expect(sell).toBeDisabled();
  await expect(row.locator(".button-reason")).toHaveAttribute("title", "Set a price above 0 first");

  await api.call("PATCH", `/products/${product.id}`, { price: { amount: 0, currency: "EUR" } });
  await admin.reload();
  await expect(row.locator(".button-reason")).toHaveAttribute("title", "Set a price above 0 first");

  await api.call("PATCH", `/products/${product.id}`, { price: { amount: 1999, currency: "EUR" }, is_active: false });
  await admin.reload();
  await expect(row.locator(".button-reason")).toHaveAttribute("title", "Activate the product first");

  await api.call("PATCH", `/products/${product.id}`, { is_active: true });
  await admin.reload();
  await expect(sell).toBeEnabled();
  await sell.click();
  await expect(row.getByText("Selling", { exact: true })).toBeVisible();
  expect((await api.get<Selling>(`/products/${product.id}`)).sells_online).toBe(true);
  await row.getByRole("button", { name: "Copy buy link" }).click();
  await expect(row.getByRole("button", { name: "Copied" })).toBeVisible();
  expect(await admin.evaluate(() => navigator.clipboard.readText())).toMatch(new RegExp(`/buy\\?product=${product.code}$`));

  // Stop selling asks first; Cancel keeps it selling
  await row.getByRole("button", { name: "Stop selling" }).click();
  const strip = admin.getByText(`Stop selling ${product.name} online?`);
  await expect(strip).toBeVisible();
  await admin.getByRole("button", { name: "Cancel" }).click();
  await expect(strip).toHaveCount(0);
  expect((await api.get<Selling>(`/products/${product.id}`)).sells_online).toBe(true);
  await row.getByRole("button", { name: "Stop selling" }).click();
  await admin.getByRole("group", { name: "Stop selling" }).getByRole("button", { name: "Stop selling" }).click();
  await expect(row.getByText("Not selling")).toBeVisible();
  await expect(row.getByRole("button", { name: "Copy buy link" })).toHaveCount(0);
  expect((await api.get<Selling>(`/products/${product.id}`)).sells_online).toBe(false);
});

test("while a product sells, its price can't be cleared", async ({ admin, api }) => {
  const product = await createProduct(api);
  await api.call("PATCH", `/products/${product.id}`, { price: { amount: 1999, currency: "EUR" } });
  await api.call("PATCH", `/products/${product.id}`, { sells_online: true });
  await admin.goto("/admin/products");
  const row = admin.getByRole("row").filter({ hasText: product.name });
  await row.getByRole("button", { name: "Edit price per key" }).click();
  await row.getByLabel("price per key", { exact: true }).fill("");
  await row.getByLabel("price per key", { exact: true }).press("Enter");
  await expect(admin.getByRole("alert").filter({ hasText: "sells online" })).toBeVisible();
  expect((await api.get<{ price: unknown }>(`/products/${product.id}`)).price).toEqual({ amount: 1999, currency: "EUR" });
});
