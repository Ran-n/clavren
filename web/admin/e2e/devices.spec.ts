/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:11.127373
+ Revised: 	2026/12/28 22:41:22.443370
*/

// The Devices section of the Account page, with a device that pairs and signs in as the admin app
// does: its own P-256 key, and signatures over the documented text.

import { generateKeyPairSync, sign, type KeyObject } from "node:crypto";
import { request as contexts, type APIRequestContext, type Page } from "@playwright/test";
import { AdminApi, expect, newSession, signedInPage, test } from "./fixtures";

type Paired = { device: string; username: string; alert_token: string };

class AdminApp {
  private readonly privateKey: KeyObject;
  private readonly publicKey: string;
  private paired: Paired | null = null;

  constructor(
    private readonly context: APIRequestContext,
    private readonly host: string,
  ) {
    const pair = generateKeyPairSync("ec", { namedCurve: "P-256" });
    this.privateKey = pair.privateKey;
    this.publicKey = pair.publicKey.export({ format: "der", type: "spki" }).toString("base64url");
  }

  async pair(code: string, name: string): Promise<void> {
    const data = { code, name, platform: "android", algorithm: "es256", public_key: this.publicKey };
    const response = await this.context.post("/api/admin/devices/pair", { data });
    expect(response.status(), await response.text()).toBe(201);
    this.paired = (await response.json()) as Paired;
  }

  /** The status of a sign-in. */
  async signIn(): Promise<number> {
    const device = this.paired?.device;
    const asked = await this.context.post("/api/admin/devices/challenges", { data: { device } });
    const { challenge } = (await asked.json()) as { challenge: string };
    const text = ["clavren-admin-device-v1", this.host, device, challenge].join("\n");
    const signature = sign("sha256", Buffer.from(text), this.privateKey).toString("base64url");
    return (await this.context.post("/api/admin/devices/session", { data: { device, challenge, signature } })).status();
  }

  async alerts(): Promise<number> {
    const headers = { authorization: `Bearer ${this.paired?.alert_token}` };
    return (await this.context.get("/api/admin/devices/alerts", { headers })).status();
  }
}

const section = (page: Page) => page.getByRole("region", { name: "Devices" });

async function confirm(page: Page, password: string, code: string): Promise<void> {
  const form = section(page).getByRole("form", { name: "Pair a device" });
  await form.getByLabel("Password").fill(password);
  await form.getByLabel("Code from the authenticator app").fill(code);
  await form.getByRole("button", { name: "Show the pairing code" }).click();
}

// As the second admin, whose spare codes nothing else needs: an invite spends one, and the shared
// admin's are just enough for the other specs.
test("a device pairs, signs in, is renamed and is removed", async ({ page: admin, credentials, request, baseURL }) => {
  const other = credentials.info.other;
  if (!other) throw new Error("the flows server has no second admin");
  const dashboard = await contexts.newContext({ baseURL });
  const session = await newSession(dashboard, other.username, other.password, credentials.otherRecoveryCode());
  const api = new AdminApi(dashboard, session);
  await signedInPage(admin, session, baseURL as string);
  await admin.goto("/admin/account");
  const devices = section(admin);
  await expect(devices.getByText("No device is paired.")).toBeVisible();
  await devices.getByRole("button", { name: "Pair a device" }).click();
  await confirm(admin, "not the password", "123456");
  await expect(devices.getByRole("alert")).toHaveText("The password or the authenticator code is wrong.");
  await confirm(admin, other.password, credentials.otherRecoveryCode());
  const qr = devices.getByRole("img", { name: "QR code to pair a device" });
  await expect(qr).toBeVisible();
  expect(await qr.evaluate((image: HTMLImageElement) => image.complete && image.naturalWidth > 0)).toBe(true);
  const [address, code] = await devices.locator("code.secret").allTextContents();
  expect(address).toBe(baseURL);

  const app = new AdminApp(request, new URL(baseURL as string).host);
  await app.pair(code as string, "Test phone");
  await expect(devices.getByText("Test phone is paired. It can sign in now.")).toBeVisible();
  const row = devices.getByRole("listitem");
  await expect(row).toContainText("Android · paired on 1 Mar 2027 · never used");
  expect(await app.signIn()).toBe(200);
  expect(await app.alerts()).toBe(200);
  await admin.reload();
  await expect(row).toContainText("last used 1 Mar 2027, 09:30");

  await row.getByRole("button", { name: "Edit name of Test phone" }).click();
  await row.getByRole("textbox").fill("");
  await row.getByRole("textbox").press("Enter");
  await expect(row.getByRole("alert")).toHaveText("Name is required.");
  await row.getByRole("textbox").fill("Work phone");
  await row.getByRole("textbox").press("Enter");
  await expect(row.getByRole("button", { name: "Edit name of Work phone" })).toBeVisible();
  expect((await api.get<{ data: { name: string }[] }>("/devices")).data.map((device) => device.name)).toEqual(["Work phone"]);

  await row.getByRole("button", { name: "Remove" }).click();
  await admin.keyboard.press("Escape");
  await expect(row.getByRole("group", { name: "Remove" })).toHaveCount(0);
  await row.getByRole("button", { name: "Remove" }).click();
  await row.getByRole("group", { name: "Remove" }).getByRole("button", { name: "Remove" }).click();
  await expect(devices.getByText("No device is paired.")).toBeVisible();
  expect(await app.signIn(), "removed").toBe(401);
  expect(await app.alerts(), "removed").toBe(401);

  await admin.goto("/admin/audit");
  for (const words of ["Device invited", "Device paired", "Signed in with a device", "Device renamed", "Device removed", "Device refused"]) {
    await expect(admin.getByRole("cell", { name: words, exact: true }).first()).toBeVisible();
  }
  await dashboard.dispose();
});

test("a device paired elsewhere since isn't taken for the new one", async ({ admin }) => {
  const device = { id: "01900000-0000-7000-8000-000000000001", name: "Old phone", platform: "android", created_at: "2027-01-01T00:00:00Z", last_used_at: null, current: false };
  let answer: object[] | null = [];
  let invites = 0;
  let lists = 0;
  await admin.route("**/api/admin/devices", (route) => {
    lists += 1;
    return answer ? route.fulfill({ json: { data: answer } }) : route.fulfill({ status: 500, json: { error: "internal_error", message: "" } });
  });
  await admin.route("**/api/admin/devices/invites", (route) => {
    invites += 1;
    return route.fulfill({
      status: 201,
      json: { code: "4MZ8K-T1QWE-9RVX2-HJ6CN-P3BDG-7", expires_at: "2099-01-01T00:00:00Z", address: "https://licences.example.com", qr_svg: "<svg xmlns='http://www.w3.org/2000/svg'/>" },
    });
  });
  await admin.goto("/admin/account");
  const devices = section(admin);
  await expect(devices.getByText("No device is paired.")).toBeVisible();
  await devices.getByRole("button", { name: "Pair a device" }).click();

  answer = null;
  await confirm(admin, "any", "123456");
  await expect(devices.getByRole("alert")).toBeVisible();
  expect(invites, "without the list, no invite is made").toBe(0);

  answer = [device];
  await confirm(admin, "any", "123456");
  await expect(devices.getByText("4MZ8K")).toBeVisible();
  const shown = lists;
  await expect.poll(() => lists, { timeout: 10_000 }).toBeGreaterThan(shown + 1);
  await expect(devices.getByText("4MZ8K")).toBeVisible();
  await expect(devices.getByText("Old phone is paired.")).toHaveCount(0);
});

test("a pairing code nobody used says it expired, and closing one forgets it", async ({ admin }) => {
  let expires_at = "2099-01-01T00:00:00Z";
  await admin.route("**/api/admin/devices/invites", (route) =>
    route.fulfill({ status: 201, json: { code: "4MZ8K-T1QWE-9RVX2-HJ6CN-P3BDG-7", expires_at, address: "https://licences.example.com", qr_svg: "<svg xmlns='http://www.w3.org/2000/svg'/>" } }),
  );
  await admin.goto("/admin/account");
  const devices = section(admin);
  const start = devices.getByRole("button", { name: "Pair a device" });
  await start.click();
  await devices.getByRole("button", { name: "Cancel" }).click();
  await expect(start).toBeFocused();
  await start.click();
  await confirm(admin, "any", "123456");
  await devices.getByRole("button", { name: "Close" }).click();
  await expect(devices.getByText("4MZ8K")).toHaveCount(0);

  expires_at = "2020-01-01T00:00:00Z";
  await start.click();
  await confirm(admin, "any", "123456");
  await expect(devices.getByText("The code expired before a device used it.")).toBeVisible();
  await expect(start).toBeVisible();
});
