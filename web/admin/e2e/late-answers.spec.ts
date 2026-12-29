/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:58:01.189154
+ Revised: 	2026/12/29 01:12:16.366928
*/

// Actions whose answer comes after the person has gone on to something else: they close only their own
// question, leave what was ticked or opened since, and a failure is never silent.

import type { Page } from "@playwright/test";
import { createProduct, issue, unique } from "./data";
import { openProduct } from "./applications-helpers";
import { expect, productFilter, test } from "./fixtures";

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
    await expect(bar.getByRole("alert")).toHaveCount(outcome === "fails" ? 1 : 0);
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
  await expect(admin.getByRole("alert")).toBeVisible();
  await expect(strip).toContainText(`Delete ${second}?`);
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
