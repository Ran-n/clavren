// The bulk actions' shared parts: the wording of the selection and of the delete warning, what a
// value edit sets, and which licences a change goes to (the selection, or every match of the
// filter but the unticked ones).

import { inUseWarning, plural } from "../shared/errors";
import { fromDateInput } from "../shared/format";
import type { Selection } from "../shared/selection";
import type { ValueField } from "./BulkEditors";
import { matchingIds, type LicenceChanges, type LicenceFilters } from "./licenceApi";

export type Deleted = { deleted: number; in_use: number };

/** The warning before deleting, from the server's count. */
export function deleteMessage({ deleted, in_use }: Deleted): string {
  const gone = deleted === 1 ? "Its key stops working and the licence disappears with its history." : "Their keys stop working and the licences disappear with their history.";
  return `Delete ${plural(deleted, "licence")}? ${inUseWarning(in_use)}${gone} This can't be undone.`;
}

export function valueChange(field: ValueField, value: string): LicenceChanges {
  if (field === "expiry") return { expires_at: fromDateInput(value) };
  const text = value.trim() || null;
  return field === "notes" ? { internal_notes: text } : { revocation_reason: text };
}

/** How many are selected (null: every match of the filter), and what that is called. */
export function describeSelection(selection: Selection) {
  const count = selection.allMatching ? null : selection.ids.size;
  const except = selection.excluded.size > 0 ? `, except ${plural(selection.excluded.size, "unticked licence")}` : "";
  const what = count === null ? `every licence that matches the filter${except}` : plural(count, "selected licence");
  return { count, except, what };
}

/** The IDs a change goes to: the selection, or every match of the filter that wasn't unticked. */
export async function targetIds(selection: Selection, filters: LicenceFilters): Promise<string[]> {
  return selection.allMatching ? (await matchingIds(filters)).filter((id) => !selection.excluded.has(id)) : [...selection.ids];
}
