// The public application pages in the visitor's language: Galician or Spanish from the browser's
// languages, `?lang=` forcing one (and kept on the status link), English for anything else; and
// the three locales hold the same texts with the same placeholders.

import type { Browser } from "@playwright/test";
import { en } from "../src/apply/locales/en";
import { es } from "../src/apply/locales/es";
import { gl } from "../src/apply/locales/gl";
import { unique } from "./data";
import { expect, test } from "./fixtures";
import { openProduct, ownAddress } from "./applications-helpers";
import { applicationStatus } from "./rendered-apply-helpers";

const placeholders = (text: string) => [...text.matchAll(/\{(\w+)\}/g)].map((found) => found[1]).sort();

test("every locale has every text, none empty, with the same placeholders", () => {
  for (const [name, locale] of Object.entries({ gl, es })) {
    expect(Object.keys(locale).sort(), name).toEqual(Object.keys(en).sort());
    for (const [key, text] of Object.entries(locale)) {
      expect(text.trim(), `${name} ${key}`).not.toBe("");
      expect(placeholders(text), `${name} ${key}`).toEqual(placeholders(en[key as keyof typeof en]));
    }
  }
});

async function visitor(browser: Browser, locale: string) {
  const context = await browser.newContext({ locale });
  const page = await context.newPage();
  await ownAddress(page);
  return { context, page };
}

test("a Galician browser gets the form, its errors and the status page in Galician", async ({ api, browser }) => {
  const product = await openProduct(api);
  const { context, page } = await visitor(browser, "gl-ES");
  const email = `${unique("lua").toLowerCase()}@example.com`;
  const send = async () => {
    await page.goto(`/apply?product=${product.code}`);
    await expect(page.locator("html")).toHaveAttribute("lang", "gl");
    await expect(page).toHaveTitle(`Obtén unha clave de licenza para ${product.name}`);
    await page.getByLabel("O teu nome").fill("Lúa");
    await page.getByLabel("Correo electrónico").fill(email);
    await page.getByRole("button", { name: "Enviar solicitude" }).click();
  };
  await send();
  await expect(page.getByText("Enviouse a túa solicitude.")).toBeVisible();
  await expect(page.getByText("A túa solicitude está á espera do administrador.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Comprobar de novo" })).toBeVisible();
  await expect(page).toHaveTitle("A túa solicitude de licenza");

  await send(); // the same address again: refused while the first one waits
  await expect(page.getByRole("alert")).toHaveText(
    "Este enderezo xa ten unha solicitude á espera para este produto. Terás resposta cando se decida.",
  );
  await context.close();
});

test("?lang=es forces Spanish over the browser's language, and the status link keeps it", async ({ api, browser }) => {
  const product = await openProduct(api);
  const { context, page } = await visitor(browser, "gl-ES");
  await page.goto(`/apply?product=${product.code}&lang=es`);
  await expect(page.locator("html")).toHaveAttribute("lang", "es");
  await page.getByLabel("Tu nombre").fill("Lucía");
  await page.getByLabel("Correo electrónico").fill(`${unique("lucia").toLowerCase()}@example.com`);
  await page.getByRole("button", { name: "Enviar solicitud" }).click();
  await expect(page.getByText("Se ha enviado tu solicitud.")).toBeVisible();
  await expect(page).toHaveURL(/\/apply\/status\?lang=es#.+/);
  await context.close();
});

test("a French browser gets English", async ({ api, browser }) => {
  const product = await openProduct(api);
  const { context, page } = await visitor(browser, "fr-FR");
  await page.goto(`/apply?product=${product.code}`);
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
  await expect(page.getByLabel("Your name")).toBeVisible();
  await expect(page.getByRole("button", { name: "Send application" })).toBeVisible();
  await context.close();
});

test("how to get a key, written on the Products page per language, shows in the visitor's only", async ({ admin, api, browser }) => {
  const product = await openProduct(api);
  await admin.goto("/admin/products");
  const row = admin.getByRole("row").filter({ hasText: product.name });
  const write = async (label: string, text: string) => {
    await row.getByRole("button", { name: `Edit ${label}`, exact: true }).click();
    await row.getByLabel(label, { exact: true }).fill(text);
    await row.getByLabel(label, { exact: true }).press("Control+Enter");
    await expect(row.getByText(text)).toBeVisible();
  };
  await write("how to get a key", "Write to us.");
  await write("how to get a key in Galician", "Escríbenos.");

  const { context, page } = await visitor(browser, "gl-ES");
  const text = page.locator(".apply-key-page__instructions");
  const shown = async (lang: string, expected: string, written = lang) => {
    await page.goto(`/apply?product=${product.code}&lang=${lang}`);
    await expect(text).toHaveText(expected);
    await expect(text).toHaveAttribute("lang", written);
  };
  await shown("gl", "Escríbenos.");
  await shown("en", "Write to us.");
  await shown("es", "Write to us.", "en"); // none in Spanish: the default

  await write("how to get a key in Spanish", "Escríbenos ya.");
  await shown("es", "Escríbenos ya.");
  // no default: what was written rather than nothing
  await api.call("PATCH", `/products/${product.id}`, { key_instructions: null, key_instructions_es: null });
  await shown("en", "Escríbenos.", "gl");
  await context.close();
});

test("a new status link shows nothing of the one before it", async ({ page }) => {
  let hold = false;
  await page.route("**/api/v1/applications/status", (route) =>
    hold ? undefined : route.fulfill({ json: applicationStatus("approved", { key: "BRN-7KPX-4M9D-QW2R-8NFC", licence_expires_at: "2027-12-31T23:59:59Z" }) }),
  );
  await page.goto("/apply/status/?lang=gl#first") /* a slash at the end is the same page */;
  await expect(page.locator("code.key")).toHaveText("BRN-7KPX-4M9D-QW2R-8NFC");
  // Galician either way: in words where the browser can, else in numbers, never in English
  await expect(page.getByText(/31\/12\/2027|31 de dec/)).toBeVisible();
  hold = true;
  await page.evaluate(() => (window.location.hash = "second"));
  await expect(page.locator("code.key")).toHaveCount(0);
});
