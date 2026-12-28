// Deleting the selected licences: the server counts what would go first (so the warning is never a
// guess), then the delete runs on the same IDs once it is confirmed. The question goes away as soon
// as the selection changes, so what is deleted is always what is ticked.

import { useState } from "react";
import { api } from "../shared/api";
import { plural } from "../shared/errors";
import { sameSelection, type Selection } from "../shared/selection";
import { targetIds, type Deleted } from "./bulkLicences";
import type { LicenceFilters } from "./licenceApi";
import type { BulkBarState } from "./useBulkBar";

export function useBulkDelete(selection: Selection, filters: LicenceFilters, bar: BulkBarState) {
  const { setError, setWorking, finish } = bar;
  const [asked, setAsked] = useState<{ about: Selection; ids: string[]; counts: Deleted } | null>(null);
  const deleting = asked && sameSelection(asked.about, selection) ? asked : null;

  async function startDelete() {
    setError(null);
    setWorking("delete");
    try {
      const chosen = await targetIds(selection, filters);
      const counts = await api<Deleted>("POST", "/licences/bulk/delete", { ids: chosen, dry_run: true });
      setAsked({ about: selection, ids: chosen, counts });
    } catch (failure) {
      setError(failure); // no warning with guessed counts
    } finally {
      setWorking(null);
    }
  }

  async function remove() {
    if (!deleting) return;
    const { deleted } = await api<Deleted>("POST", "/licences/bulk/delete", { ids: deleting.ids });
    setAsked(null);
    await finish(`${plural(deleted, "licence")} deleted.`);
  }

  return { deleting, startDelete, remove, cancel: () => setAsked(null) };
}
