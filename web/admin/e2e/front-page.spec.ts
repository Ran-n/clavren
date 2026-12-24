// The public front page at `/`: the products someone can get a key for, one click from each one's key
// page, in the visitor's language; a product's logo and website, set on the Products page and shown
// on the public ones; and the dashboard's old addresses. Results are checked through the API.

import { createProduct } from "./data";
import { openProduct, ownAddress } from "./applications-helpers";
import { expect, lastPageSaved, test } from "./fixtures";

const LOGO = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><rect width="8" height="8" fill="#2f54d6"/></svg>`;
const file = (name: string, text: string) => ({ name, mimeType: "image/svg+xml", buffer: Buffer.from(text) });

test("the front page leads to a product's key page in one click", async ({ api, page }) => {
  const open = await openProduct(api);
  await api.call("PATCH", `/products/${open.id}`, { description: "Marks for one teacher", price: { amount: 1999, currency: "EUR" } });
  const closed = await createProduct(api);
  await ownAddress(page);
  await page.goto("/");
  await expect(page).toHaveTitle("Get a licence key");
  const entry = page.getByRole("link", { name: new RegExp(open.name) });
  await expect(entry).toContainText("Marks for one teacher");
  await expect(entry).toContainText("€19.99 per key");
  await expect(page.getByText(closed.name)).toHaveCount(0);
  await entry.click();
  await expect(page).toHaveURL(new RegExp(`/apply\\?product=${open.code}$`));
  await expect(page.getByRole("heading", { name: `Get a licence key for ${open.name}` })).toBeVisible();
});

test("the front page follows the language and keeps the one the address chose", async ({ api, browser }) => {
  const product = await openProduct(api);
  await api.call("PATCH", `/products/${product.id}`, { price: { amount: 1999, currency: "EUR" } });
  const context = await browser.newContext({ locale: "gl-ES" });
  const page = await context.newPage();
  await page.goto("/");
  await expect(page.getByText("Escolle a aplicación para a que precisas unha clave.")).toBeVisible();
  await expect(page.getByRole("link", { name: new RegExp(product.name) })).toContainText(/19,99\s€ por clave/);
  await page.goto("/?lang=es");
  await expect(page.getByText("Elige la aplicación para la que necesitas una clave.")).toBeVisible();
  await page.getByRole("link", { name: new RegExp(product.name) }).click();
  await expect(page).toHaveURL(new RegExp(`/apply\\?lang=es&product=${product.code}$`));
  await context.close();
});

test("the front page with nothing to list, and with no server", async ({ page }) => {
  await page.route("**/api/v1/applications/products", (route) => route.fulfill({ json: { products: [], server_time: "2027-03-01T09:30:00Z" } }));
  await page.goto("/");
  await expect(page.getByText("No app takes key requests right now.")).toBeVisible();
  await page.unroute("**/api/v1/applications/products");
  await page.route("**/api/v1/applications/products", (route) => route.abort());
  await page.reload();
  await expect(page.getByRole("alert")).toHaveText("The licence server can't be reached. Check your connection and try again.");
});

test("an address with no page says so and leads to the front page", async ({ page }) => {
  const answer = await page.goto("/nothing?lang=gl");
  expect(answer?.status()).toBe(404);
  await expect(page.getByRole("heading", { name: "Aquí non hai ningunha páxina" })).toBeVisible();
  await page.getByRole("link", { name: "Ver todas as aplicacións" }).click();
  await expect(page).toHaveURL(/\/\?lang=gl$/);
  await expect(page.getByRole("heading", { name: "Obtén unha clave de licenza" })).toBeVisible();
});

test("a logo and a website set on the Products page show on the public pages", async ({ admin, api, browser }) => {
  const product = await openProduct(api);
  await admin.goto("/admin/products");
  const row = admin.getByRole("row").filter({ hasText: product.name });
  const input = row.getByLabel(`Logo file for ${product.name}`);
  const hasLogo = async () => (await api.get<{ has_logo: boolean }>(`/products/${product.id}`)).has_logo;

  await input.setInputFiles(file("broken.svg", "<svg>not closed"));
  await expect(row.getByRole("alert")).toContainText("isn't an SVG that a browser can show");
  await input.setInputFiles(file("huge.svg", LOGO + " ".repeat(64 * 1024)));
  await expect(row.getByRole("alert")).toContainText("over 64 KB");
  expect(await hasLogo()).toBe(false);

  await input.setInputFiles(file("logo.svg", LOGO));
  const picture = row.getByRole("img", { name: `${product.name}'s logo` });
  await expect.poll(() => picture.evaluate((image: HTMLImageElement) => image.naturalWidth)).toBeGreaterThan(0);
  await expect(row.getByRole("alert")).toHaveCount(0);
  await row.getByRole("button", { name: "Edit website" }).click();
  await row.getByLabel("website").fill("http://example.com");
  await row.getByLabel("website").press("Enter");
  await expect(row.getByRole("alert")).toHaveText("The website must be a whole address starting with https://.");
  await row.getByLabel("website").fill("https://example.com/app/");
  await row.getByLabel("website").press("Enter");
  await expect(row.getByText("https://example.com/app/")).toBeVisible();

  const visitor = await browser.newPage();
  await visitor.goto("/");
  const drawn = () => visitor.locator("img.product-logo").last().evaluate((image: HTMLImageElement) => image.naturalWidth);
  await expect(visitor.getByRole("link", { name: new RegExp(product.name) }).locator("img")).toBeVisible();
  await expect.poll(drawn).toBeGreaterThan(0);
  await visitor.goto(`/apply?product=${product.code}`);
  await expect.poll(drawn).toBeGreaterThan(0);
  const website = visitor.getByRole("link", { name: `More about ${product.name}` });
  await expect(website).toHaveAttribute("href", "https://example.com/app/");
  await expect(website).toHaveAttribute("rel", "noopener noreferrer");
  await visitor.close();

  await row.getByRole("button", { name: "Remove logo" }).click();
  await expect(row.getByRole("button", { name: "Add a logo" })).toBeVisible();
  expect(await hasLogo()).toBe(false);
});

test("the dashboard's old addresses lead to it under /admin, filters included", async ({ admin, api }) => {
  await admin.goto("/licences?state=revoked");
  await expect(admin).toHaveURL(/\/admin\/licences/);
  await expect(admin.getByRole("heading", { name: "Licences" })).toBeVisible();
  await expect(admin.getByRole("combobox", { name: /^State/ })).toHaveValue("revoked");
  await expect(admin.getByRole("link", { name: "Customers" })).toHaveAttribute("href", "/admin/customers");
  await admin.getByRole("link", { name: "Customers" }).click();
  await expect(admin).toHaveURL(/\/admin\/customers$/);
  // the last page is saved without /admin, as before the move
  await lastPageSaved(api, "/customers");
});

// Regression: up to 0.7.0 the Overview was at `/`, and the update to the version that moved it ends
// with a reload of that address, which showed the administrator the public page.
test("an update that ends on the old Overview's address opens the dashboard", async ({ admin, api }) => {
  const { running_version: version } = await api.get<{ running_version: string }>("/updates");
  await admin.goto("/apply");
  await admin.evaluate((updated) => window.sessionStorage.setItem("clavren.updated_to", updated), version);
  await admin.goto("/");
  await expect(admin.getByText(`Updated to ${version}.`)).toBeVisible();
  await expect(admin).toHaveURL(/\/admin$/);
  // said once: the front page is public again
  await admin.goto("/");
  await expect(admin.getByRole("heading", { name: "Get a licence key" })).toBeVisible();
});
