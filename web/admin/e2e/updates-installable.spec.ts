// Updates that can't be installed from the dashboard: a release whose files aren't uploaded, one
// whose signature doesn't verify, and the Overview naming a forge that didn't answer.

import { writeFileSync } from "node:fs";
import { expect, test } from "./fixtures";
import { INSTALLER, clean, newer, running, writeLatest } from "./updates-helpers";

test.describe.configure({ mode: "serial" });
test.beforeEach(clean);
test.afterEach(clean);

test("a release not uploaded yet can't be installed", async ({ admin, api }) => {
  writeFileSync(INSTALLER, "#!/bin/sh\n");
  writeLatest(newer(await running(api)), { installable: false });
  await admin.goto("/admin");
  await expect(admin.getByRole("button", { name: /^Update to/ })).toBeDisabled();
});

test("a release whose signature doesn't verify can't be installed, and says why", async ({ admin, api }) => {
  writeFileSync(INSTALLER, "#!/bin/sh\n");
  const version = newer(await running(api));
  writeLatest(version, { installable: false, reason: "unsigned" });
  await admin.goto("/admin");
  await expect(admin.getByText(`Clavren ${version} is out, but its signature doesn't verify`)).toBeVisible();
  await expect(admin.getByRole("button", { name: `Update to ${version}` })).toBeDisabled();
  await expect(api.call("POST", "/updates/install", { version, skip_backup: true })).rejects.toThrow(/409 .*update_not_available/);
});

test("a forge that failed while the other answered is named on the Overview", async ({ admin, api }) => {
  writeLatest(newer(await running(api)), {
    sources: [
      { name: "github", ok: false, reason: "the request timed out" },
      { name: "gitlab", ok: true, reason: null },
    ],
  });
  await admin.goto("/admin");
  await expect(admin.getByText("GitHub didn't answer (the request timed out); checked GitLab.")).toBeVisible();
});
