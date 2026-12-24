// Deleting the selected licences: the server counts what would go first (so the warning is never a
// guess), then the delete runs on the same IDs once it is confirmed.

import { useState } from "react";
import { api } from "../shared/api";
import { plural } from "../shared/errors";
import type { Selection } from "../shared/selection";
import { targetIds, type Deleted } from "./bulkLicences";
import type { LicenceFilters } from "./licenceApi";
import type { BulkBarState } from "./useBulkBar";

export function useBulkDelete(selection: Selection, filters: LicenceFilters, bar: BulkBarState) {
  const { setError, setWorking, setMode, finish } = bar;
  const [deleting, setDeleting] = useState<{ ids: string[]; counts: Deleted } | null>(null);

  async function startDelete() {
    setError(null);
    setWorking("delete");
    try {
      const chosen = await targetIds(selection, filters);
      const counts = await api<Deleted>("POST", "/licences/bulk/delete", { ids: chosen, dry_run: true });
      setDeleting({ ids: chosen, counts });
      setMode("delete");
    } catch (failure) {
      setError(failure); // no warning with guessed counts
    } finally {
      setWorking(null);
    }
  }

  async function remove() {
    const { deleted } = await api<Deleted>("POST", "/licences/bulk/delete", { ids: deleting?.ids ?? [] });
    setDeleting(null);
    await finish(`${plural(deleted, "licence")} deleted.`);
  }

  return { deleting, startDelete, remove };
}
