/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.940506
+ Revised: 	2026/12/29 12:43:07.324487
*/

// The API tokens section of the Account page: a token is made, shown once, reads or changes what it
// may, and is revoked.

import { request as contexts, type Locator, type Page } from "@playwright/test";
import { expect, newSession, signedInPage, test } from "./fixtures";

const section = (page: Page) => page.getByRole("region", { name: "API tokens" });

// As the second admin, whose spare codes nothing else needs (see devices.spec.ts).
/** Fills in the form's password and code, and makes the token. Its secret, once the box is closed. */
async function make(tokens: Locator, password: string, code: string): Promise<string> {
  await tokens.getByLabel("Password").fill(password);
  await tokens.getByLabel("Code from the authenticator app").fill(code);
  await tokens.getByRole("button", { name: "Make the token" }).click();
  const shown = tokens.getByRole("group", { name: "New API token" });
  await expect(shown, "a screen reader reads it out").toBeFocused();
  const secret = (await shown.locator("code.secret").textContent()) as string;
  await shown.getByRole("button", { name: "Close" }).click();
  await expect(tokens.getByRole("button", { name: "Make a token" })).toBeFocused();
  return secret;
}

test("a token is made, reads without personal data, and is revoked; another makes a change", async ({ page: admin, credentials, request, baseURL }) => {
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
  const personal = form.getByRole("checkbox", { name: /^May see personal data/ });
  const changes = form.getByRole("checkbox", { name: /^May make changes/ });
  await expect(personal).not.toBeChecked();
  await changes.check();
  await expect(personal, "making changes shows people").toBeChecked();
  await expect(personal).toBeDisabled();
  await changes.uncheck();
  await expect(personal).not.toBeChecked();
  await form.getByRole("textbox", { name: /^Name/ }).fill("Claude");
  await form.getByLabel("Password").fill("not the password");
  await form.getByLabel("Code from the authenticator app").fill("123456");
  await form.getByRole("button", { name: "Make the token" }).click();
  await expect(form.getByRole("alert")).toHaveText("The password or the authenticator code is wrong.");
  const secret = await make(tokens, other.password, credentials.otherRecoveryCode());
  expect(secret).toMatch(/^clavren_read_[\w-]{43}$/);
  const row = tokens.getByRole("listitem");
  await expect(row).toContainText("only reads, no personal data · made on 1 Mar 2027 · never used");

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

  await admin.goto("/admin/account");
  await tokens.getByRole("button", { name: "Make a token" }).click();
  await form.getByRole("textbox", { name: /^Name/ }).fill("Claude");
  await changes.check();
  const changing = await make(tokens, other.password, credentials.otherRecoveryCode());
  expect(changing).toMatch(/^clavren_change_[\w-]{43}$/);
  await expect(row).toContainText("makes changes, sees personal data");
  const customer = { data: { name: "Iria" }, headers: { authorization: `Bearer ${changing}` } };
  expect((await request.post("/api/admin/customers", customer)).status()).toBe(201);
  await admin.goto("/admin/audit");
  await expect(admin.getByRole("cell", { name: `${other.username} through Claude`, exact: true })).toBeVisible();
  await dashboard.dispose();
});
