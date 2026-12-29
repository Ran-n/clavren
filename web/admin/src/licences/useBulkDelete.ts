// Deleting the selected licences: the server counts what would go first (so the warning is never a
// guess), then the delete runs on the same IDs once it is confirmed.

import { api } from "../shared/api";
import { plural } from "../shared/errors";
import type { Selection } from "../shared/selection";
import { useSelectionQuestion } from "../shared/useSelectionQuestion";
import { targetIds, type Deleted } from "./bulkLicences";
import type { LicenceFilters } from "./licenceApi";
import type { BulkBarState } from "./useBulkBar";

export function useBulkDelete(selection: Selection, filters: LicenceFilters, bar: BulkBarState) {
  const { setError, setWorking, finish } = bar;
  const { question: deleting, ask, answer, cancel } = useSelectionQuestion<{ ids: string[]; counts: Deleted }>(selection, setError);

  async function startDelete() {
    setError(null);
    setWorking("delete");
    try {
      const chosen = await targetIds(selection, filters);
      const counts = await api<Deleted>("POST", "/licences/bulk/delete", { ids: chosen, dry_run: true });
      ask({ ids: chosen, counts });
    } catch (failure) {
      setError(failure); // no warning with guessed counts
    } finally {
      setWorking(null);
    }
  }

  const remove = () =>
    answer(async ({ ids }) => {
      const { deleted } = await api<Deleted>("POST", "/licences/bulk/delete", { ids });
      selection.drop(ids); // what was ticked since then stays ticked
      await finish(`${plural(deleted, "licence")} deleted.`);
    });

  return { deleting, startDelete, remove, cancel };
}
