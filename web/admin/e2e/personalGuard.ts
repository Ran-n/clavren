// The guard that nothing of the machine running the tests reaches a screenshot: its account name
// and home folder are read at run time (never written in the repository) and looked for in the
// page's text before every capture.

import os from "node:os";
import { expect, type Page, type TestInfo } from "@playwright/test";

/** Account names that are CI defaults or ordinary words, so matching them would mean nothing. */
const UNCHECKED_NAMES = ["runner", "root", "user"];

export type Machine = { user: string; home: string };

export function thisMachine(): Machine {
  return { user: os.userInfo().username, home: os.homedir() };
}

function escaped(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/** What of `machine` the text shows ("the account name" / "the home folder"), or null. */
export function personalIn(text: string, machine: Machine): string | null {
  const lower = text.toLowerCase();
  const home = machine.home.toLowerCase();
  if (home.length > 3 && [home, home.replaceAll("\\", "/"), home.replaceAll("/", "\\")].some((form) => lower.includes(form))) {
    return "the home folder";
  }
  const user = machine.user;
  if (user.length < 3 || UNCHECKED_NAMES.includes(user.toLowerCase())) return null;
  const word = new RegExp(`(^|[^\\p{L}\\p{N}_])${escaped(user)}($|[^\\p{L}\\p{N}_])`, "iu");
  return word.test(text) ? "the account name" : null;
}

/** Fails the test when the page's visible text shows the account name or the home folder. */
export async function assertNothingPersonal(page: Page, testInfo: TestInfo, machine: Machine = thisMachine()) {
  const text = await page.evaluate(() => document.body.innerText);
  const found = personalIn(text, machine);
  expect(found, `personal data on screen: ${found} appears in ${testInfo.title}`).toBeNull();
}
