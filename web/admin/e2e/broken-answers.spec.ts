// Answers that aren't the server's JSON (a proxy's HTML error page, a truncated body) read as a
// server fault on the dashboard and on the public form alike, never as a crash.

import { expect, test } from "./fixtures";

const PROXY_PAGE = { status: 502, contentType: "text/html", body: "<html><body><h1>502 Bad Gateway</h1></body></html>" };
const LICENCE_LIST = /\/api\/admin\/licences(\?|$)/;

test("a proxy's 502 page on the dashboard reads as a server fault", async ({ admin }) => {
  await admin.route(LICENCE_LIST, (route) => route.fulfill(PROXY_PAGE));
  await admin.goto("/admin/licences");
  await expect(admin.getByText("Something went wrong on the server.").first()).toBeVisible();
  await expect(admin.getByText("Bad Gateway")).toHaveCount(0);
  await admin.unroute(LICENCE_LIST);
});

test("a successful answer that isn't JSON on the dashboard reads as a server fault too", async ({ admin }) => {
  await admin.route(LICENCE_LIST, (route) => route.fulfill({ status: 200, contentType: "text/html", body: "<html>" }));
  await admin.goto("/admin/licences");
  await expect(admin.getByText("Something went wrong on the server.").first()).toBeVisible();
  await admin.unroute(LICENCE_LIST);
});

test("a proxy's 502 page on the public key page reads as a server fault", async ({ page }) => {
  await page.route("**/api/v1/applications/products/*", (route) => route.fulfill(PROXY_PAGE));
  await page.goto("/apply?product=avalio-lite");
  await expect(page.getByRole("alert")).toHaveText("Something went wrong on the licence server. Try again in a few minutes.");
});
