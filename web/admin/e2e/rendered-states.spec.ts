/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:59:05.513489
+ Revised: 	2026/12/29 17:38:21.905075
*/

// Reviewed baseline screenshots of the states that open in place, light and dark, at desktop and phone
// width: the issue panel with the list of every customer, and with its keys just issued; a licence's
// customer being changed; an action that failed after its page was left; a licence and a product being deleted; a product's offline days being
// lowered, and its trial shortened; a test licence being reset; a new product with its test licence;
// an application being approved; the paired devices, one being removed, and a pairing code
// shown; the API tokens, one being revoked, one being made and one just made; the theme button hovered; an update confirmed without a backup drive, and running; and a
// release whose signature doesn't verify. The
// same fixed data and keys rules as rendered.spec.ts apply.

import type { Page } from "@playwright/test";
import { answerDevices, answerTokens, INVITE } from "./rendered-device-helpers";
import { expect, test } from "./fixtures";
import { answerUpdates, arrange, capture, LICENCE_ID, NO_UPDATE, type Seeded } from "./rendered-helpers";

test.use({ server: "rendered" });

/** What creating a product answers in the capture of its test licence: fixed, so no key changes a baseline. */
const CREATED_PRODUCT = {
  id: "00000000-0000-7000-8000-000000000001",
  code: "avalio-lab",
  name: "Avalio Lab",
  description: null,
  key_instructions: null,
  key_instructions_gl: null,
  key_instructions_es: null,
  offline_days: 30,
  trial_minutes: null,
  price: null,
  message_template: "",
  is_active: true,
  created_at: "2027-03-01T09:00:00Z",
  updated_at: "2027-03-01T09:00:00Z",
  test_licence: { id: "00000000-0000-7000-8000-000000000002", key: "BRN-TEST-0000-0000-0000" },
};

/** What issuing three keys answers in the capture of the issued keys: fixed, so no key changes a baseline. */
const ISSUED_THREE = {
  licences: ["BRN-7KPX-4M9D-QW2R-8NFC", "BRN-3HTV-9C2M-XK4P-6WQD", "BRN-5RNE-8F7T-JM3K-2YBH"].map((key, index) => ({
    id: `00000000-0000-7000-8000-00000000001${index}`,
    key,
    is_test: false,
  })),
  customer: null,
  message: null,
};

const UPDATE_AVAILABLE = {
  ...NO_UPDATE,
  available: {
    version: "1.1.0",
    release_url: "https://github.com/Ran-n/clavren/releases/tag/v1.1.0",
    published_at: "2027-02-28T10:00:00Z",
    installable: true,
    not_installable: null,
  },
  backup_drive_mounted: false,
  can_install: true,
};
const UPDATE_UNSIGNED = {
  ...UPDATE_AVAILABLE,
  available: { ...UPDATE_AVAILABLE.available, installable: false, not_installable: "unsigned" },
  can_install: false,
};
const UPDATE_RUNNING = {
  ...UPDATE_AVAILABLE,
  update: { version: "1.1.0", state: "running", stage: "backing_up", message: null, started_at: "2027-03-01T09:29:00Z", finished_at: null },
  can_install: false,
};

test.describe("every page, light and dark, desktop and phone", () => {
  let seeded: Seeded;
  test.beforeEach(async ({ api, request, page }) => {
    seeded = await arrange(api, request, page);
  });

  test("issuing, with the list of every customer open", async ({ admin }) =>
    capture(admin, "issue-customers", "/admin/licences", undefined, async (page) => {
      // the panel is remembered open after the first size and scheme
      const open = page.getByRole("button", { name: "Issue licences" });
      if (await open.isVisible()) await open.click();
      await page.getByRole("combobox", { name: "Customer (optional)" }).focus();
      await expect(page.getByRole("option", { name: /Carla Gómez/ })).toBeVisible();
    }));
  test("three keys just issued, on the clipboard, each with Copy", async ({ admin }) => {
    await admin.context().grantPermissions(["clipboard-read", "clipboard-write"]);
    await admin.route("**/api/admin/licences", (route) =>
      route.request().method() === "POST" ? route.fulfill({ status: 201, json: ISSUED_THREE }) : route.fallback(),
    );
    await capture(admin, "issued-keys", "/admin/licences", undefined, async (page) => {
      const open = page.getByRole("button", { name: "Issue licences" });
      if (await open.isVisible()) await open.click();
      await page.getByRole("region", { name: "Issue licences" }).getByRole("button", { name: "Issue", exact: true }).click();
      await expect(page.getByText("The 3 keys are on the clipboard.")).toBeVisible();
    });
  });
  test("a licence's customer being changed", async ({ admin }) =>
    capture(admin, "licence-customer-editor", `/admin/licences/${seeded.activeLicence}`, LICENCE_ID, async (page) => {
      await page.getByRole("button", { name: "Change" }).click();
      await expect(page.getByRole("group", { name: "Customer" })).toBeVisible();
    }));
  test("deleting a licence in use", async ({ admin }) =>
    capture(admin, "licence-delete", `/admin/licences/${seeded.activeLicence}`, LICENCE_ID, async (page) => {
      await page.getByRole("button", { name: "Delete" }).click();
      await expect(page.getByRole("group", { name: "Delete" })).toContainText("locks at its next check");
    }));
  test("an action that failed after its page was left", async ({ admin }) =>
    capture(admin, "late-failure", `/admin/licences/${seeded.activeLicence}`, undefined, async (page) => {
      let fail: () => void = () => {};
      const left = new Promise<void>((resolve) => (fail = resolve));
      await page.route("**/api/admin/licences/*/reset?*", async (route) => {
        await left;
        await route.fulfill({ status: 500, json: { error: "internal_error", message: "held back by the test" } });
      });
      await page.getByRole("button", { name: "Reset" }).click();
      await page.getByRole("group", { name: "Reset" }).getByRole("button", { name: "Reset" }).click();
      await page.getByRole("navigation", { name: "Pages" }).getByRole("link", { name: "Account" }).click();
      fail();
      await expect(page.getByRole("alert")).toContainText("What you confirmed before didn't go through.");
    }));
  test("a product's offline days being lowered", async ({ admin }) =>
    capture(admin, "product-offline", "/admin/products", undefined, async (page) => {
      const row = page.getByRole("row").filter({ hasText: "Avalio Lite" });
      await row.getByRole("button", { name: "Edit days offline" }).click();
      await row.getByLabel("days offline").fill("7");
      await row.getByLabel("days offline").press("Enter");
      await expect(page.getByRole("group", { name: "Limit" })).toBeVisible();
    }));
  test("a product's trial being shortened", async ({ admin }) =>
    capture(admin, "product-trial", "/admin/products", undefined, async (page) => {
      const row = page.getByRole("row").filter({ hasText: "Avalio Lite" });
      await row.getByRole("button", { name: "Edit trial" }).click();
      await row.getByLabel("trial time").fill("30 min");
      await row.getByLabel("trial time").press("Enter");
      await expect(page.getByRole("group", { name: "Shorten" })).toBeVisible();
    }));
  test("deleting a product with licences", async ({ admin }) =>
    capture(admin, "product-delete", "/admin/products", undefined, async (page) => {
      await page.getByRole("row").filter({ hasText: "Avalio Lite" }).getByRole("button", { name: "Delete" }).click();
      await expect(page.getByRole("group", { name: "Delete" })).toContainText("Type avalio-lite to confirm");
    }));
  test("a test licence on two computers, being reset", async ({ admin }) =>
    capture(admin, "licence-test-reset", `/admin/licences/${seeded.testLicence}`, LICENCE_ID, async (page) => {
      await page.getByRole("button", { name: "Reset" }).click();
      await expect(page.getByRole("group", { name: "Reset" })).toContainText("Every computer using it locks");
    }));
  test("a new product with its test licence", async ({ admin }) => {
    // only the creation is answered here: the list is the real one, unchanged
    await admin.route("**/api/admin/products", (route) =>
      route.request().method() === "POST" ? route.fulfill({ status: 201, json: CREATED_PRODUCT }) : route.fallback(),
    );
    await capture(admin, "product-test-licence", "/admin/products", undefined, async (page) => {
      await page.getByRole("button", { name: "New product" }).click();
      await page.getByLabel("New product's name").fill(CREATED_PRODUCT.name);
      await page.getByLabel("New product's name").press("Enter");
      await expect(page.getByText("Avalio Lab was created with a test licence")).toBeVisible();
    });
  });
  test("an application being approved", async ({ admin }) =>
    capture(admin, "application-approving", "/admin/applications", () => [], async (page) => {
      await page.getByRole("row").filter({ hasText: "Dana Ruiz" }).getByRole("button", { name: "Approve" }).click();
      await expect(page.getByRole("combobox", { name: /^Customer/ })).toHaveValue("Dana Ruiz");
    }));
  test("paired devices, one being removed", async ({ admin }) => {
    await answerDevices(admin);
    await capture(admin, "account-devices", "/admin/account", undefined, async (page) => {
      const lost = page.getByRole("listitem").filter({ hasText: "OFFICE-PC" });
      await lost.getByRole("button", { name: "Remove" }).click();
      await expect(lost.getByRole("group", { name: "Remove" })).toContainText("signed out at once");
    });
  });
  test("pairing a device: the password, then the code", async ({ admin }) => {
    await answerDevices(admin);
    await admin.route("**/api/admin/devices/invites", (route) => route.fulfill({ status: 201, json: INVITE }));
    const open = async (page: Page) => {
      await page.getByRole("button", { name: "Pair a device" }).click();
      await expect(page.getByRole("form", { name: "Pair a device" })).toBeVisible();
    };
    await capture(admin, "account-pairing", "/admin/account", undefined, open);
    await capture(admin, "account-pairing-code", "/admin/account", undefined, async (page) => {
      await open(page);
      const form = page.getByRole("form", { name: "Pair a device" });
      await form.getByLabel("Password").fill("any");
      await form.getByLabel("Code from the authenticator app").fill("123456");
      await form.getByRole("button", { name: "Show the pairing code" }).click();
      await expect(page.getByRole("img", { name: "QR code to pair a device" })).toBeVisible();
    });
  });
  test("API tokens, one being revoked, and one being made", async ({ admin }) => {
    await answerTokens(admin);
    await capture(admin, "account-tokens", "/admin/account", undefined, async (page) => {
      const old = page.getByRole("listitem").filter({ hasText: "Old laptop" });
      await old.getByRole("button", { name: "Revoke" }).click();
      await expect(old.getByRole("group", { name: "Revoke" })).toContainText("can't use this server");
      await page.getByRole("button", { name: "Make a token" }).click();
      await expect(page.getByRole("form", { name: "Make an API token" })).toBeVisible();
    });
  });
  test("an API token just made", async ({ admin }) => {
    await answerTokens(admin);
    await capture(admin, "account-token-made", "/admin/account", undefined, async (page) => {
      await page.getByRole("button", { name: "Make a token" }).click();
      const form = page.getByRole("form", { name: "Make an API token" });
      await form.getByRole("textbox", { name: /^Name/ }).fill("Claude");
      await form.getByLabel("Password").fill("any");
      await form.getByLabel("Code from the authenticator app").fill("123456");
      await form.getByRole("button", { name: "Make the token" }).click();
      await expect(page.getByRole("group", { name: "New API token" })).toBeVisible();
    });
  });
  test("the theme button hovered", async ({ admin }) =>
    capture(admin, "theme-button-hover", "/admin", undefined, async (page) => {
      await page.getByRole("button", { name: /^Theme:/ }).hover();
    }));
  test("an update being confirmed without a backup drive", async ({ admin }) => {
    await answerUpdates(admin, UPDATE_AVAILABLE);
    await capture(admin, "update-confirm", "/admin", undefined, async (page) => {
      await page.getByRole("button", { name: "Update to 1.1.0" }).click();
      await expect(page.getByRole("group", { name: "Confirm" })).toContainText("Update without a backup");
    });
    const confirm = admin.getByRole("group", { name: "Confirm" }).getByRole("button", { name: "Confirm" });
    await expect(confirm).toBeDisabled();
    expect(Number(await confirm.evaluate((element) => getComputedStyle(element).opacity))).toBeLessThan(0.6);
  });
  test("a release whose signature doesn't verify", async ({ admin }) => {
    await answerUpdates(admin, UPDATE_UNSIGNED);
    await capture(admin, "update-unsigned", "/admin", undefined, async (page) => {
      await expect(page.getByText(/its signature doesn't verify/)).toBeVisible();
      await expect(page.getByRole("button", { name: "Update to 1.1.0" })).toBeDisabled();
    });
  });
  test("an update running", async ({ admin }) => {
    await answerUpdates(admin, UPDATE_RUNNING);
    await capture(admin, "update-running", "/admin/licences", undefined, async (page) => {
      await expect(page.getByText("Updating to 1.1.0…")).toBeVisible();
    });
  });
});
