// The applications page's bulk actions: reject or delete the selection, or every application the
// filter matches (looked up on the server first; more than its limit is refused there). Each one
// reports what it did through `done`, and a failure through `error`.

import { useState } from "react";
import { api } from "../shared/api";
import { plural } from "../shared/errors";
import { matchingIds } from "./applicationApi";
import { sameSelection, useLatest } from "../shared/selection";
import { useSelectionQuestion } from "../shared/useSelectionQuestion";
import type { ApplicationsView } from "./useApplications";

export type Bulk = { action: "reject" | "delete"; ids: string[] };
type Notice = { setDone: (message: string | null) => void; setError: (error: unknown) => void };

export function useApplicationBulk({ paged, selection, filters }: Pick<ApplicationsView, "paged" | "selection" | "filters">, { setDone, setError }: Notice) {
  const { question: bulk, answering, ask, answer, cancel } = useSelectionQuestion<Bulk>(selection, setError);
  const latest = useLatest(selection);
  /** The bulk action whose applications are being looked up ("every matching" asks the server). */
  const [choosing, setChoosing] = useState<"reject" | "delete" | null>(null);

  async function chooseBulk(action: "reject" | "delete") {
    setError(null);
    setDone(null);
    setChoosing(action);
    try {
      const ids = selection.allMatching ? (await matchingIds(filters)).filter((id) => !selection.excluded.has(id)) : [...selection.ids];
      ask({ action, ids });
    } catch (failure) {
      setError(failure);
    } finally {
      setChoosing(null);
    }
  }

  const runBulk = (reason: string | null) =>
    answer(async ({ action, ids }) => {
      await api("POST", `/applications/bulk/${action}`, action === "reject" ? { ids, reason } : { ids });
      setDone(`${plural(ids.length, "application")} ${action === "reject" ? "rejected" : "deleted"}.`);
      if (sameSelection(selection, latest.current)) selection.clear(); // rows ticked since then stay ticked
      selection.drop(ids);
      paged.reload();
    });

  return { bulk, answering, choosing, chooseBulk, runBulk, cancelBulk: cancel };
}
