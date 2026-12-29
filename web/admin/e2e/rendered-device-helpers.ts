/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:11.309115
+ Revised: 	2026/12/29 12:43:06.677522
*/

// Fixed answers for the screenshots of the Devices and API tokens sections: a real pairing would add lines to the
// audit log's screenshots, and a real code would change the QR code in every run.

import type { Page } from "@playwright/test";

const DEVICES = [
  { id: "00000000-0000-7000-8000-000000000021", name: "Pixel 7", platform: "android", created_at: "2027-02-11T18:20:00Z", last_used_at: "2027-03-01T08:05:00Z", current: false },
  { id: "00000000-0000-7000-8000-000000000022", name: "OFFICE-PC", platform: "windows", created_at: "2027-02-20T09:00:00Z", last_used_at: null, current: false },
];

/** Squares where a QR code has its dark ones: three corners and a pattern between them. */
function drawnQr(): string {
  const size = 25;
  const corner = (x: number, y: number) => {
    const ring = Math.max(Math.abs(x - 3), Math.abs(y - 3));
    return ring <= 3 ? ring !== 2 : null;
  };
  const dark = (x: number, y: number) => corner(x, y) ?? corner(size - 1 - x, y) ?? corner(x, size - 1 - y) ?? (x * y + x + 2 * y) % 3 === 0;
  let path = "";
  for (let y = 0; y < size; y += 1) for (let x = 0; x < size; x += 1) if (dark(x, y)) path += `M${x} ${y}h1v1h-1z`;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200" viewBox="-2 -2 29 29" shape-rendering="crispEdges"><path fill="#fff" d="M-2-2h29v29h-29z"/><path d="${path}"/></svg>`;
}

export const INVITE = {
  code: "4MZ8K-T1QWE-9RVX2-HJ6CN-P3BDG-7",
  // the page compares it with the browser's own clock, which doesn't stand still
  expires_at: "2099-03-01T09:40:00Z",
  address: "https://licences.example.com",
  qr_svg: drawnQr(),
};

const TOKENS = [
  { id: "00000000-0000-7000-8000-000000000031", name: "Claude", reads_personal_data: false, makes_changes: false, created_at: "2027-02-11T18:20:00Z", last_used_at: "2027-03-01T08:05:00Z" },
  { id: "00000000-0000-7000-8000-000000000032", name: "Old laptop", reads_personal_data: true, makes_changes: true, created_at: "2027-02-20T09:00:00Z", last_used_at: null },
];

/** The list of tokens, and one just made: its text would differ in every run. */
export async function answerTokens(page: Page): Promise<void> {
  const made = { id: "00000000-0000-7000-8000-000000000033", name: "Claude", reads_personal_data: false, makes_changes: false, created_at: "2027-03-01T09:30:00Z", last_used_at: null };
  const text = `clavren_read_${"EXAMPLE-".repeat(6).slice(0, 43)}`;
  await page.route("**/api/admin/tokens", (route) =>
    route.request().method() === "POST" ? route.fulfill({ status: 201, json: { token: made, secret: text } }) : route.fulfill({ json: { data: TOKENS } }),
  );
}

export async function answerDevices(page: Page): Promise<void> {
  await page.route("**/api/admin/devices", (route) => route.fulfill({ json: { data: DEVICES } }));
}
