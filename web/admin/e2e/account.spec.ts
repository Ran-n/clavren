// The Account page: password, recovery codes, a new authenticator app, other sessions, About. Each
// change is checked by signing in with what it produced.

import { request } from "@playwright/test";
import { expect, newSession, test } from "./fixtures";

async function signInWorks(baseURL: string, username: string, password: string, code: string): Promise<boolean> {
  const context = await request.newContext({ baseURL });
  const response = await context.post("/api/admin/session", { data: { username, password, code } });
  await context.dispose();
  return response.ok();
}

test("new recovery codes replace the old ones", async ({ admin, credentials, baseURL }) => {
  await admin.goto("/admin/account");
  const card = admin.getByRole("form", { name: "Recovery codes" });
  await card.getByLabel("Password").fill(credentials.info.password);
  await card.getByLabel("Code from the authenticator app").fill(credentials.totp());
  await card.getByRole("button", { name: "Make new recovery codes" }).click();
  const shown = card.getByRole("list", { name: "New recovery codes" }).locator("code");
  await expect(shown).toHaveCount(10);
  const codes = await shown.allTextContents();
  const old = credentials.recoveryCode();
  credentials.replaceRecoveryCodes(codes);
  expect(await signInWorks(baseURL as string, credentials.info.username, credentials.info.password, old), "an old code").toBe(false);
});

test("moving to a new authenticator app", async ({ admin, credentials, baseURL }) => {
  await admin.goto("/admin/account");
  await admin.getByRole("button", { name: "Move to a new authenticator app" }).click();
  const card = admin.getByRole("form", { name: "Authenticator app" });
  await expect(card.getByRole("img", { name: "QR code for the authenticator app" })).toBeVisible();
  const secret = (await card.locator("code.secret").textContent()) as string;
  await card.getByLabel("Password").fill(credentials.info.password);
  await card.getByLabel("Code from the new app").fill(credentials.confirmNewSecret(secret));
  await card.getByRole("button", { name: "Confirm the new app" }).click();
  await expect(admin.getByText("Done: from now on only the new app's codes work.")).toBeVisible();
  expect(await signInWorks(baseURL as string, credentials.info.username, credentials.info.password, credentials.totp())).toBe(true);
});

test("changing the password, and signing out everywhere else", async ({ admin, credentials, request: elsewhere }) => {
  const original = credentials.info.password;
  const changed = `${original} changed`;
  await admin.goto("/admin/account");
  const card = admin.getByRole("form", { name: "Password" });
  const change = async (from: string, to: string) => {
    await card.getByLabel("Current password").fill(from);
    await card.getByLabel("New password", { exact: true }).fill(to);
    await card.getByLabel("New password again").fill(to);
    await card.getByRole("button", { name: "Change password" }).click();
    await expect(card.getByText("Password changed.")).toBeVisible();
  };
  await card.getByLabel("Current password").fill(original);
  await card.getByLabel("New password", { exact: true }).fill("too short");
  await expect(card.getByRole("button", { name: "Change password" })).toBeDisabled();
  let current = original;
  try {
    await change(original, changed);
    current = changed;
  } finally {
    // And back, whatever failed above: every other spec signs in with the original.
    if (current !== original) {
      await admin.goto("/admin/account");
      await change(changed, original);
    }
  }

  // another session, opened after the password change ended the rest
  const { cookie } = await newSession(elsewhere, credentials.info.username, original, credentials.recoveryCode());
  const signedIn = async () => (await elsewhere.get("/api/admin/session", { headers: { cookie: `clavren_session=${cookie}` } })).ok();
  expect(await signedIn()).toBe(true);
  const sessions = admin.getByRole("form", { name: "Other sessions" });
  await sessions.getByRole("button", { name: "Sign out everywhere else" }).click();
  await expect(sessions.getByRole("status")).toHaveText("Signed out 1 other session.");
  expect(await signedIn()).toBe(false);
  await expect(admin.getByRole("heading", { name: "Account" })).toBeVisible(); // still signed in here
});

test("the About card names the version and build, the author, Breren and the licence, with safe links", async ({ admin, api }) => {
  const { running_version } = await api.get<{ running_version: string }>("/updates");
  await admin.goto("/admin/account");
  const about = admin.getByRole("region", { name: "About" });
  await expect(about).toContainText("Clavren · Licence server for desktop applications");
  await expect(about).toContainText(`Version ${running_version} (`);
  await expect(about).toContainText("Author: Ran#");
  const links = {
    Breren: "https://breren.com",
    "PayBack License v2.1": "https://github.com/Ran-n/clavren/blob/main/LICENSE",
    Source: "https://github.com/Ran-n/clavren",
    Releases: "https://github.com/Ran-n/clavren/releases",
    Changelog: "https://github.com/Ran-n/clavren/blob/main/CHANGELOG.md",
    "Report a problem": "https://github.com/Ran-n/clavren/issues",
    "Third-party licences": "/third-party-licences.txt",
  };
  for (const [name, url] of Object.entries(links)) {
    const link = about.getByRole("link", { name, exact: true });
    await expect(link).toHaveAttribute("href", url);
    await expect(link).toHaveAttribute("target", "_blank");
    await expect(link).toHaveAttribute("rel", "noopener noreferrer");
  }
  // exactly one of the three logo files shows, and it loaded
  const shown = about.locator(".about__logo:visible");
  await expect(shown).toHaveCount(1);
  expect(await shown.evaluate((image: HTMLImageElement) => image.complete && image.naturalWidth > 0)).toBe(true);
});

test("About's last link opens the licences of the dashboard's packages and the server's crates, as text", async ({ admin, request }) => {
  await admin.goto("/admin/account");
  const last = admin.getByRole("region", { name: "About" }).getByRole("link").last();
  await expect(last).toHaveText("Third-party licences");
  const response = await request.get((await last.getAttribute("href")) as string);
  expect(response.status()).toBe(200);
  expect(response.headers()["content-type"]).toBe("text/plain; charset=utf-8");
  const text = await response.text();
  for (const name of ["react", "react-dom", "scheduler", "Rust standard library", "axum", "sqlx", "ring"]) {
    expect(text, name).toMatch(new RegExp(`^${name} \\d+\\.\\d+\\.\\d+ — `, "m"));
  }
  expect(text).toContain("Permission is hereby granted, free of charge");
  // the server embeds it: nothing of the computer that built it
  expect(text).not.toMatch(/\.cargo|[/\\](Users|home)[/\\]/);
});
