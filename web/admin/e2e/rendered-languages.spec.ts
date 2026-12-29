// Reviewed baselines of the public pages in Galician and Spanish: the front page, the form, a
// product's key page, and an application waiting, approved and rejected. The administrator's own
// texts (the product's description, a rejection's reason) stay as typed; the instructions are the
// language's own when written, else the default ones.

import { test } from "./fixtures";
import { answerKeyPage, answerLogo, answerProducts, answerStatus, applicationStatus, frontProducts, keyPage } from "./rendered-apply-helpers";
import { arrange, capture } from "./rendered-helpers";

test.use({ server: "rendered" });

for (const lang of ["gl", "es"]) {
  test.describe(`the public pages in ${lang}`, () => {
    test.beforeEach(async ({ api, request, page }) => {
      await arrange(api, request, page);
    });

    test("the front page", async ({ page }) => {
      await answerLogo(page);
      await answerProducts(page, frontProducts());
      await capture(page, `front-${lang}`, `/?lang=${lang}`);
    });
    test("the application form", async ({ page }) => capture(page, `apply-${lang}`, `/apply?lang=${lang}`));
    test("a product's key page, taking applications", async ({ page }) => {
      await answerKeyPage(page, 200, keyPage({ trial_minutes: 90 }));
      await capture(page, `apply-key-open-${lang}`, `/apply?product=avalio-lite&lang=${lang}`);
    });
    test("an application waiting", async ({ page }) => {
      await answerStatus(page, applicationStatus("pending"));
      await capture(page, `apply-pending-${lang}`, `/apply/status?lang=${lang}#secret`);
    });
    test("an application approved, with its key", async ({ page }) => {
      await answerStatus(page, applicationStatus("approved", { key: "BRN-7KPX-4M9D-QW2R-8NFC", licence_expires_at: "2027-12-31T23:59:59Z" }));
      await capture(page, `apply-approved-${lang}`, `/apply/status?lang=${lang}#secret`);
    });
    test("an application rejected, with its reason", async ({ page }) => {
      await answerStatus(page, applicationStatus("rejected", { reason: "Only for schools" }));
      await capture(page, `apply-rejected-${lang}`, `/apply/status?lang=${lang}#secret`);
    });
  });
}
