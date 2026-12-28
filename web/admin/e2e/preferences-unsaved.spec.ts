// A settings change that couldn't be saved as the dashboard was left (the session ended while it
// was being saved) is not dropped: the next sign-in in the same tab retries it, and says so when it
// still fails. Signing out by hand is different: a failed save keeps the admin signed in, with the
// error (preferences-saving.spec.ts). A browser that blocks
// local storage still shows the dashboard, with one warning in the console.

import type { Page } from "@playwright/test";
import { DEFAULT_PREFERENCES, expect, test } from "./fixtures";
import type { Credentials } from "./credentials";

const answer = (status: number, error: string) => ({ status, contentType: "application/json", body: JSON.stringify({ error, message: "" }) });
const SESSION_ENDED = answer(401, "unauthorized");
const SERVER_FAILED = answer(500, "internal_error");

/** Makes every settings save get `reply`; reads still reach the server. The newest route wins, so an
 * earlier one stays: without it, a save under way as they change would reach the server and succeed. */
async function failSaves(page: Page, reply: ReturnType<typeof answer>): Promise<void> {
  await page.route("**/api/admin/preferences", (route) => (route.request().method() === "PUT" ? route.fulfill(reply) : route.continue()));
}

/** Changes Rows; its save finds the session ended, which leaves the dashboard for the sign-in form. */
async function leaveWithAnUnsavedChange(page: Page): Promise<void> {
  await page.goto("/admin/licences");
  await expect(page.getByLabel("Rows")).toBeVisible();
  await failSaves(page, SESSION_ENDED);
  await page.getByLabel("Rows").selectOption("25");
  await expect(page.getByRole("button", { name: "Sign in" })).toBeVisible();
}

/** Signs in again on the same page, without reloading it (the unsaved change lives in the page). */
async function signInAgain(page: Page, credentials: Credentials): Promise<void> {
  await page.getByLabel("Username").fill(credentials.info.username);
  await page.getByLabel("Password").fill(credentials.info.password);
  await page.getByLabel("Code from the authenticator app").fill(credentials.recoveryCode());
  await page.getByRole("button", { name: "Sign in" }).click();
}

test.afterEach(async ({ api }) => {
  await api.call("PUT", "/preferences", DEFAULT_PREFERENCES).catch(() => undefined);
});

test("a change that couldn't be saved on signing out is saved at the next sign-in", async ({ admin, credentials }) => {
  await leaveWithAnUnsavedChange(admin);
  await admin.unroute("**/api/admin/preferences");
  const retried = admin.waitForResponse((response) => response.url().endsWith("/api/admin/preferences") && response.request().method() === "PUT");
  await signInAgain(admin, credentials);
  expect((await retried).ok()).toBe(true);
  await expect(admin.getByText("wasn't saved")).toHaveCount(0);
  await admin.goto("/admin/licences");
  await expect(admin.getByLabel("Rows")).toHaveValue("25");
});

test("a change that still can't be saved at the next sign-in says so", async ({ admin, credentials }) => {
  await leaveWithAnUnsavedChange(admin);
  await failSaves(admin, SERVER_FAILED);
  await signInAgain(admin, credentials);
  await expect(admin.getByText("Your last settings change wasn't saved")).toBeVisible();
  await admin.unroute("**/api/admin/preferences");
});

test("blocked browser storage still shows the dashboard, with one warning", async ({ admin }) => {
  await admin.addInitScript(() => {
    const blocked = () => {
      throw new DOMException("blocked", "SecurityError");
    };
    Object.defineProperty(window, "localStorage", { get: blocked });
    Object.defineProperty(window, "sessionStorage", { get: blocked });
  });
  const warnings: string[] = [];
  admin.on("console", (message) => {
    if (message.type() === "warning") warnings.push(message.text());
  });
  await admin.goto("/admin");
  await expect(admin.getByRole("button", { name: /^Theme:/ })).toBeVisible();
  await admin.getByRole("button", { name: /^Theme:/ }).click();
  await admin.getByRole("button", { name: /^Theme:/ }).click();
  expect(warnings.filter((text) => text.includes("blocks local storage"))).toHaveLength(1);
});
