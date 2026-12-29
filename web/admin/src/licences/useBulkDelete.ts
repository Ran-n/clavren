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
  const { setError, tell, setWorking, finish, carryOut } = bar;
  const { question: deleting, ask, answer, cancel } = useSelectionQuestion<{ ids: string[]; counts: Deleted }>(selection);

  async function startDelete() {
    setError(null);
    setWorking("delete");
    try {
      const chosen = await targetIds(selection, filters);
      const counts = await api<Deleted>("POST", "/licences/bulk/delete", { ids: chosen, dry_run: true });
      ask({ ids: chosen, counts });
    } catch (failure) {
      tell(failure); // no warning with guessed counts
    } finally {
      setWorking(null);
    }
  }

  const remove = () =>
    carryOut(() =>
      answer(async ({ ids }) => {
        const { deleted } = await api<Deleted>("POST", "/licences/bulk/delete", { ids });
        finish(`${plural(deleted, "licence")} deleted.`, ids);
      }),
    );

  return { deleting, startDelete, remove, cancel };
}
