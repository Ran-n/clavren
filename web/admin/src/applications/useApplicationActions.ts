// What the applications page does to one application: open its approve, reject or delete panel, and
// act on it. Each change reloads the list; `done` says what was just done. The selection's bulk
// actions are in useApplicationBulk.

import { useState } from "react";
import { api } from "../shared/api";
import { useLatest } from "../shared/selection";
import { useOpenQuestion } from "../shared/useOpenQuestion";
import { APPLICATION_EXPAND, type Application } from "./applicationApi";
import { useApplicationBulk } from "./useApplicationBulk";
import type { ApplicationsView } from "./useApplications";

export type Action = "approve" | "reject" | "delete";
export type Open = { id: string; action: Action };

export function useApplicationActions(view: Pick<ApplicationsView, "paged" | "selection" | "filters">) {
  const { paged, selection } = view;
  const [done, setDone] = useState<string | null>(null);
  const [error, setError] = useState<unknown>(null);
  const latest = useLatest(selection);
  const { open: opened, show, answer } = useOpenQuestion<Open>();
  const bulk = useApplicationBulk(view, { setDone, setError });

  function open(id: string, action: Action) {
    setDone(null);
    setError(null);
    show({ id, action });
  }
  /** Does `work` to one application; unticks it, so a bulk action doesn't take it along unseen. */
  const act = (id: string, work: () => Promise<void>) =>
    answer(async () => {
      await work();
      latest.current.untick(id);
    });
  const reject = (id: string, reason: string | null) =>
    act(id, async () => {
      await api("POST", `/applications/${id}/reject`, { reason });
      paged.reload();
    });
  const remove = (id: string) =>
    act(id, async () => {
      await api("DELETE", `/applications/${id}`);
      paged.reload();
    });
  const approve = ({ id, name }: Application, licence: object) =>
    act(id, async () => {
      const approved = await api<Application>("POST", `/applications/${id}/approve?expand=${APPLICATION_EXPAND}`, licence);
      paged.replace(approved, (existing) => existing.id === id);
      setDone(`Approved: ${name}'s licence was issued.`);
    });

  return { opened, done, error, open, close: () => show(null), reject, remove, approve, ...bulk };
}

export type ApplicationActions = ReturnType<typeof useApplicationActions>;
