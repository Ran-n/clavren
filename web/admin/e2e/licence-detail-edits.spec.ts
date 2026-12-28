// A licence's page edits in place: its customer added, changed and removed, and a revoked licence's reason.
// Checked through the API.

import { createProduct, issue, licence, unique } from "./data";
import { expect, test } from "./fixtures";

test.use({ permissions: ["clipboard-read", "clipboard-write"] });

test("the customer is added, changed and removed in place", async ({ admin, api }) => {
  const product = await createProduct(api);
  const issued = (await issue(api, product.id)).licences[0]!;
  const existing = unique("Eva Existing");
  const existingEmail = `${existing.replace(/\W/g, "").toLowerCase()}@example.com`;
  await api.call("POST", "/customers", { name: existing, email: existingEmail });
  let patches = 0;
  admin.on("request", (request) => {
    if (request.method() === "PATCH") patches += 1;
  });
  await admin.goto(`/admin/licences/${issued.id}`);
  const editor = admin.getByRole("group", { name: "Customer" });
  const field = editor.getByRole("combobox", { name: "Customer (optional)" });

  await admin.getByRole("button", { name: "Add customer" }).click();
  const save = editor.getByRole("button", { name: "Save" });
  await expect(save).toBeDisabled();
  await expect(editor.locator(".button-reason").filter({ hasText: "Save" })).toHaveAttribute("title", "Pick or type a customer");
  await field.click();
  await field.press("Escape"); // closes the list
  await expect(editor).toBeVisible();
  await field.press("Escape"); // cancels
  await expect(editor).toBeHidden();
  expect(patches, "Escape sends nothing").toBe(0);

  const added = unique("Nora New");
  await admin.getByRole("button", { name: "Add customer" }).click();
  await field.fill(added);
  await editor.getByRole("button", { name: "Save" }).click();
  await expect(editor).toBeHidden();
  await expect(admin.getByText(added)).toBeVisible();
  await admin.getByRole("button", { name: "Copy message" }).click();
  await expect.poll(() => admin.evaluate(() => navigator.clipboard.readText())).toContain(`Hello ${added}`);

  await admin.getByRole("button", { name: "Change" }).click();
  await field.fill(unique("Taken"));
  await editor.getByLabel("New customer's email (optional)").fill(existingEmail);
  await editor.getByRole("button", { name: "Save" }).click();
  await expect(editor.getByRole("alert")).toContainText("Another customer already has this email address.");
  await expect(editor.getByLabel("New customer's email (optional)"), "what was typed stays").toHaveValue(existingEmail);
  await editor.getByRole("button", { name: "Cancel" }).click();

  await admin.getByRole("button", { name: "Change" }).click();
  await field.fill(existing);
  await editor.getByRole("option", { name: new RegExp(existing) }).click();
  await editor.getByRole("button", { name: "Save" }).click();
  await expect(admin.getByText(`${existing} · ${existingEmail}`)).toBeVisible();
  const linked = await api.get<{ customer: string | null }>(`/licences/${issued.id}`);
  expect(linked.customer).not.toBeNull();

  await admin.getByRole("button", { name: "Change" }).click();
  await editor.getByRole("button", { name: "Remove customer" }).click();
  await expect(admin.getByText("No customer")).toBeVisible();
  expect((await api.get<{ customer: string | null }>(`/licences/${issued.id}`)).customer).toBeNull();
  await api.get(`/customers/${linked.customer}`); // still there: removing only unlinks
});

test("a revoked licence's reason is edited in place; a live one has none to edit", async ({ admin, api }) => {
  const product = await createProduct(api);
  const issued = (await issue(api, product.id)).licences[0]!;
  await admin.goto(`/admin/licences/${issued.id}`);
  await expect(admin.getByRole("button", { name: "Edit revocation reason" })).toHaveCount(0);
  await api.call("POST", `/licences/${issued.id}/revoke`, { reason: "dup" });
  await admin.reload();
  await admin.getByRole("button", { name: "Edit revocation reason" }).click();
  await admin.getByLabel("revocation reason").fill("Duplicate order");
  await admin.getByLabel("revocation reason").press("Enter");
  await expect(admin.getByRole("button", { name: "Edit revocation reason" })).toHaveText("Duplicate order");
  await admin.reload();
  await expect(admin.getByRole("button", { name: "Edit revocation reason" })).toHaveText("Duplicate order");
  expect((await licence(api, issued.id)).revocation_reason).toBe("Duplicate order");
});

test("a date typed halfway is refused, not saved as permanent", async ({ admin, api }) => {
  const product = await createProduct(api);
  const issued = (await issue(api, product.id, { expires_at: "2028-01-31T23:59:59Z" })).licences[0]!;
  await admin.goto(`/admin/licences/${issued.id}`);
  const edit = admin.getByRole("button", { name: "Edit expiry date" });
  await edit.click();
  const field = admin.getByLabel("expiry date", { exact: true });
  await field.press("Delete"); // clears the day only
  expect(await field.evaluate((input: HTMLInputElement) => [input.value, input.validity.badInput])).toEqual(["", true]);
  await field.press("Enter");
  await expect(admin.getByRole("alert")).toHaveText("Enter a whole date, or clear the field.");
  await admin.getByRole("heading", { level: 1 }).click(); // leaving it saves nothing either
  await expect(admin.getByRole("alert")).toHaveText("Enter a whole date, or clear the field.");
  expect((await licence(api, issued.id)).expires_at).toBe("2028-01-31T23:59:59Z");
  await field.press("Escape");
  await expect(edit).toHaveText("31 Jan 2028");

  // cleared whole, it is permanent
  await edit.click();
  await field.fill("");
  await field.press("Enter");
  await expect(edit).toHaveText("Permanent");
  expect((await licence(api, issued.id)).expires_at).toBeNull();
});

test("a refused save leaves the keyboard in the field, so Escape cancels", async ({ admin, api }) => {
  const product = await createProduct(api);
  const issued = (await issue(api, product.id)).licences[0]!;
  await admin.goto(`/admin/licences/${issued.id}`);
  await admin.route(`**/api/admin/licences/${issued.id}*`, (route) =>
    route.request().method() === "PATCH"
      ? route.fulfill({ status: 500, json: { error: "internal_error", message: "", server_time: "2027-03-01T09:30:00Z" } })
      : route.fallback(),
  );
  for (const [name, label, text] of [["Edit notes", "notes", "New note"], ["Edit price", "price", "5"]] as const) {
    await admin.getByRole("button", { name }).click();
    const field = admin.getByLabel(label, { exact: true });
    await field.fill(text);
    await field.press("Enter");
    await expect(admin.getByRole("alert")).toBeVisible();
    await expect(field).toBeFocused();
    await admin.keyboard.press("Escape");
    await expect(field).toHaveCount(0);
  }
});
