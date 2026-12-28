/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 11:29:45.602899
+ Revised: 	2026/12/29 00:30:07.790903
*/

// Who the audit log names for what no admin did: the application, someone signing in, an
// applicant, a buyer, the payment provider or clavren-admin. Real entries of the flows server where
// it makes them; the rest (refunds, disputes, an action of a newer server) are a fixed answer.

import type { Page } from "@playwright/test";
import { openProduct } from "./applications-helpers";
import { createProduct, issue, unique } from "./data";
import { Device, expect, test } from "./fixtures";

/** The Who of the newest entry of `action`. */
async function newest(admin: Page, action: string) {
  await admin.getByLabel("Action").selectOption(action);
  await expect(admin.locator("[aria-busy='true']")).toHaveCount(0);
  return admin.getByRole("row").nth(1).locator('td[data-label="Who"]');
}

test("the audit log names who made real entries without an admin", async ({ admin, api, request }) => {
  const from = { "cf-connecting-ip": "203.0.113.90" };
  const product = await openProduct(api);
  const key = (await issue(api, product.id)).licences[0]!.key;
  await new Device(unique("AUDIT-PC")).activate(request, product.code, key, "203.0.113.90");
  const applied = await request.post("/api/v1/applications", { data: { product: product.code, name: "Iria", email: `${unique("iria")}@example.com` }, headers: from });
  expect(applied.status(), await applied.text()).toBe(201);
  // a name no admin has, so no admin's sign-in is slowed down
  const refused = await request.post("/api/admin/session", { data: { username: unique("nobody"), password: "not a password", code: "000000" }, headers: from });
  expect(refused.ok()).toBe(false);
  const sold = await createProduct(api);
  await api.call("PATCH", `/products/${sold.id}`, { price: { amount: 1999, currency: "EUR" } });
  await api.call("PATCH", `/products/${sold.id}`, { sells_online: true });
  const bought = await request.post("/api/v1/purchases", { data: { product: sold.code, quantity: 1, method: "card" }, headers: from });
  expect(bought.ok(), await bought.text()).toBe(true);

  await admin.goto("/admin/audit");
  await expect(await newest(admin, "activation.created")).toHaveText("The application");
  await expect(await newest(admin, "application.created")).toHaveText("The applicant");
  await expect(await newest(admin, "admin.login_failed")).toHaveText("Someone signing in");
  await expect(await newest(admin, "purchase.created")).toHaveText("The buyer");
  await expect(await newest(admin, "purchase.paid")).toHaveText("The payment provider");
  await expect(await newest(admin, "licence.issued")).toHaveText("The payment provider");
  await expect(await newest(admin, "admin.created")).toHaveText("clavren-admin, on the server");
});

const FAMILIES: Record<string, string[]> = {
  "The application": ["activation.created", "check.refused"],
  "Someone signing in": ["admin.login_failed"],
  "clavren-admin, on the server": ["admin.created", "admin.disabled", "admin.enabled", "admin.password_reset", "device.removed", "api_token.revoked"],
  "Someone with a device": ["device.refused"],
  "The applicant": ["application.created", "application.key_collected"],
  "The buyer": ["purchase.created", "purchase.keys_collected"],
  "The payment provider": ["purchase.paid", "purchase.refunded", "purchase.disputed", "customer.created", "licence.issued", "licence.revoked"],
  "Clavren or the payment provider": ["purchase.ended"],
  "Not an admin": ["admin.teleported", "purchase.teleported", "trial.started"],
};

for (const [who, actions] of Object.entries(FAMILIES)) {
  test(`the audit log says "${who}" for ${actions.join(", ")}`, async ({ admin }) => {
    const data = actions.map((action, index) => ({
      id: `00000000-0000-7000-8000-0000000000${40 + index}`,
      admin_user: null,
      action,
      entity_type: "unknown",
      entity_id: null,
      metadata: {},
      ip_address: null,
      created_at: "2027-03-01T09:00:00Z",
    }));
    await admin.route("**/api/admin/audit?*", (route) => route.fulfill({ json: { data, next_cursor: null } }));
    await admin.goto("/admin/audit");
    await expect(admin.locator('td[data-label="Who"]')).toHaveText(actions.map(() => who));
  });
}
