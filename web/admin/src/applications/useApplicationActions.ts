// What the applications page does to one application: open its approve, reject or delete panel, and
// act on it. Each change reloads the list; `done` says what was just done. The selection's bulk
// actions are in useApplicationBulk.

import { useState } from "react";
import { api } from "../shared/api";
import type { Application } from "./applicationApi";
import { useApplicationBulk } from "./useApplicationBulk";
import type { ApplicationsView } from "./useApplications";

export type Action = "approve" | "reject" | "delete";
export type Open = { id: string; action: Action } | null;

export function useApplicationActions(view: Pick<ApplicationsView, "paged" | "selection" | "filters">) {
  const { paged } = view;
  const [opened, setOpened] = useState<Open>(null);
  const [done, setDone] = useState<string | null>(null);
  const [error, setError] = useState<unknown>(null);
  const bulk = useApplicationBulk(view, { setDone, setError });

  function open(id: string, action: Action) {
    setDone(null);
    setOpened({ id, action });
  }
  function close() {
    setOpened(null);
  }
  async function reject(id: string, reason: string | null) {
    await api("POST", `/applications/${id}/reject`, { reason });
    setOpened(null);
    paged.reload();
  }
  async function remove(id: string) {
    await api("DELETE", `/applications/${id}`);
    setOpened(null);
    paged.reload();
  }
  function approved(application: Application, name: string) {
    paged.replace(application, (existing) => existing.id === application.id);
    setOpened(null);
    setDone(`Approved: ${name}'s licence was issued.`);
  }

  return { opened, done, error, open, close, reject, remove, approved, ...bulk };
}

export type ApplicationActions = ReturnType<typeof useApplicationActions>;
