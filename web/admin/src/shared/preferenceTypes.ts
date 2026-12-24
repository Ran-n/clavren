// The shapes of what the dashboard remembers (see preferences.tsx): the theme, each table's
// settings, and the Issue panel's draft.

export type Theme = "system" | "light" | "dark";
export type TableName = "licences" | "customers" | "products" | "activations" | "applications" | "purchases" | "audit" | "backups";
export type TablePreferences = {
  filters?: Record<string, string>;
  search?: string;
  order?: string;
  page_size?: number;
  columns?: string[];
  /** The Issue panel (licences only), until its keys are issued. */
  issue?: IssueDraft;
};
/** The customer by ID only (their name and email stay with the customer); never the Test tick. */
export type IssueDraft = { open: boolean; product?: string; quantity?: number; expires_at?: string; customer?: string; notes?: string };
export type Preferences = { version: 1; theme: Theme; last_page?: string; tables: Partial<Record<TableName, TablePreferences>> };
