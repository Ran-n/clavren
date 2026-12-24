// What the update specs share: they stand in for the update scripts by writing the files those
// would write in the server's data folder, and remove them again after each test.

import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { Page } from "@playwright/test";
import type { AdminApi } from "./fixtures";
import { SERVERS } from "./servers";

export const DATA = SERVERS.flows.dataDir;
export const UPDATES = join(DATA, "updates");
export const STATUS = join(DATA, "clavren-update", "status.json");
export const INSTALLER = join(DATA, "clavren-update.sh");

export type Updates = { running_version: string };

export function newer(running: string): string {
  const [major, minor] = running.split(".").map(Number);
  return `${major}.${(minor ?? 0) + 1}.0`;
}

export function writeLatest(version: string, changes: Record<string, unknown> = {}): void {
  mkdirSync(UPDATES, { recursive: true });
  const latest = {
    checked_at: "2030-01-15T14:02:00Z",
    version,
    release_url: `https://github.com/Ran-n/clavren/releases/tag/v${version}`,
    published_at: "2030-01-15T10:00:00Z",
    installable: true,
    reason: null,
    backup_drive_mounted: true,
    sources: [
      { name: "github", ok: true, reason: null },
      { name: "gitlab", ok: true, reason: null },
    ],
    error: null,
    ...changes,
  };
  writeFileSync(join(UPDATES, "latest.json"), JSON.stringify(latest));
}

export function writeStatus(status: Record<string, unknown>): void {
  mkdirSync(join(DATA, "clavren-update"), { recursive: true });
  writeFileSync(STATUS, JSON.stringify(status));
}

export function clean(): void {
  for (const name of ["latest.json", "check-request", "request.json"]) rmSync(join(UPDATES, name), { force: true });
  rmSync(STATUS, { force: true });
  rmSync(INSTALLER, { force: true });
}

export async function running(api: AdminApi): Promise<string> {
  return (await api.get<Updates>("/updates")).running_version;
}

export const notice = (page: Page) => page.getByRole("main").locator(".notice").first();
