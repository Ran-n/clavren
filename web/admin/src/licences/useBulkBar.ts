// The bulk bar's own state: which editor is open, the last result (kept until the selection
// changes), the error, and what is being fetched before anything shows.

import { useEffect, useState } from "react";
import type { Selection } from "../shared/selection";
import type { ValueField } from "./BulkEditors";
import { describeSelection } from "./bulkLicences";

export type Mode = "idle" | "customer" | "price" | ValueField | "revoke" | "delete";

export function useBulkBar(selection: Selection, onDone: () => void) {
  const [mode, setMode] = useState<Mode>("idle");
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState<string | null>(null);
  /** What is being fetched before anything shows: the count for the delete warning, or the CSV. */
  const [working, setWorking] = useState<"delete" | "export" | null>(null);
  const wording = describeSelection(selection);
  const { count } = wording;
  useEffect(() => {
    if (count !== 0) setDone(null); // a new selection replaces the last result
  }, [count]);

  async function finish(message: string) {
    setMode("idle");
    setDone(message);
    selection.clear();
    onDone();
  }

  return { mode, setMode, error, setError, done, working, setWorking, wording, count, finish };
}

export type BulkBarState = ReturnType<typeof useBulkBar>;
