/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.940506
+ Revised: 	2026/12/29 00:48:09.837898
*/

// The API tokens section of the Account page: a token is made, shown once, reads what it may, and is
// revoked.

import { request as contexts, type Page } from "@playwright/test";
import { expect, newSession, signedInPage, test } from "./fixtures";

const section = (page: Page) => page.getByRole("region", { name: "API tokens" });

// As the second admin, whose spare codes nothing else needs (see devices.spec.ts).
test("a token is made, reads without personal data, and is revoked", async ({ page: admin, credentials, request, baseURL }) => {
  const other = credentials.info.other;
  if (!other) throw new Error("the flows server has no second admin");
  const dashboard = await contexts.newContext({ baseURL });
  const session = await newSession(dashboard, other.username, other.password, credentials.otherRecoveryCode());
  await signedInPage(admin, session, baseURL as string);
  await admin.goto("/admin/account");
  const tokens = section(admin);
  await expect(tokens.getByText("There are no tokens.")).toBeVisible();

  await tokens.getByRole("button", { name: "Make a token" }).click();
  const form = tokens.getByRole("form", { name: "Make an API token" });
  await expect(form.getByRole("checkbox")).not.toBeChecked();
  await form.getByRole("textbox", { name: /^Name/ }).fill("Claude");
  await form.getByLabel("Password").fill("not the password");
  await form.getByLabel("Code from the authenticator app").fill("123456");
  await form.getByRole("button", { name: "Make the token" }).click();
  await expect(form.getByRole("alert")).toHaveText("The password or the authenticator code is wrong.");
  await form.getByLabel("Password").fill(other.password);
  await form.getByLabel("Code from the authenticator app").fill(credentials.otherRecoveryCode());
  await form.getByRole("button", { name: "Make the token" }).click();

  const shown = tokens.getByRole("group", { name: "New API token" });
  await expect(shown, "a screen reader reads it out").toBeFocused();
  const secret = (await shown.locator("code.secret").textContent()) as string;
  expect(secret).toMatch(/^clavren_read_[\w-]{43}$/);
  await shown.getByRole("button", { name: "Close" }).click();
  await expect(tokens.getByRole("button", { name: "Make a token" })).toBeFocused();
  const row = tokens.getByRole("listitem");
  await expect(row).toContainText("no personal data · made on 1 Mar 2027 · never used");

  const headers = { authorization: `Bearer ${secret}` };
  const status = async (path: string) => (await request.get(`/api/admin${path}`, { headers })).status();
  expect([await status("/overview"), await status("/customers"), await status("/audit")]).toEqual([200, 403, 401]);
  await admin.reload();
  await expect(row).toContainText("last used 1 Mar 2027, 09:30");
  await expect(admin.getByText(secret)).toHaveCount(0);

  await row.getByRole("button", { name: "Revoke" }).click();
  await row.getByRole("group", { name: "Revoke" }).getByRole("button", { name: "Revoke" }).click();
  await expect(tokens.getByText("There are no tokens.")).toBeVisible();
  expect(await status("/overview"), "revoked").toBe(401);
  await admin.goto("/admin/audit");
  for (const words of ["API token made", "API token revoked"]) {
    await expect(admin.getByRole("cell", { name: words, exact: true }).first()).toBeVisible();
  }
  await dashboard.dispose();
});
