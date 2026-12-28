// Buying keys, on the flows server, whose stand-in payment provider reports every purchase paid at
// once and sends the buyer straight back: from the key page to the buy page, paying for three keys,
// and collecting them on the purchase's page. Refusals and the other states are fixed answers.

import type { Page } from "@playwright/test";
import { gl } from "../src/apply/locales/gl";
import { ownAddress } from "./applications-helpers";
import { createProduct } from "./data";
import { expect, test } from "./fixtures";
import { answerPurchase, purchaseStatus } from "./rendered-apply-helpers";
import type { AdminApi } from "./fixtures";

test.use({ permissions: ["clipboard-read", "clipboard-write"] });

/** A product selling online at €19.99. */
async function sellingProduct(api: AdminApi) {
  const product = await createProduct(api);
  await api.call("PATCH", `/products/${product.id}`, { price: { amount: 1999, currency: "EUR" } });
  await api.call("PATCH", `/products/${product.id}`, { sells_online: true });
  return product;
}

const keysOn = (page: Page) => page.locator("code.key");

test("a buyer pays for three keys and collects them", async ({ api, page }) => {
  const product = await sellingProduct(api);
  await ownAddress(page);
  await page.goto(`/apply?product=${product.code}`);
  await page.getByRole("link", { name: "Buy a key — €19.99" }).click();
  await expect(page).toHaveURL(new RegExp(`/buy\\?product=${product.code}$`));
  await expect(page.getByRole("heading", { name: `Buy a licence key for ${product.name}` })).toBeVisible();
  await expect(page.getByText("1 × €19.99 = €19.99")).toBeVisible();
  await page.getByLabel("How many keys").fill("3");
  await expect(page.getByText("3 × €19.99 = €59.97")).toBeVisible();
  await page.getByRole("button", { name: "Pay with card" }).click();

  // back from the provider: the address becomes the purchase's own page, with its secret
  await expect(page.getByText("Paid. Here are your 3 keys")).toBeVisible();
  await expect(page).toHaveURL(/\/buy\/status#[A-Za-z0-9_-]{43}$/);
  await expect(keysOn(page)).toHaveCount(3);
  const keys = await keysOn(page).allTextContents();
  await page.getByRole("button", { name: "Copy key" }).first().click();
  const clipboard = () => page.evaluate(() => navigator.clipboard.readText());
  await expect.poll(clipboard).toBe(keys[0]);
  await page.getByRole("button", { name: "Copy all keys" }).click();
  // the system clipboard may store the lines with its own line endings (CRLF on Windows)
  await expect.poll(async () => (await clipboard()).replace(/\r\n/g, "\n")).toBe(keys.join("\n"));

  // the bookmarked page shows the same keys
  await page.reload();
  await expect(keysOn(page)).toHaveText(keys);
  const licences = await api.get<{ data: unknown[] }>(`/licences?product=${product.id}`);
  expect(licences.data).toHaveLength(3);
});

test("a buyer who chose Galician comes back from paying in Galician", async ({ api, page }) => {
  const product = await sellingProduct(api);
  await ownAddress(page);
  await page.goto(`/buy?product=${product.code}&lang=gl`);
  await page.getByRole("button", { name: gl["buy.pay"] }).click();
  await expect(page).toHaveURL(/\/buy\/status\?lang=gl#[A-Za-z0-9_-]{43}$/);
  await expect(page.locator("html")).toHaveAttribute("lang", "gl");
  await expect(page.getByText(gl["purchase.paidOne"])).toBeVisible();
  await page.reload();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(gl["purchase.title"]);
});

test("a purchase kept before its language was still opens, in the browser's language", async ({ page }) => {
  const purchase = "00000000-0000-7000-8000-000000000008";
  let asked = "";
  await page.route("**/api/v1/purchases/status", (route) => {
    asked = (route.request().postDataJSON() as { secret: string }).secret;
    return route.fulfill({ json: purchaseStatus("paid") });
  });
  await page.goto("/buy/status");
  await page.evaluate((id) => localStorage.setItem(`clavren.purchase.${id}`, "kept-secret"), purchase);
  await page.goto(`/buy/status?purchase=${purchase}`);
  await expect(page.getByText("Paid. Here are your 3 keys")).toBeVisible();
  await expect(page).toHaveURL(/\/buy\/status#kept-secret$/);
  expect(asked).toBe("kept-secret");
});

test("the number of keys stays from 1 to 10", async ({ api, page }) => {
  const product = await sellingProduct(api);
  await page.goto(`/buy?product=${product.code}`);
  await expect(page.getByRole("button", { name: "One key fewer" })).toBeDisabled();
  await page.getByRole("button", { name: "One key more" }).click();
  await expect(page.getByLabel("How many keys")).toHaveValue("2");
  await page.getByLabel("How many keys").fill("10");
  await expect(page.getByRole("button", { name: "One key more" })).toBeDisabled();
  await page.getByLabel("How many keys").fill("11");
  await expect(page.getByText("Choose from 1 to 10 keys.").first()).toBeVisible();
  await expect(page.getByRole("button", { name: "Pay with card" })).toBeDisabled();
});

test("a product that doesn't sell online offers no buying", async ({ api, page }) => {
  const product = await createProduct(api);
  await api.call("PATCH", `/products/${product.id}`, { price: { amount: 1999, currency: "EUR" } });
  await page.goto(`/apply?product=${product.code}`);
  await expect(page.getByRole("heading", { name: `Get a licence key for ${product.name}` })).toBeVisible();
  await expect(page.getByRole("link", { name: /Buy a key/ })).toHaveCount(0);
  for (const code of [product.code, "no-such-product"]) {
    await page.goto(`/buy?product=${code}`);
    await expect(page.getByText("This product can't be bought online.")).toBeVisible();
    await expect(page.getByRole("button", { name: "Pay with card" })).toHaveCount(0);
  }
});

test("payments unavailable and too many attempts say so", async ({ api, page }) => {
  const product = await sellingProduct(api);
  await page.goto(`/buy?product=${product.code}`);
  const refuse = (status: number, error: string, headers: Record<string, string> = {}) =>
    page.route("**/api/v1/purchases", (route) => route.fulfill({ status, headers, json: { error, message: error, server_time: "2027-03-01T09:30:00Z" } }));
  await refuse(503, "payments_unavailable");
  await page.getByRole("button", { name: "Pay with card" }).click();
  await expect(page.getByRole("alert")).toHaveText("Payments are unavailable right now. Try again in a few minutes.");
  await page.unroute("**/api/v1/purchases");
  await refuse(429, "rate_limited", { "Retry-After": "120" });
  await page.getByRole("button", { name: "Pay with card" }).click();
  await expect(page.getByRole("alert")).toHaveText("Too many attempts from your network. Wait 2 minutes and try again.");
});

test("a purchase's page says when it ended, is unknown, or its link is incomplete", async ({ page }) => {
  await answerPurchase(page, 200, purchaseStatus("ended"));
  await page.goto("/buy/status#secret");
  await expect(page.getByText("This purchase wasn't paid. Nothing was charged.")).toBeVisible();
  await page.unroute("**/api/v1/purchases/status");

  await answerPurchase(page, 404, { error: "purchase_unknown", message: "no purchase has this secret", server_time: "2027-03-01T09:30:00Z" });
  await page.goto("/buy/status#other");
  await expect(page.getByRole("alert")).toHaveText("No purchase has this link. It may be mistyped.");

  await page.goto("/buy/status?purchase=00000000-0000-7000-8000-000000000009");
  await expect(page.getByRole("alert")).toHaveText(/This link is incomplete/);
  await expect(page.getByRole("alert")).toContainText("If you bought from inside the application, go back to it");
});

test("a purchase waiting for its payment asks again by itself", async ({ page }) => {
  let asked = 0;
  await page.route("**/api/v1/purchases/status", (route) => {
    asked += 1;
    return route.fulfill({ json: purchaseStatus(asked < 2 ? "pending" : "paid") });
  });
  await page.goto("/buy/status#secret");
  await expect(page.getByText("Waiting for the payment…")).toBeVisible();
  await expect(page.getByText("Paid. Here are your 3 keys")).toBeVisible({ timeout: 15_000 });
});

test("coming back from the payment provider to the page as it was left can pay again", async ({ api, page }) => {
  const purchase = "00000000-0000-7000-8000-000000000012";
  const product = await sellingProduct(api);
  await page.route("**/api/v1/purchases", (route) =>
    route.fulfill({ status: 201, json: { purchase, secret: purchase, checkout_url: "/not-there-yet", server_time: "2027-03-01T09:30:00Z" } }),
  );
  await page.route("**/not-there-yet", (route) => route.fulfill({ status: 204 })); // leaves the browser on this page
  await page.goto(`/buy?product=${product.code}`);
  const pay = page.getByRole("button", { name: "Pay with card" });
  await pay.click();
  await expect(pay).toBeDisabled();
  // what a browser that kept the page says when Back shows it again
  await page.evaluate(() => window.dispatchEvent(new PageTransitionEvent("pageshow", { persisted: true })));
  await expect(pay).toBeEnabled();
});
