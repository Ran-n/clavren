// The applications page's bulk actions: reject or delete the selection, or every application the
// filter matches (looked up on the server first; more than its limit is refused there). Each one
// goes away as soon as the selection changes, so it only ever acts on what is ticked, and
// reports what it did through `done`, and a failure through `error`.

import { useState } from "react";
import { api } from "../shared/api";
import { plural } from "../shared/errors";
import { matchingIds } from "./applicationApi";
import { sameSelection, type Selection } from "../shared/selection";
import type { ApplicationsView } from "./useApplications";

export type Bulk = { action: "reject" | "delete"; ids: string[] } | null;
type Notice = { setDone: (message: string | null) => void; setError: (error: unknown) => void };

export function useApplicationBulk({ paged, selection, filters }: Pick<ApplicationsView, "paged" | "selection" | "filters">, { setDone, setError }: Notice) {
  const [asked, setAsked] = useState<(NonNullable<Bulk> & { about: Selection }) | null>(null);
  const bulk: Bulk = asked && sameSelection(asked.about, selection) ? asked : null;
  /** The bulk action whose applications are being looked up ("every matching" asks the server). */
  const [choosing, setChoosing] = useState<"reject" | "delete" | null>(null);

  async function chooseBulk(action: "reject" | "delete") {
    setError(null);
    setDone(null);
    setChoosing(action);
    try {
      const ids = selection.allMatching ? (await matchingIds(filters)).filter((id) => !selection.excluded.has(id)) : [...selection.ids];
      setAsked({ action, ids, about: selection });
    } catch (failure) {
      setError(failure);
    } finally {
      setChoosing(null);
    }
  }

  async function runBulk(reason: string | null) {
    if (!bulk) return;
    const body = bulk.action === "reject" ? { ids: bulk.ids, reason } : { ids: bulk.ids };
    await api("POST", `/applications/bulk/${bulk.action}`, body);
    setDone(`${plural(bulk.ids.length, "application")} ${bulk.action === "reject" ? "rejected" : "deleted"}.`);
    setAsked(null);
    selection.clear();
    paged.reload();
  }

  return { bulk, choosing, chooseBulk, runBulk, cancelBulk: () => setAsked(null) };
}
