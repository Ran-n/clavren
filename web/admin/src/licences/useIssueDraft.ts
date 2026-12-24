// Whether the issue panel is open on the licences page, and its draft (kept in the table's
// preferences). The keys just issued stay on screen this visit, though the panel is remembered
// as closed.

import { useCallback, useState } from "react";
import type { IssueDraft } from "../shared/preferenceTypes";
import type { SetTable } from "./useLicenceFilters";

export function useIssueDraft(issue: IssueDraft | undefined, setTable: SetTable) {
  const [showingKeys, setShowingKeys] = useState(false);
  const setIssue = useCallback(
    (change: Partial<IssueDraft>) => setTable({ issue: { open: issue?.open ?? false, ...issue, ...change } }),
    [issue, setTable],
  );

  return {
    visible: (issue?.open ?? false) || showingKeys,
    draft: issue ?? { open: true },
    setIssue,
    open: () => setIssue({ open: true }),
    more: () => {
      setShowingKeys(false);
      setIssue({ open: true });
    },
    close: () => {
      setShowingKeys(false);
      setIssue({ open: false });
    },
    issued: () => {
      setShowingKeys(true);
      // the draft was used: the next keys start without its customer and notes
      setIssue({ open: false, customer: undefined, notes: undefined });
    },
  };
}

export type IssueDraftView = ReturnType<typeof useIssueDraft>;
