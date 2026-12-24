// The screenshot guard against personal data, and the switch that shows the tests' browser.

import { expect, test } from "@playwright/test";
import { assertNothingPersonal, personalIn } from "./personalGuard";
import { headlessFor } from "./showWindow";

const WINDOWS = { user: "marta", home: "C:\\Users\\marta" };

test("the account name as a word is personal data", () => {
  expect(personalIn("Signed in as Marta.", WINDOWS)).toBe("the account name");
  expect(personalIn("marta", WINDOWS)).toBe("the account name");
});

test("the account name inside a longer word is not", () => {
  expect(personalIn("Martabán and smartass", WINDOWS)).toBeNull();
});

test("the home folder in either slash form is personal data", () => {
  expect(personalIn("Saved to c:\\users\\marta\\Downloads", WINDOWS)).toBe("the home folder");
  expect(personalIn("Saved to C:/Users/marta/Downloads", WINDOWS)).toBe("the home folder");
  expect(personalIn("Saved to /home/marta/x", { user: "marta", home: "/home/marta" })).toBe("the home folder");
});

test("short and CI account names are not checked", () => {
  expect(personalIn("the runner ran", { user: "runner", home: "/home/runner" })).toBeNull();
  expect(personalIn("al", { user: "al", home: "/srv/x" })).toBeNull();
});

test("a page showing the account name fails the guard", async ({ page }, testInfo) => {
  await page.setContent("<main><p>Hello marta</p></main>");
  const failed = await assertNothingPersonal(page, testInfo, WINDOWS).then(
    () => null,
    (error: Error) => error.message,
  );
  expect(failed).toContain("personal data on screen: the account name appears in a page showing the account name fails the guard");
  await page.setContent("<main><p>Hello Ana</p></main>");
  await assertNothingPersonal(page, testInfo, WINDOWS);
});

test("CLAVREN_SHOW_TEST_WINDOW=1 shows the browser, anything else hides it", () => {
  expect(headlessFor({ CLAVREN_SHOW_TEST_WINDOW: "1" })).toBe(false);
  expect(headlessFor({ CLAVREN_SHOW_TEST_WINDOW: "yes" })).toBe(true);
  expect(headlessFor({})).toBe(true);
});
