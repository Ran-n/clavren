// The bulk bar's own state: which editor is open, the last result (kept until the selection
// changes), the error, and what is being fetched before anything shows.

import { useEffect, useState } from "react";
import { sameSelection, useLatest, type Selection } from "../shared/selection";
import type { ValueField } from "./BulkEditors";
import { describeSelection } from "./bulkLicences";

export type Mode = "idle" | "customer" | "price" | ValueField | "revoke";

export function useBulkBar(selection: Selection, onDone: () => void) {
  const [mode, setMode] = useState<Mode>("idle");
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState<string | null>(null);
  /** What is being fetched before anything shows: the count for the delete warning, or the CSV. */
  const [working, setWorking] = useState<"delete" | "export" | null>(null);
  const wording = describeSelection(selection);
  const { count } = wording;
  const latest = useLatest(selection);
  useEffect(() => {
    setError(null);
    if (count !== 0) setDone(null); // a new selection replaces the last result
  }, [count]);

  /** What was asked is done; rows ticked since then stay ticked. */
  async function finish(message: string) {
    setMode("idle");
    setDone(message);
    if (sameSelection(selection, latest.current)) selection.clear();
    onDone();
  }

  /** Runs an edit or a revoke. Its form goes away with the last ticked row, so a failure after that is the bar's. */
  async function carryOut(work: () => Promise<void>) {
    try {
      await work();
    } catch (failure) {
      if (!latest.current.allMatching && latest.current.ids.size === 0) setError(failure);
      throw failure;
    }
  }

  return { mode, setMode, error, setError, done, working, setWorking, wording, count, finish, carryOut };
}

export type BulkBarState = ReturnType<typeof useBulkBar>;
