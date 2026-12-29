// The Issue panel's customer and notes are remembered until the keys are issued: the customer by
// ID only, and gone from the draft when the customer is deleted.

import type { Page } from "@playwright/test";
import { createProduct, unique } from "./data";
import { expect, settingsSaved, test, type AdminApi } from "./fixtures";

type Draft = { customer?: string; notes?: string };
const draftOf = (settings: { tables: Record<string, unknown> }) =>
  ((settings.tables.licences as { issue?: Draft } | undefined)?.issue ?? {}) as Draft;

async function customerNamed(api: AdminApi): Promise<{ id: string; name: string; email: string }> {
  const name = unique("Rita Remembered");
  const email = `${name.replace(/\W/g, "").toLowerCase()}@example.com`;
  const created = await api.call<{ id: string }>("POST", "/customers", { name, email });
  return { id: created.id, name, email };
}

/** Opens the Issue panel and picks `name` from the customer list. */
async function pickCustomer(admin: Page, name: string) {
  await admin.goto("/admin/licences");
  await admin.getByRole("button", { name: "Issue licences" }).click();
  const panel = admin.getByRole("region", { name: "Issue licences" });
  const field = panel.getByRole("combobox", { name: "Customer (optional)" });
  await field.fill(name);
  await panel.getByRole("listbox", { name: "Customer (optional)" }).getByRole("option").filter({ hasText: name }).click();
  return panel;
}

test("the chosen customer and the notes come back after a reload, and go once the keys are issued", async ({ admin, api }) => {
  const product = await createProduct(api);
  const customer = await customerNamed(api);
  const panel = await pickCustomer(admin, customer.name);
  await panel.getByLabel("Product").selectOption({ label: product.name });
  await panel.getByLabel("Notes (optional)").fill("School order 42");
  await settingsSaved(api, (settings) => draftOf(settings).customer === customer.id && draftOf(settings).notes === "School order 42");
  const saved = await api.get<{ tables: Record<string, unknown> }>("/preferences");
  expect(JSON.stringify(saved)).not.toContain(customer.name);
  expect(JSON.stringify(saved)).not.toContain(customer.email);

  await admin.reload();
  await expect(panel.getByText(`${customer.name} · ${customer.email}`)).toBeVisible();
  await expect(panel.getByLabel("Notes (optional)")).toHaveValue("School order 42");

  await panel.getByRole("button", { name: "Issue", exact: true }).click();
  await expect(panel.getByRole("heading", { name: "1 licence issued" })).toBeVisible();
  await settingsSaved(api, (settings) => draftOf(settings).customer === undefined && draftOf(settings).notes === undefined);
  // "Issue more" keeps the form for another batch to the same customer; a new visit starts empty
  await admin.reload();
  await admin.getByRole("button", { name: "Issue licences" }).click();
  await expect(panel.getByRole("combobox", { name: "Customer (optional)" })).toHaveValue("");
  await expect(panel.getByLabel("Notes (optional)")).toHaveValue("");
});

test("a remembered customer deleted since leaves the field empty, with no error", async ({ admin, api }) => {
  const customer = await customerNamed(api);
  await pickCustomer(admin, customer.name);
  await settingsSaved(api, (settings) => draftOf(settings).customer === customer.id);
  await api.call("DELETE", `/customers/${customer.id}`);

  await admin.reload();
  const panel = admin.getByRole("region", { name: "Issue licences" });
  await expect(panel.getByRole("combobox", { name: "Customer (optional)" })).toHaveValue("");
  await expect(admin.getByRole("alert")).toHaveCount(0);
  expect(draftOf(await api.get("/preferences")).customer, "the server removed the ID").toBeUndefined();
});

test("notes holding a licence key are not remembered", async ({ admin, api }) => {
  await admin.goto("/admin/licences");
  await admin.getByRole("button", { name: "Issue licences" }).click();
  const panel = admin.getByRole("region", { name: "Issue licences" });
  await panel.getByLabel("Notes (optional)").fill("ok");
  await settingsSaved(api, (settings) => draftOf(settings).notes === "ok");
  await panel.getByLabel("Notes (optional)").fill("replaces BRN-79YN-44XQ-W025-377Z");
  await settingsSaved(api, (settings) => draftOf(settings).notes === undefined);
});

test("a customer typed while the remembered one loads is kept, and nothing is issued to nobody meanwhile", async ({ admin, api }) => {
  await createProduct(api);
  const customer = await customerNamed(api);
  await pickCustomer(admin, customer.name);
  await settingsSaved(api, (settings) => draftOf(settings).customer === customer.id);
  let release: () => void = () => {};
  const released = new Promise<void>((resolve) => (release = resolve));
  await admin.route(`**/api/admin/customers/${customer.id}`, async (route) => {
    await released;
    await route.fallback();
  });
  await admin.reload();
  const panel = admin.getByRole("region", { name: "Issue licences" });
  const issueButton = panel.getByRole("button", { name: "Issue", exact: true });
  await expect(issueButton).toBeDisabled();
  const field = panel.getByRole("combobox", { name: "Customer (optional)" });
  await field.fill("Someone Else");
  await expect(issueButton).toBeEnabled();
  const answered = admin.waitForResponse(`**/api/admin/customers/${customer.id}`);
  release();
  await answered;
  await expect(field).toHaveValue("Someone Else");
});

test("a remembered customer that can't be loaded is told, and the licences can still be issued", async ({ admin, api }) => {
  await createProduct(api);
  const customer = await customerNamed(api);
  await pickCustomer(admin, customer.name);
  await settingsSaved(api, (settings) => draftOf(settings).customer === customer.id);
  await admin.route(`**/api/admin/customers/${customer.id}`, (route) =>
    route.fulfill({ status: 500, json: { error: "internal_error", message: "made up by the test" } }),
  );
  await admin.reload();
  const panel = admin.getByRole("region", { name: "Issue licences" });
  await expect(panel.getByText("Couldn't load the customer you chose last time.")).toBeVisible();
  await expect(panel.getByRole("button", { name: "Issue", exact: true })).toBeEnabled();
  await panel.getByRole("combobox", { name: "Customer (optional)" }).fill("Someone Else");
  await expect(panel.getByText("Couldn't load the customer you chose last time.")).toHaveCount(0);
});
