// Reviewed baseline screenshots of the pages, light and dark, at desktop and phone width: each page from
// a fixed data set on a server whose clock stands still, the application form with each status its page
// can show, and a product's key page in each of its states. The revoked licence's actions show dimmed.
// Keys stay hidden and IDs are masked. The update check is a fixed answer, so the server's own version
// never changes a baseline. The states that open in place are in rendered-states.spec.ts; the
// public pages in Galician and Spanish in rendered-languages.spec.ts.

import { expect, test } from "./fixtures";
import { answerKeyPage, answerLogo, answerProducts, answerStatus, applicationStatus, frontProducts, keyPage, PICTURED, purchaseRows } from "./rendered-apply-helpers";
import { arrange, capture, LICENCE_ID, masked, type Seeded } from "./rendered-helpers";

test.use({ server: "rendered" });

test.describe("every page, light and dark, desktop and phone", () => {
  let seeded: Seeded;
  test.beforeEach(async ({ api, request, page }) => {
    seeded = await arrange(api, request, page);
  });

  test("sign-in", async ({ page }) => capture(page, "sign-in", "/admin"));
  test("overview", async ({ admin }) => capture(admin, "overview", "/admin"));
  test("licences", async ({ admin }) => capture(admin, "licences", "/admin/licences"));
  test("licence in use", async ({ admin }) => capture(admin, "licence-in-use", `/admin/licences/${seeded.activeLicence}`, LICENCE_ID));
  test("revoked licence, actions dimmed", async ({ admin }) => {
    await capture(admin, "licence-revoked", `/admin/licences/${seeded.revokedLicence}`, LICENCE_ID);
    for (const name of ["Reset", "Revoke"]) {
      const button = admin.getByRole("button", { name });
      await expect(button).toBeDisabled();
      expect(Number(await button.evaluate((element) => getComputedStyle(element).opacity))).toBeLessThan(0.6);
    }
  });
  test("applications", async ({ admin }) => capture(admin, "applications", "/admin/applications"));
  test("purchases", async ({ admin }) => {
    // the rendered server sells nothing (no payment provider): the list is a fixed answer
    await admin.route("**/api/admin/purchases?*", (route) => route.fulfill({ json: { data: purchaseRows(), next_cursor: null } }));
    await capture(admin, "purchases", "/admin/purchases");
  });
  test("the front page", async ({ page }) => {
    await answerLogo(page);
    await answerProducts(page, frontProducts());
    await capture(page, "front", "/");
  });
  test("the front page with nothing to list", async ({ page }) => {
    await answerProducts(page, []);
    await capture(page, "front-empty", "/");
  });
  test("an address with no page", async ({ page }) => capture(page, "not-found", "/nothing"));
  test("a product's key page with its logo and website", async ({ page }) => {
    await answerLogo(page);
    await answerKeyPage(page, 200, keyPage(PICTURED));
    await capture(page, "apply-key-logo", "/apply?product=avalio-lite");
  });
  test("the application form", async ({ page }) => capture(page, "apply", "/apply"));
  test("a product's key page, taking applications", async ({ page }) => {
    await answerKeyPage(page, 200, keyPage({ trial_minutes: 90 }));
    await capture(page, "apply-key-open", "/apply?product=avalio-lite");
  });
  test("a product's key page, closed, with instructions", async ({ page }) => {
    await answerKeyPage(page, 200, keyPage({ accepts_applications: false }));
    await capture(page, "apply-key-closed", "/apply?product=avalio-lite");
  });
  test("a product's key page, for a product that isn't available", async ({ page }) => {
    await answerKeyPage(page, 404, { error: "product_unavailable", message: "this product isn't available", server_time: "2027-03-01T09:30:00Z" });
    await capture(page, "apply-key-unavailable", "/apply?product=avalio-pro");
  });
  test("an application waiting", async ({ page }) => {
    await answerStatus(page, applicationStatus("pending"));
    await capture(page, "apply-pending", "/apply/status#secret");
  });
  test("an application approved, with its key", async ({ page }) => {
    await answerStatus(page, applicationStatus("approved", { key: "BRN-7KPX-4M9D-QW2R-8NFC", licence_expires_at: "2027-12-31T23:59:59Z" }));
    await capture(page, "apply-approved", "/apply/status#secret");
  });
  test("an application rejected, with its reason", async ({ page }) => {
    await answerStatus(page, applicationStatus("rejected", { reason: "Only for schools" }));
    await capture(page, "apply-rejected", "/apply/status#secret");
  });
  test("customers", async ({ admin }) => capture(admin, "customers", "/admin/customers"));
  test("products", async ({ admin }) => capture(admin, "products", "/admin/products"));
  test("a product with a logo and a website", async ({ admin }) => {
    // answered here: storing them would add lines to the audit log's screenshots
    await answerLogo(admin);
    await admin.route("**/api/admin/products?*", async (route) => {
      const response = await route.fetch();
      const body = (await response.json()) as { data: object[] };
      Object.assign(body.data[0]!, { has_logo: true, website_url: PICTURED.website_url });
      await route.fulfill({ response, json: body });
    });
    await capture(admin, "products-logo", "/admin/products");
  });
  test("activations", async ({ admin }) => capture(admin, "activations", "/admin/activations"));
  test("audit log", async ({ admin }) => capture(admin, "audit", "/admin/audit", masked('td[data-label="Record"]')));
  test("account", async ({ admin }) => capture(admin, "account", "/admin/account"));
});
