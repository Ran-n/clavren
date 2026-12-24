// The one-time "Updated to …" message across the reload after an update: remembered in session
// storage, shown once, and quietly skipped where the browser blocks storage.

import { warnOnce } from "../shared/warnOnce";

/** Remembers across the reload after an update which version it was, to say so once. */
const UPDATED_KEY = "clavren.updated_to";

export function takeUpdatedTo(): string | null {
  try {
    const version = window.sessionStorage.getItem(UPDATED_KEY);
    window.sessionStorage.removeItem(UPDATED_KEY);
    return version;
  } catch (error: unknown) {
    // storage blocked: the page still works, it just doesn't say "Updated"
    warnOnce("update-storage", "this browser blocks session storage, so \"Updated to …\" isn't shown after an update", error);
    return null;
  }
}

export function rememberUpdatedTo(version: string): void {
  try {
    window.sessionStorage.setItem(UPDATED_KEY, version);
  } catch (error: unknown) {
    // storage blocked: the reload still happens, without the one-time message
    warnOnce("update-storage", "this browser blocks session storage, so \"Updated to …\" isn't shown after an update", error);
  }
}
