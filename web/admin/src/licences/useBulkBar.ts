// The bulk bar's own state: which editor is open, the last result (kept until the selection
// changes), the error, and what is being fetched before anything shows.

import { useEffect, useState } from "react";
import { flushSync } from "react-dom";
import { reportLate } from "../shared/lateFailures";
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
  /** An edit, a revoke or a delete is on its way: the bar stays until it is done, whatever is ticked. */
  const [running, setRunning] = useState(false);
  const latest = useLatest(selection);
  const { ids, allMatching, excluded } = selection;
  useEffect(() => {
    // they were about the selection before
    setError(null);
    setDone(null);
  }, [ids, allMatching, excluded]);

  /** What was asked is done. Rows ticked since then stay ticked, but not the ones that are `gone`. */
  function finish(message: string, gone: string[] = []) {
    // the selection first, on its own: its change clears the last result, and this is the new one
    flushSync(() => (sameSelection(selection, latest.current) ? selection.clear() : selection.drop(gone)));
    setMode("idle");
    setDone(message);
    onDone();
  }

  /** Tells a failure where it can be read: with nothing ticked any more the bar is gone, or about to go. */
  function tell(failure: unknown) {
    if (!latest.current.allMatching && latest.current.ids.size === 0) reportLate(failure);
    else setError(failure);
  }

  async function carryOut(work: () => Promise<void>) {
    setRunning(true);
    try {
      await work();
    } catch (failure) {
      // else its editor or question shows it
      if (!latest.current.allMatching && latest.current.ids.size === 0) reportLate(failure);
      throw failure;
    } finally {
      setRunning(false);
    }
  }

  return { mode, setMode, error, setError, done, working, setWorking, wording, count, finish, running, tell, carryOut };
}

export type BulkBarState = ReturnType<typeof useBulkBar>;
