// A settings change that couldn't be saved as the dashboard was left (the session
// ended while it was being saved): kept here, outside React, so the next sign-in in this tab retries it once instead of
// dropping it, and says so if it still fails.

import type { Changed } from "./preferenceChanges";
import type { Preferences } from "./preferenceTypes";

type Unsaved = { owner: string | null; preferences: Preferences; changed: Changed };

let unsaved: Unsaved | null = null;

export function keepUnsaved(left: Unsaved): void {
  unsaved = left;
}

/** The change left unsaved by `owner`, once; another admin's is dropped, never sent as theirs. */
export function takeUnsaved(owner: string | null): Unsaved | null {
  const left = unsaved;
  unsaved = null;
  if (left && left.owner !== owner) {
    console.warn("an unsaved settings change of another admin was dropped");
    return null;
  }
  return left;
}
