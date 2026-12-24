// The change every setting goes through: applied at once (the theme too), and saved shortly after,
// unless nothing changed. A failure to save is shown by the provider's notice.

import { useCallback, type Dispatch, type SetStateAction } from "react";
import { noteChanges } from "./preferenceChanges";
import type { Preferences } from "./preferenceTypes";
import type { PreferenceStore } from "./preferenceStore";
import { applyTheme } from "./themeStorage";

const SAVE_DELAY_MS = 400;

export function usePreferenceUpdate(store: PreferenceStore, flush: () => Promise<void>, setPreferences: Dispatch<SetStateAction<Preferences | null>>) {
  return useCallback(
    (change: (current: Preferences) => Preferences) => {
      setPreferences((current) => {
        if (!current) return current;
        const next = change(current);
        // nothing changed (a page setting what is already set), nothing to save
        if (next === current || !noteChanges(current, next, store.changed)) return current;
        applyTheme(next.theme);
        store.latest = next;
        if (!store.loadFailed) {
          window.clearTimeout(store.timer);
          store.timer = window.setTimeout(() => void flush().catch(() => undefined), SAVE_DELAY_MS);
        }
        return next;
      });
    },
    [store, flush, setPreferences],
  );
}
