// Server updates for the whole dashboard: one provider per sign-in loads `GET /updates` once, so
// the notice on every page and the Overview share the request. The state lives in useUpdateStatus.

import { createContext, useContext, type ReactNode } from "react";
import { useUpdateStatus, type UpdateStatus } from "./useUpdateStatus";

const Context = createContext<UpdateStatus | null>(null);

export function UpdatesProvider({ children }: { children: ReactNode }) {
  const status = useUpdateStatus();
  return <Context.Provider value={status}>{children}</Context.Provider>;
}

export function useUpdates(): UpdateStatus {
  const context = useContext(Context);
  if (!context) throw new Error("useUpdates outside UpdatesProvider");
  return context;
}
