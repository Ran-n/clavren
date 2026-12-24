// Reviewed baselines of buying: a product's key page with Buy a key, the buy page (also in Galician
// and Spanish), and a purchase's page waiting, paid with its keys, ended, and unknown. The answers
// are fixed: the rendered server has no payment provider.

import { test } from "./fixtures";
import { answerKeyPage, answerPurchase, purchaseStatus, sellingKeyPage } from "./rendered-apply-helpers";
import { arrange, capture } from "./rendered-helpers";

test.use({ server: "rendered" });

const UNKNOWN = { error: "purchase_unknown", message: "no purchase has this secret", server_time: "2027-03-01T09:30:00Z" };

test.describe("buying, light and dark, desktop and phone", () => {
  test.beforeEach(async ({ api, request, page }) => {
    await arrange(api, request, page);
  });

  test("a product's key page with Buy a key", async ({ page }) => {
    await answerKeyPage(page, 200, sellingKeyPage());
    await capture(page, "buy-key-page", "/apply?product=avalio-lite");
  });
  for (const lang of ["en", "gl", "es"]) {
    test(`the buy page in ${lang}`, async ({ page }) => {
      await answerKeyPage(page, 200, sellingKeyPage());
      const name = lang === "en" ? "buy" : `buy-${lang}`;
      await capture(page, name, `/buy?product=avalio-lite&lang=${lang}`);
    });
  }
  test("a purchase waiting for its payment", async ({ page }) => {
    await answerPurchase(page, 200, purchaseStatus("pending"));
    await capture(page, "purchase-pending", "/buy/status#secret");
  });
  test("a purchase paid, with its keys", async ({ page }) => {
    await answerPurchase(page, 200, purchaseStatus("paid"));
    await capture(page, "purchase-paid", "/buy/status#secret");
  });
  test("a purchase ended unpaid", async ({ page }) => {
    await answerPurchase(page, 200, purchaseStatus("ended"));
    await capture(page, "purchase-ended", "/buy/status#secret");
  });
  test("a purchase refunded, its keys revoked", async ({ page }) => {
    await answerPurchase(page, 200, purchaseStatus("refunded", { paid_at: "2027-03-01T09:21:00Z" }));
    await capture(page, "purchase-refunded", "/buy/status#secret");
  });
  test("a purchase nobody made", async ({ page }) => {
    await answerPurchase(page, 404, UNKNOWN);
    await capture(page, "purchase-unknown", "/buy/status#secret");
  });
});
