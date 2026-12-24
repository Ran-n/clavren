// What the dashboard remembers for the admin, on the server so it follows them to any browser:
// theme, last page, and per table its filters, search, order, page size and columns. Changes are
// saved shortly after they happen, and at once before signing out. A search that looks like a
// licence key is never saved. When the saved settings can't be loaded, nothing is saved over them:
// the defaults apply until the page is reloaded. A save sends only what this page changed (the
// theme, the last page, whole tables) on top of the settings saved now, so a tab left open since
// yesterday never puts back what another tab changed meanwhile. A change that can't be saved as
// the dashboard is left is retried at the next sign-in in this tab, and one still waiting when the
// tab closes is sent with `keepalive`, so it survives the page going away.

import { createContext, useCallback, useContext, useMemo, useState, type ReactNode } from "react";
import type { Preferences, TableName, TablePreferences } from "./preferenceTypes";
import { usePreferenceStore } from "./preferenceStore";
import { usePreferenceLoad } from "./usePreferenceLoad";
import { usePreferenceUpdate } from "./usePreferenceUpdate";

type PreferencesContext = {
  preferences: Preferences;
  update: (change: (current: Preferences) => Preferences) => void;
  /** Saves a change still waiting for its delay, now. */
  flush: () => Promise<void>;
  saveError: string | null;
};

const Context = createContext<PreferencesContext | null>(null);

export function PreferencesProvider({ children, loading }: { children: ReactNode; loading: ReactNode }) {
  const [preferences, setPreferences] = useState<Preferences | null>(null);
  const [saveError, setSaveError] = useState<string | null>(null);
  const { store, flush } = usePreferenceStore(setSaveError);
  usePreferenceLoad({ store, flush, setPreferences, setSaveError });
  const update = usePreferenceUpdate(store, flush, setPreferences);

  const value = useMemo(() => (preferences ? { preferences, update, flush, saveError } : null), [preferences, update, flush, saveError]);
  if (!value) return <>{loading}</>;
  return <Context.Provider value={value}>{children}</Context.Provider>;
}

export function usePreferences(): PreferencesContext {
  const context = useContext(Context);
  if (!context) throw new Error("usePreferences outside PreferencesProvider");
  return context;
}

/** One table's remembered settings, and a way to change some of them. */
export function useTablePreferences(name: TableName): [TablePreferences, (change: Partial<TablePreferences>) => void] {
  const { preferences, update } = usePreferences();
  const table = preferences.tables[name] ?? {};
  const change = useCallback(
    (patch: Partial<TablePreferences>) =>
      update((current) => ({ ...current, tables: { ...current.tables, [name]: { ...current.tables[name], ...patch } } })),
    [name, update],
  );
  return [table, change];
}
