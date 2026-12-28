// A product's trial without a key: typed in the Products table (a longer one saves at once, a
// shorter one or none asks first), how its text is read and written, and the line its key page
// shows about it in each language.

import { formatTrial, MAX_TRIAL_MINUTES, parseTrial } from "../src/shared/trialTime";
import { ownAddress } from "./applications-helpers";
import { createProduct } from "./data";
import { expect, test } from "./fixtures";

test("a trial's text is read and written", () => {
  const read: [string, number | null][] = [
    ["", null],
    ["  ", null],
    ["90", 90],
    ["90 min", 90],
    ["90MIN", 90],
    ["2 h", 120],
    ["2H", 120],
    ["1 h 30 min", 90],
    ["1h30", 90],
    [" 1h 30min ", 90],
    ["1,000 h", MAX_TRIAL_MINUTES],
    ["60000", MAX_TRIAL_MINUTES],
  ];
  for (const [text, minutes] of read) expect(parseTrial(text), `"${text}"`).toBe(minutes);
  for (const text of ["0", "0 h", "abc", "1.5 h", "1,5 h", "-5", "h", "min", "2 h h", "30 min 1 h", "1001 h", "60001"]) {
    expect(parseTrial(text), `"${text}"`).toBeUndefined();
  }
  expect([1, 45, 60, 90, 120, MAX_TRIAL_MINUTES].map(formatTrial)).toEqual(["1 min", "45 min", "1 h", "1 h 30 min", "2 h", "1,000 h"]);
  // editing starts from the shown text, so an unchanged field must read back as it was
  const changed = Array.from({ length: MAX_TRIAL_MINUTES }, (_, index) => index + 1).filter((minutes) => parseTrial(formatTrial(minutes)) !== minutes);
  expect(changed).toEqual([]);
});

test("a product's trial is set in place, asking first only when it shrinks", async ({ admin, api }) => {
  const product = await createProduct(api);
  const saved = async () => (await api.get<{ trial_minutes: number | null }>(`/products/${product.id}`)).trial_minutes;
  await admin.goto("/admin/products");
  const row = admin.getByRole("row").filter({ hasText: product.name });
  const value = row.getByRole("button", { name: "Edit trial" });
  const field = row.getByLabel("trial time");
  const type = async (text: string) => {
    await value.click();
    await field.fill(text);
    await field.press("Enter");
  };
  await expect(value).toHaveText("No trial");

  // a new trial and a longer one save at once
  await type("2 h");
  await expect(value).toHaveText("2 h");
  expect(await saved()).toBe(120);
  await value.click();
  await expect(field).toHaveValue("2 h");
  await field.fill("2h30");
  await field.blur();
  await expect(value).toHaveText("2 h 30 min");
  await expect(admin.getByRole("group", { name: "Shorten" })).toHaveCount(0);
  expect(await saved()).toBe(150);

  // a shorter one asks first; cancelling changes nothing
  await type("45");
  const shorten = admin.getByRole("group", { name: "Shorten" });
  await expect(shorten).toContainText(`Shorten the trial of ${product.name} to 45 min? Computers already trying it get the new limit the next time they connect; those past it must enter a key.`);
  await shorten.getByRole("button", { name: "Cancel" }).click();
  await expect(value).toHaveText("2 h 30 min");
  expect(await saved()).toBe(150);
  await type("45");
  await shorten.getByRole("button", { name: "Shorten" }).click();
  await expect(value).toHaveText("45 min");
  expect(await saved()).toBe(45);

  // Escape, and what can't be read, save nothing
  await value.click();
  await field.fill("3 h");
  await field.press("Escape");
  await expect(value).toHaveText("45 min");
  await type("abc");
  await expect(row.getByRole("alert")).toHaveText("Enter a time such as 2 h or 90 min, up to 1,000 h.");
  await field.press("Escape");
  expect(await saved()).toBe(45);

  // removing it asks first
  await type("");
  const stop = admin.getByRole("group", { name: "Stop trial" });
  await expect(stop).toContainText(`Stop the trial of ${product.name}? Computers already trying it must enter a key the next time they connect.`);
  await stop.getByRole("button", { name: "Stop trial" }).click();
  await expect(value).toHaveText("No trial");
  expect(await saved()).toBeNull();
});

test("a product's key page tells of its trial, in each language", async ({ api, page }) => {
  const product = await createProduct(api);
  await ownAddress(page);
  const open = (lang: string) => page.goto(`/apply?product=${product.code}&lang=${lang}`);
  await open("en");
  await expect(page.getByRole("heading", { level: 1 })).toContainText(product.name);
  await expect(page.locator(".apply-key-page__trial")).toHaveCount(0);

  await api.call("PATCH", `/products/${product.id}`, { trial_minutes: 90 });
  const lines = {
    en: `You can try ${product.name} for 1 hour 30 minutes without a key. The time counts only while it's open.`,
    gl: `Podes probar ${product.name} durante 1 hora e 30 minutos sen clave. O tempo só conta mentres está aberto.`,
    es: `Puedes probar ${product.name} durante 1 hora y 30 minutos sin clave. El tiempo solo cuenta mientras está abierto.`,
  };
  for (const [lang, line] of Object.entries(lines)) {
    await open(lang);
    await expect(page.locator(".apply-key-page__trial")).toHaveText(line);
  }

  await api.call("PATCH", `/products/${product.id}`, { trial_minutes: 121 });
  await open("en");
  await expect(page.locator(".apply-key-page__trial")).toContainText("for 2 hours 1 minute without");
});
