// The preferences' saving state, shared by the loader, the updates and the tab closing: the
// settings as this page has them, what it changed since its last save, and the saves in line.
// Each save sends only what changed on top of the settings saved now (see preferences.tsx).

import { useCallback, useState } from "react";
import { api, get, ApiError, signedInAdmin } from "./api";
import { describe } from "./errors";
import { merged, nothingChanged, storable, type Changed } from "./preferenceChanges";
import type { Preferences } from "./preferenceTypes";

export type PreferenceStore = {
  /** The timer of the save waiting for its delay. */
  timer: number | undefined;
  /** The settings as this page has them, and what it changed since its last save: only that is sent. */
  latest: Preferences | null;
  changed: Changed;
  /** The saved settings couldn't be read: saving the defaults would replace them. */
  loadFailed: boolean;
  /** Whose settings these are: after another admin's session took over, they can't be saved. */
  owner: string | null;
  /** The settings as last read from or written to the server: the base of a save as the tab closes. */
  lastSaved: Preferences | null;
  /** Saves go one after another: each replaces the whole record, so an older one finishing last would undo a newer one. */
  saving: Promise<void>;
};

type SetSaveError = (message: string | null) => void;

function createStore(): PreferenceStore {
  return { timer: undefined, latest: null, changed: nothingChanged(), loadFailed: false, owner: signedInAdmin(), lastSaved: null, saving: Promise.resolve() };
}

function hasChanges(parts: Changed): boolean {
  return Boolean(parts.theme || parts.last_page || parts.tables.size > 0);
}

/** Puts back what a failed save had taken, so the next save sends it too. */
function restore(store: PreferenceStore, parts: Changed): void {
  parts.tables.forEach((name) => store.changed.tables.add(name));
  store.changed.theme ||= parts.theme;
  store.changed.last_page ||= parts.last_page;
}

/** Sends the change, on top of what is saved now (another tab may have changed it); rejects when that fails. */
async function sendPending(store: PreferenceStore, setSaveError: SetSaveError): Promise<void> {
  // read when this save's turn comes: a change made while an earlier save was out goes too,
  // and one an earlier save failed to send is still here
  const next = store.latest;
  const parts = store.changed;
  if (store.loadFailed || !next || !hasChanges(parts)) return;
  store.changed = nothingChanged();
  try {
    if (signedInAdmin() !== store.owner) {
      throw new ApiError("session_changed", "another admin is signed in now", 403);
    }
    const saved = await get<Preferences>("/preferences");
    const sent = storable(merged(saved, next, parts));
    await api("PUT", "/preferences", sent);
    store.lastSaved = sent;
    setSaveError(null);
  } catch (error: unknown) {
    // still unsaved: the next save sends these parts too
    restore(store, parts);
    setSaveError(`Your settings couldn't be saved: ${describe(error)}`);
    throw error;
  }
}

/** Saves now: a change waiting for its delay is sent without the wait. Rejects when it couldn't be saved. */
export function flushPreferences(store: PreferenceStore, setSaveError: SetSaveError): Promise<void> {
  window.clearTimeout(store.timer);
  const run = store.saving.then(() => sendPending(store, setSaveError));
  // the next save waits for this one, whatever its outcome
  store.saving = run.catch(() => undefined);
  return run;
}

/** The tab closing: a change still waiting for its delay goes now, and outlives the page. */
export function sendBeforeClosing(store: PreferenceStore): void {
  const parts = store.changed;
  if (store.loadFailed || !store.latest || !store.lastSaved || !hasChanges(parts)) return;
  window.clearTimeout(store.timer);
  const body = storable(merged(store.lastSaved, store.latest, parts));
  void api("PUT", "/preferences", body, { keepalive: true }).catch((error: unknown) => console.error("settings not saved as the tab closed", error));
}

/** The saving state for the provider's life: one store, and a flush bound to it. */
export function usePreferenceStore(setSaveError: SetSaveError) {
  const [store] = useState(createStore);
  const flush = useCallback(() => flushPreferences(store, setSaveError), [store, setSaveError]);
  return { store, flush };
}
