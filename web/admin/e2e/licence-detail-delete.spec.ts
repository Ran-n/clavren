// Deleting a licence from its page, in any state, each with its own warning. Checked through the API.

import { createProduct, issue } from "./data";
import { Device, expect, productFilter, test } from "./fixtures";

test.use({ permissions: ["clipboard-read", "clipboard-write"] });

test("a licence is deleted in any state, each with its own warning", async ({ admin, api, request }) => {
  const product = await createProduct(api);
  const [unused, inUse, revoked] = (await issue(api, product.id, { quantity: 3 })).licences;
  await new Device("DELETE-PC").activate(request, product.code, inUse!.key, "203.0.113.41");
  await api.call("POST", `/licences/${revoked!.id}/revoke`, {});
  const warnings: [typeof unused, string][] = [
    [unused, "Its key stops working and the licence disappears."],
    [inUse, "The computer using it locks at its next check"],
    [revoked, "It disappears with the computers it was used on."],
  ];
  let deletes = 0;
  admin.on("request", (request) => {
    if (request.method() === "DELETE") deletes += 1;
  });

  for (const [one, warning] of warnings) {
    await admin.goto(`/admin/licences/${one!.id}`);
    await admin.getByRole("button", { name: "Delete" }).click();
    const strip = admin.getByRole("group", { name: "Delete" });
    await expect(strip).toContainText(warning);
    await expect(strip).toContainText("This can't be undone.");
    if (one === unused) {
      await strip.press("Escape");
      await expect(strip).toBeHidden();
      expect(deletes, "Escape sends nothing").toBe(0);
      await admin.getByRole("button", { name: "Delete" }).click();
    }
    await admin.getByRole("group", { name: "Delete" }).getByRole("button", { name: "Delete" }).click();
    await expect(admin).toHaveURL(/\/licences$/);
    await expect(admin.getByText("Licence deleted.")).toBeVisible();
    const gone = await api.call<unknown>("GET", `/licences/${one!.id}`).then(
      () => false,
      () => true,
    );
    expect(gone).toBe(true);
  }
  await productFilter(admin).selectOption({ label: product.name });
  await expect(admin.getByText("No licence matches.")).toBeVisible();
});
