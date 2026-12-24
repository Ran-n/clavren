// Loads the saved settings once, and keeps the tab's last change to save as the tab closes or the
// dashboard is left (the session ended), so it is retried at the next sign-in.

import { useEffect, type Dispatch, type SetStateAction } from "react";
import { get } from "./api";
import { describe } from "./errors";
import { merged } from "./preferenceChanges";
import type { Preferences } from "./preferenceTypes";
import type { PreferenceStore } from "./preferenceStore";
import { sendBeforeClosing } from "./preferenceStore";
import { applyTheme } from "./themeStorage";
import { keepUnsaved, takeUnsaved } from "./unsavedPreferences";

type Sync = {
  store: PreferenceStore;
  flush: () => Promise<void>;
  setPreferences: Dispatch<SetStateAction<Preferences | null>>;
  setSaveError: (message: string | null) => void;
};

/** The saved settings, with a change the last visit couldn't save put back on top of them. */
function onLoaded(sync: Sync, saved: Preferences): void {
  const { store, flush, setPreferences, setSaveError } = sync;
  const loaded = { ...saved, tables: saved.tables ?? {} };
  store.lastSaved = loaded;
  // a change the last visit couldn't save: once more, on top of what is saved now
  const left = takeUnsaved(store.owner);
  const shown = left ? merged(loaded, left.preferences, left.changed) : loaded;
  applyTheme(shown.theme);
  setPreferences(shown);
  if (left) {
    store.latest = shown;
    store.changed = left.changed;
    flush().catch((error: unknown) => setSaveError(`Your last settings change wasn't saved: ${describe(error)}`));
  }
}

/** The settings couldn't be read: nothing is saved over them until the page is reloaded. */
function onLoadFailed(sync: Sync, error: unknown): void {
  sync.store.loadFailed = true;
  sync.setSaveError(`Your saved settings couldn't be loaded (${describe(error)}), so changes here aren't saved. Reload the page to try again.`);
  sync.setPreferences({ version: 1, theme: "system", tables: {} });
}

/** Leaving the dashboard: the error can't be shown here any more, so the change is kept for the next sign-in in this tab, which retries it. */
function keepLeaving({ store, flush }: Sync): () => void {
  return () => {
    void flush().catch((error: unknown) => {
      console.error("settings not saved; retried at the next sign-in", error);
      if (store.latest) keepUnsaved({ owner: store.owner, preferences: store.latest, changed: store.changed });
    });
  };
}

export function usePreferenceLoad(sync: Sync): void {
  const { store, flush } = sync;
  useEffect(() => {
    get<Preferences>("/preferences").then(
      (saved) => onLoaded(sync, saved),
      (error: unknown) => onLoadFailed(sync, error),
    );
    // the tab closing: a change still waiting for its delay goes now, and outlives the page
    const closing = () => sendBeforeClosing(store);
    window.addEventListener("pagehide", closing);
    const leaving = keepLeaving(sync);
    return () => {
      window.removeEventListener("pagehide", closing);
      leaving();
    };
    // `sync` holds only the store and setters, which stay the same for the provider's life
  }, [flush]);
}
