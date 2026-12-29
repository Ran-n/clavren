// The bulk changes that finish at once: an edit of the selected licences, a revoke, and the CSV
// export. Each is one bulk request: all of the licences change, or none.

import { api, download } from "../shared/api";
import { plural } from "../shared/errors";
import type { Selection } from "../shared/selection";
import { csvName, filterBody, type LicenceChanges, type LicenceFilters } from "./licenceApi";
import { targetIds } from "./bulkLicences";
import type { BulkBarState } from "./useBulkBar";

export function useBulkEdits(selection: Selection, filters: LicenceFilters, bar: BulkBarState) {
  const { setError, setWorking, finish, carryOut } = bar;

  const edit = (changes: LicenceChanges) =>
    carryOut(async () => {
      const { updated, kept_test } = await api<{ updated: number; kept_test: number }>("POST", "/licences/bulk/edit", {
        ids: await targetIds(selection, filters),
        ...changes,
      });
      const kept = kept_test > 0 ? ` ${plural(kept_test, "test licence")} kept no price.` : "";
      await finish(`${plural(updated, "licence")} updated.${kept}`);
    });

  const revoke = (reason: string | null) =>
    carryOut(async () => {
      const { revoked } = await api<{ revoked: number }>("POST", "/licences/bulk/revoke", { ids: await targetIds(selection, filters), reason: reason ?? undefined });
      await finish(`${plural(revoked, "licence")} revoked.`);
    });

  function exportCsv() {
    setError(null);
    setWorking("export");
    // the server applies a filter by itself; rows unticked from it are left out by listing the rest
    const body = async () =>
      selection.allMatching && selection.excluded.size === 0 ? { filter: filterBody(filters) } : { ids: await targetIds(selection, filters) };
    body()
      .then((chosen) => download("/licences/export", chosen, csvName()))
      .catch(setError)
      .finally(() => setWorking(null));
  }

  return { edit, revoke, exportCsv };
}
