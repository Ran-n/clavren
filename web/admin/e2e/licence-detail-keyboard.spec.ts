// The keyboard on a licence's page: strips open on Cancel, and the keyboard gets its place back when they and
// the inline editors close.

import { createProduct, issue, licence, unique } from "./data";
import { expect, test } from "./fixtures";

test.use({ permissions: ["clipboard-read", "clipboard-write"] });

// Regression: a strip opened with the keyboard on Confirm, so Enter twice on Delete deleted; and
// closing a strip or an inline editor with the keyboard left focus on the page's body.
test("strips open on Cancel, and the keyboard gets its place back when they and editors close", async ({ admin, api }) => {
  const product = await createProduct(api);
  const customer = unique("Fran");
  const issued = (await issue(api, product.id, { customer: { name: customer } })).licences[0]!;
  let patches = 0;
  admin.on("request", (request) => {
    if (request.method() === "PATCH") patches += 1;
  });
  await admin.goto(`/admin/licences/${issued.id}`);

  await admin.getByRole("button", { name: "Delete" }).focus();
  await admin.keyboard.press("Enter");
  const strip = admin.getByRole("group", { name: "Delete" });
  await expect(strip.getByRole("button", { name: "Cancel" })).toBeFocused();
  await admin.keyboard.press("Enter"); // a second Enter cancels: nothing is deleted
  await expect(strip).toBeHidden();
  await expect(admin.getByRole("button", { name: "Delete" })).toBeFocused(); // back where it was
  expect((await licence(api, issued.id)).id).toBe(issued.id);

  const notes = admin.getByRole("button", { name: "Edit notes" });
  await notes.click();
  await admin.getByLabel("notes").press("Escape");
  await expect(notes).toBeFocused();
  await notes.click();
  await admin.getByLabel("notes").fill("Kept by the keyboard");
  await admin.getByLabel("notes").press("Enter");
  await expect(notes).toHaveText("Kept by the keyboard");
  await expect(notes).toBeFocused();

  // picking the customer the licence already has saves nothing
  const before = patches;
  await admin.getByRole("button", { name: "Change" }).click();
  const editor = admin.getByRole("group", { name: "Customer" });
  const field = editor.getByRole("combobox", { name: "Customer (optional)" });
  await field.fill(customer); // the whole name: earlier runs left other Frans
  await editor.getByRole("option", { name: new RegExp(customer) }).click();
  await editor.getByRole("button", { name: "Save" }).click();
  await expect(editor).toBeHidden();
  expect(patches, "the same customer again sends nothing").toBe(before);
});
