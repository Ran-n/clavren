/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:58:01.189154
+ Revised: 	2026/12/29 12:43:06.261124
*/

// Actions whose answer comes after the person has gone on to something else: they close only their own
// question, leave what was ticked or opened since, and a failure is never silent.

import type { Page } from "@playwright/test";
import { createProduct, issue, unique } from "./data";
import { openProduct } from "./applications-helpers";
import { Device, expect, productFilter, test } from "./fixtures";

/** Holds the next `method` to `path` until the returned function lets it go: to the server, or failing. */
async function held(page: Page, method: string, path: string): Promise<(outcome: "goes on" | "fails") => void> {
  let release: (outcome: "goes on" | "fails") => void = () => {};
  const released = new Promise<"goes on" | "fails">((resolve) => (release = resolve));
  await page.route(`**/api/admin${path}`, async (route) => {
    const request = route.request();
    if (request.method() !== method || request.postData()?.includes("dry_run")) return route.fallback();
    if ((await released) === "goes on") return route.fallback();
    await route.fulfill({ status: 500, json: { error: "internal_error", message: "held back by the test" } });
  });
  return release;
}

/** The header's notice about an action whose question is gone. */
const lateNotice = (page: Page) => page.getByRole("alert").filter({ hasText: "What you confirmed before didn't go through." });

for (const outcome of ["fails", "goes on"] as const) {
  test(`a bulk delete that ${outcome} after another licence was ticked leaves that one ticked`, async ({ admin, api }) => {
    const product = await createProduct(api);
    await issue(api, product.id, { quantity: 2 });
    await admin.goto("/admin/licences");
    await productFilter(admin).selectOption({ label: product.name });
    const rows = admin.getByRole("row").filter({ hasText: product.name });
    await expect(rows).toHaveCount(2);
    const release = await held(admin, "POST", "/licences/bulk/delete");
    const bar = admin.getByRole("region", { name: "Selected licences" });
    const strip = bar.getByRole("group", { name: "Delete" });
    await rows.nth(0).getByLabel("Select this row").check();
    await bar.getByRole("button", { name: "Delete" }).click();
    await strip.getByRole("button", { name: "Delete" }).click();
    await rows.nth(1).getByLabel("Select this row").check();
    await expect(strip, "it stays while it works").toBeVisible();
    release(outcome);
    await expect(strip).toHaveCount(0);
    await expect(bar).toContainText(outcome === "fails" ? "2 licences selected" : "1 licence selected");
    await expect(rows).toHaveCount(outcome === "fails" ? 2 : 1);
    await expect(lateNotice(admin)).toHaveCount(outcome === "fails" ? 1 : 0);
    if (outcome === "goes on") await expect(bar).toContainText("1 licence deleted.");
    await expect(rows.last().getByLabel("Select this row")).toBeChecked();
  });
}

test("a customer's delete that finishes late leaves the question about another one open", async ({ admin, api }) => {
  const [first, second] = [unique("Late A"), unique("Late B")];
  const ids: string[] = [];
  for (const name of [first, second]) ids.push((await api.call<{ id: string }>("POST", "/customers", { name })).id);
  await admin.goto("/admin/customers");
  await admin.getByLabel("Search by name or email").fill("Late ");
  const row = (name: string) => admin.getByRole("row").filter({ hasText: name });
  const release = await held(admin, "DELETE", `/customers/${ids[0]}`);
  await row(first).getByRole("button", { name: "Delete" }).click();
  const strip = admin.getByRole("group", { name: "Delete" });
  await strip.getByRole("button", { name: "Delete" }).click();
  await row(second).getByRole("button", { name: "Delete" }).click();
  await expect(strip).toContainText(`Delete ${second}?`);
  release("fails");
  await expect(lateNotice(admin)).toBeVisible();
  await expect(strip).toContainText(`Delete ${second}?`);
  await admin.getByRole("button", { name: "Dismiss" }).click();
  await expect(lateNotice(admin)).toHaveCount(0);
});

test("an application rejected on its own is no longer in the selection", async ({ admin, api, request }) => {
  const product = await openProduct(api);
  const names = [unique("Hal"), unique("Ivy")];
  for (const [index, name] of names.entries()) {
    const response = await request.post("/api/v1/applications", {
      data: { product: product.code, name, email: `${name.toLowerCase()}@example.com` },
      headers: { "cf-connecting-ip": `198.51.100.${220 + index}` },
    });
    expect(response.status(), await response.text()).toBe(201);
  }
  await admin.goto("/admin/applications");
  await productFilter(admin).selectOption({ label: product.name });
  const row = (name: string) => admin.getByRole("row").filter({ hasText: name });
  for (const name of names) await row(name).getByLabel("Select this row").check();
  await row(names[0]!).getByRole("button", { name: "Reject" }).click();
  await admin.getByRole("group", { name: "Reject" }).getByRole("button", { name: "Reject" }).click();
  await expect(row(names[0]!)).toHaveCount(0);
  await expect(admin.getByRole("group", { name: "Selected applications" })).toContainText("1 application selected");
});

test("an application unticked from every matching one stays unticked after it is rejected on its own", async ({ admin, api, request }) => {
  const product = await openProduct(api);
  const names = Array.from({ length: 11 }, () => unique("Jo"));
  for (const [index, name] of names.entries()) {
    const response = await request.post("/api/v1/applications", {
      data: { product: product.code, name, email: `${name.toLowerCase()}@example.com` },
      headers: { "cf-connecting-ip": `198.51.100.${230 + index}` },
    });
    expect(response.status(), await response.text()).toBe(201);
  }
  await admin.goto("/admin/applications");
  await productFilter(admin).selectOption({ label: product.name });
  await admin.getByLabel("State").selectOption({ label: "All" });
  await admin.getByLabel("Rows").selectOption("10");
  const rows = admin.getByRole("row").filter({ hasText: "Jo-" });
  await expect(rows).toHaveCount(10);
  await admin.getByLabel("Select every row on this page").check();
  await admin.getByRole("button", { name: "Select all that match the filter" }).click();
  const tick = rows.nth(0).getByLabel("Select this row");
  await tick.uncheck();
  await rows.nth(0).getByRole("button", { name: "Reject" }).click();
  await admin.getByRole("group", { name: "Reject" }).getByRole("button", { name: "Reject" }).click();
  await expect(rows.nth(0)).toContainText("Rejected");
  await expect(tick).not.toBeChecked();
  await admin.getByRole("group", { name: "Selected applications" }).getByRole("button", { name: "Delete" }).click();
  await expect(admin.getByRole("group", { name: "Delete" })).toContainText("Delete 10 applications?");
});

test("pressing a row's button again while its action runs doesn't leave the question stuck", async ({ admin, api }) => {
  const product = await createProduct(api);
  await admin.goto("/admin/products");
  const row = admin.getByRole("row").filter({ hasText: product.name });
  const release = await held(admin, "PATCH", `/products/${product.id}`);
  await row.getByRole("button", { name: "Deactivate" }).click();
  const strip = admin.getByRole("group", { name: "Deactivate" });
  await strip.getByRole("button", { name: "Deactivate" }).click();
  await row.getByRole("button", { name: "Deactivate" }).first().click();
  release("fails");
  await expect(strip.getByRole("alert")).toBeVisible();
  await strip.getByRole("button", { name: "Cancel" }).click();
  await expect(strip).toHaveCount(0);
});

test("an export that fails after the selection was cleared still says so", async ({ admin, api }) => {
  const product = await createProduct(api);
  await issue(api, product.id);
  await admin.goto("/admin/licences");
  await productFilter(admin).selectOption({ label: product.name });
  const rows = admin.getByRole("row").filter({ hasText: product.name });
  await expect(rows).toHaveCount(1);
  const release = await held(admin, "POST", "/licences/export");
  const bar = admin.getByRole("region", { name: "Selected licences" });
  await rows.getByLabel("Select this row").check();
  await bar.getByRole("button", { name: "Export CSV" }).click();
  await bar.getByRole("button", { name: "Clear selection" }).click();
  await expect(bar).toHaveCount(0);
  release("fails");
  await expect(lateNotice(admin)).toBeVisible();
});

test("a licence's reset that finishes late leaves the question opened since", async ({ admin, api, request }) => {
  const product = await createProduct(api);
  const licence = (await issue(api, product.id)).licences[0]!;
  await new Device("LATE-PC").activate(request, product.code, licence.key, "203.0.113.77");
  await admin.goto(`/admin/licences/${licence.id}`);
  const release = await held(admin, "POST", `/licences/${licence.id}/reset?*`);
  await admin.getByRole("button", { name: "Reset" }).click();
  await admin.getByRole("group", { name: "Reset" }).getByRole("button", { name: "Reset" }).click();
  await admin.getByRole("button", { name: "Delete" }).click();
  const strip = admin.getByRole("group", { name: "Delete" });
  await expect(strip).toBeVisible();
  release("goes on");
  await expect(admin.getByRole("button", { name: "Reset" })).toBeDisabled();
  await expect(strip).toBeVisible();
});

test("an edit saved by leaving the page says so when it fails", async ({ admin, api }) => {
  const licence = (await issue(api, (await createProduct(api)).id)).licences[0]!;
  await admin.goto(`/admin/licences/${licence.id}`);
  const release = await held(admin, "PATCH", `/licences/${licence.id}*`);
  await admin.getByRole("button", { name: /notes/i }).click();
  await admin.getByRole("textbox", { name: /notes/i }).fill("School order 42");
  const sent = admin.waitForRequest((request) => request.method() === "PATCH");
  await admin.getByRole("link", { name: "Customers" }).click();
  await sent;
  await expect(admin.getByRole("heading", { name: "Customers" })).toBeVisible();
  await expect(lateNotice(admin)).toHaveCount(0);
  release("fails");
  await expect(lateNotice(admin)).toBeVisible();
});
